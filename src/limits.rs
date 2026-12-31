//! Usage limits of the harnesses: noticing that a session stopped at one, and
//! pausing that harness for every project of this factory home.
//!
//! Only this module knows what the programs record. Each writes one JSON
//! record per line to a session file; a record counts only by its own
//! top-level fields, so a limit message somebody quotes never does. Anything
//! that cannot be read, or has an unknown form, is no stop. Nothing but the
//! harness, the kind, and times leaves this module.

use crate::queue::QueueItem;
use crate::runs::Run;
use crate::state::{emit_event, FactoryPaths, NewEvent};
use crate::util::{home_dir, read_json, write_json, FileLock};
use anyhow::{bail, Result};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const CLAUDE: &str = "claude-code";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    FiveHour,
    Weekly,
    Spend,
    Credits,
    Unknown,
}

impl Kind {
    pub fn words(self) -> &'static str {
        match self {
            Self::FiveHour => "5-hour limit",
            Self::Weekly => "weekly limit",
            Self::Spend => "spend limit",
            Self::Credits => "credits used up",
            Self::Unknown => "usage limit of an unknown kind",
        }
    }
}

/// A session that now stands at a usage limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    pub kind: Kind,
    pub at: DateTime<Utc>,
    /// When the limit resets, as the program recorded it.
    pub until: Option<DateTime<Utc>>,
}

fn time_of(record: &Value) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(record["timestamp"].as_str()?)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

fn unix_time(value: &Value) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(value.as_i64()?, 0)
}

// ---- Claude Code

/// Where a Claude Code session stands after the records read so far.
#[derive(Debug, Default)]
struct Claude {
    refused: Option<Stop>,
    /// The program told the agent to finish soon: its 5-hour limit is reached.
    wrap_up: bool,
    turn_ended: bool,
    /// When a turn ended that was told to finish soon.
    wrapped_up: Option<DateTime<Utc>>,
}

impl Claude {
    fn feed(&mut self, record: &Value) {
        // A subagent's records are not the session's own.
        if record["isSidechain"] == true {
            return;
        }
        match record["type"].as_str() {
            Some("assistant") => {
                // The session works on, or is refused anew.
                self.refused = refusal(record);
                if std::mem::take(&mut self.turn_ended) {
                    self.wrap_up = false;
                    self.wrapped_up = None;
                }
            }
            Some("system") if record["subtype"] == "turn_duration" => {
                self.turn_ended = true;
                if self.wrap_up {
                    self.wrapped_up = time_of(record);
                }
            }
            _ if record["isMeta"] == true => match record["usageLimitNote"].as_str() {
                Some("wrap_up") => {
                    self.wrap_up = true;
                    self.turn_ended = false;
                }
                Some("release") => {
                    self.wrap_up = false;
                    self.wrapped_up = None;
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn stop(&self) -> Option<Stop> {
        self.refused.clone().or_else(|| {
            self.wrapped_up.map(|at| Stop {
                kind: Kind::FiveHour,
                at,
                until: None,
            })
        })
    }
}

/// A request the program was refused because a usage limit is reached.
fn refusal(record: &Value) -> Option<Stop> {
    if record["isApiErrorMessage"] != true
        || record["error"] != "rate_limit"
        || record["apiError"] != "usage_limit_reached"
    {
        return None;
    }
    let limits = &record["quotaLimits"];
    let kind = match limits["rateLimitType"].as_str()? {
        "five_hour" => Kind::FiveHour,
        "seven_day" => Kind::Weekly,
        "overage" => Kind::Spend,
        // A limit of one model, or a kind nobody has seen.
        _ => return None,
    };
    Some(Stop {
        kind,
        at: time_of(record)?,
        until: unix_time(&limits["resetsAt"]),
    })
}

// ---- session files

fn folder(variable: &str, default: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_dir().ok().map(|home| home.join(default)))
}

/// The file of the Claude Code session `id`: the program names the folder
/// after the working directory in a way of its own, so each is looked into.
fn claude_file(id: &str) -> Option<PathBuf> {
    let projects = folder("CLAUDE_CONFIG_DIR", ".claude")?.join("projects");
    let name = format!("{id}.jsonl");
    fs::read_dir(projects)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(&name))
        .find(|file| file.is_file())
}

/// One session file, read as far as it had complete lines.
struct Watched {
    file: PathBuf,
    offset: u64,
    session: Claude,
}

impl Watched {
    fn new(file: PathBuf) -> Self {
        Self {
            file,
            offset: 0,
            session: Claude::default(),
        }
    }

    /// Read what was added since.
    fn catch_up(&mut self) -> std::io::Result<()> {
        let mut file = fs::File::open(&self.file)?;
        if file.metadata()?.len() < self.offset {
            *self = Self::new(self.file.clone());
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut lines = BufReader::new(file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let read = lines.read_until(b'\n', &mut line)?;
            if !line.ends_with(b"\n") {
                return Ok(());
            }
            self.offset += read as u64;
            if let Ok(record) = serde_json::from_slice::<Value>(&line) {
                self.session.feed(&record);
            }
        }
    }
}

/// The session files of open runs: home, project, and run.
type WatchKey = (PathBuf, String, String);
static WATCHED: Mutex<Option<HashMap<WatchKey, Watched>>> = Mutex::new(None);

fn with_watched<T>(work: impl FnOnce(&mut HashMap<WatchKey, Watched>) -> T) -> T {
    let mut watched = WATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    work(watched.get_or_insert_with(HashMap::new))
}

/// Forget the files of the project's sessions that are not in `open`.
pub(crate) fn watch_only(paths: &FactoryPaths, instance: &str, open: &[&str]) {
    with_watched(|watched| {
        watched.retain(|(home, project, session), _| {
            *home != paths.home || project != instance || open.contains(&session.as_str())
        })
    });
}

fn stop_in(key: WatchKey, find: impl FnOnce() -> Option<PathBuf>) -> Option<Stop> {
    with_watched(|watched| {
        if !watched.contains_key(&key) {
            watched.insert(key.clone(), Watched::new(find()?));
        }
        let session = watched.get_mut(&key)?;
        if session.catch_up().is_err() {
            // Looked for again in the next round.
            watched.remove(&key);
            return None;
        }
        session.session.stop()
    })
}

/// The usage limit the session of this open run now stands at.
pub(crate) fn stop_of_run(
    paths: &FactoryPaths,
    instance: &str,
    _item: &QueueItem,
    run: &Run,
) -> Option<Stop> {
    let key = (paths.home.clone(), instance.to_string(), run.id.clone());
    match run.runtime.as_deref()? {
        CLAUDE => {
            let id = run.agent_session.as_deref()?;
            stop_in(key, || claude_file(id))
        }
        _ => None,
    }
}

// ---- pauses

/// The longest time ahead that a reset can be.
const LONGEST_DAYS: i64 = 32;
/// How long to wait when the reset time is not known.
const FIRST_DELAY_MINUTES: i64 = 5;

/// No run starts on the harness until `until`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pause {
    pub kind: Kind,
    pub since: DateTime<Utc>,
    pub until: DateTime<Utc>,
    /// `until` is the reset time on record, not the time of the next try.
    pub known: bool,
    /// The run or seat that showed it.
    pub by: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Harness {
    pause: Option<Pause>,
}

/// `state/pauses.json`: what holds for every project of this factory home.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    harnesses: BTreeMap<String, Harness>,
}

/// A pause that holds now, as the page shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Held {
    pub harness: String,
    pub kind: Kind,
    pub since: String,
    pub until: String,
    pub known: bool,
}

fn record_path(paths: &FactoryPaths) -> PathBuf {
    paths.state_dir().join("pauses.json")
}

fn load(path: &Path) -> Result<Record> {
    if !path.try_exists()? {
        return Ok(Record::default());
    }
    read_json(path)
}

/// Why the record of the pauses cannot be read. It then counts as no pause:
/// the next limit stop writes it anew.
pub fn problem(paths: &FactoryPaths) -> Option<String> {
    load(&record_path(paths))
        .err()
        .map(|error| format!("the record of paused harnesses counts as no pause: {error:#}"))
}

fn iso(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// The harnesses that are paused now.
pub fn held(paths: &FactoryPaths) -> Vec<Held> {
    let now = Utc::now();
    load(&record_path(paths))
        .unwrap_or_default()
        .harnesses
        .into_iter()
        .filter_map(|(harness, record)| {
            let pause = record.pause.filter(|pause| pause.until > now)?;
            Some(Held {
                harness,
                kind: pause.kind,
                since: iso(pause.since),
                until: iso(pause.until),
                known: pause.known,
            })
        })
        .collect()
}

/// Change the record under its lock. The queue lock may be held: this one is
/// always taken second.
fn change<T>(paths: &FactoryPaths, work: impl FnOnce(&mut Record) -> T) -> Result<T> {
    let _lock = FileLock::acquire(
        &paths.state_dir().join("pauses.lock"),
        std::time::Duration::from_secs(5),
        "the record of paused harnesses",
    )?;
    let path = record_path(paths);
    let mut record = load(&path).unwrap_or_default();
    let before = record.clone();
    let done = work(&mut record);
    if record != before {
        write_json(&path, &record)?;
    }
    Ok(done)
}

/// What a limit stop makes of a harness's record. Everything counts from the
/// stop, not from when it was noticed, so doing it again changes nothing.
fn after_stop(mut harness: Harness, stop: &Stop, by: &str) -> Harness {
    let reset = stop
        .until
        .filter(|until| *until > stop.at && *until <= stop.at + Duration::days(LONGEST_DAYS));
    let new = Pause {
        kind: stop.kind,
        since: stop.at,
        until: reset.unwrap_or(stop.at + Duration::minutes(FIRST_DELAY_MINUTES)),
        known: reset.is_some(),
        by: by.to_string(),
    };
    harness.pause = Some(match harness.pause.take() {
        // Into a pause that still holds.
        Some(pause) if pause.until > stop.at => {
            if new.known && (!pause.known || new.until > pause.until) {
                Pause {
                    since: pause.since,
                    ..new
                }
            } else {
                pause
            }
        }
        _ => new,
    });
    harness
}

/// Pause the harness of a run that stopped at a usage limit.
pub(crate) fn pause_for_run(paths: &FactoryPaths, run: &Run, stop: &Stop) -> Result<()> {
    let Some(name) = run.runtime.as_deref() else {
        bail!("no harness is on record for run {}", run.id);
    };
    pause(paths, name, stop, &run.id)
}

fn pause(paths: &FactoryPaths, name: &str, stop: &Stop, by: &str) -> Result<()> {
    let changed = change(paths, |record| {
        let harness = record.harnesses.entry(name.to_string()).or_default();
        let before = harness.pause.clone();
        *harness = after_stop(std::mem::take(harness), stop, by);
        harness.pause.clone().filter(|pause| {
            pause.until > Utc::now() && before.is_none_or(|before| before.until != pause.until)
        })
    })?;
    if let Some(pause) = changed {
        let until = if pause.known {
            format!("until {}", iso(pause.until))
        } else {
            format!("its reset time is not known, next try {}", iso(pause.until))
        };
        let _ = emit_event(
            paths,
            NewEvent {
                event: "harness-paused",
                detail: Some(name),
                message: &format!("{name} paused ({}): {until}", pause.kind.words()),
                ..NewEvent::default()
            },
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn time(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    const AT: &str = "2026-03-01T10:00:00.500Z";

    /// Claude Code's record of a refused request.
    fn refused(at: &str, kind: &str, resets: Option<&str>) -> Value {
        json!({
            "type": "assistant", "isSidechain": false, "timestamp": at,
            "message": {"role": "assistant", "content": [{"type": "text", "text": "limit"}]},
            "isApiErrorMessage": true, "error": "rate_limit",
            "apiError": "usage_limit_reached",
            "quotaLimits": {"rateLimitType": kind, "resetsAt": resets.map(|at| time(at).timestamp())},
        })
    }

    fn works(at: &str) -> Value {
        json!({"type": "assistant", "timestamp": at, "message": {"content": "on it"}})
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = crate::util::temp_sibling(&std::env::temp_dir().join(format!("limits-{tag}")));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn lines(records: &[Value]) -> String {
        records.iter().map(|record| format!("{record}\n")).collect()
    }

    fn stands(records: &[Value]) -> Option<Stop> {
        let file = scratch("claude").join("s.jsonl");
        fs::write(&file, lines(records)).unwrap();
        let mut session = Watched::new(file);
        session.catch_up().unwrap();
        session.session.stop()
    }

    #[test]
    fn a_refused_request_is_a_stop() {
        let reset = "2026-03-01T12:00:00Z";
        for (name, kind) in [
            ("five_hour", Kind::FiveHour),
            ("seven_day", Kind::Weekly),
            ("overage", Kind::Spend),
        ] {
            let stop = stands(&[works(AT), refused(AT, name, Some(reset))]).unwrap();
            assert_eq!(stop.kind, kind);
            assert_eq!(stop.at, time(AT));
            assert_eq!(stop.until, Some(time(reset)));
        }
        let no_time = stands(&[refused(AT, "five_hour", None)]).unwrap();
        assert_eq!(no_time.until, None);
        // Lines of the program's own that follow do not end it.
        let more = json!({"type": "system", "subtype": "turn_duration", "timestamp": AT});
        assert!(stands(&[refused(AT, "five_hour", Some(reset)), more]).is_some());
    }

    #[test]
    fn what_is_no_usage_limit_is_no_stop() {
        let reset = Some("2026-03-01T12:00:00Z");
        let stop = refused(AT, "five_hour", reset);
        let quoted = stop.to_string();
        let with = |key: &str, value: Value| {
            let mut record = stop.clone();
            record[key] = value;
            record
        };
        for (what, records) in [
            ("nothing", vec![]),
            (
                "in a prompt",
                vec![json!({"type": "user", "timestamp": AT, "message": {"content": quoted}})],
            ),
            (
                "in a text",
                vec![
                    json!({"type": "assistant", "timestamp": AT, "message": {"content": [{"type": "text", "text": quoted}]}}),
                ],
            ),
            (
                "in a result",
                vec![
                    json!({"type": "user", "timestamp": AT, "toolUseResult": stop, "message": {"content": [{"type": "tool_result", "content": quoted}]}}),
                ],
            ),
            (
                "worked on",
                vec![stop.clone(), works("2026-03-01T12:01:00Z")],
            ),
            ("a subagent's", vec![with("isSidechain", json!(true))]),
            ("one model's", vec![refused(AT, "seven_day_opus", reset)]),
            ("one model's", vec![refused(AT, "seven_day_sonnet", reset)]),
            ("an unknown kind", vec![refused(AT, "lunar", reset)]),
            ("short-term", vec![with("apiError", json!("rate_limited"))]),
            ("overloaded", vec![with("error", json!("overloaded"))]),
            ("no time", vec![with("timestamp", json!("soon"))]),
            (
                "another form",
                vec![with("quotaLimits", json!("five_hour"))],
            ),
        ] {
            assert_eq!(stands(&records), None, "{what}");
        }
    }

    #[test]
    fn a_file_is_read_on_from_its_last_complete_line() {
        let file = scratch("grows").join("s.jsonl");
        let stop = refused(AT, "five_hour", Some("2026-03-01T12:00:00Z")).to_string();
        let mut session = Watched::new(file.clone());
        assert!(session.catch_up().is_err());
        let (start, rest) = stop.split_at(40);
        fs::write(&file, format!("not json\n{start}")).unwrap();
        session.catch_up().unwrap();
        assert_eq!(session.offset, 9);
        assert_eq!(session.session.stop(), None);
        fs::write(&file, format!("not json\n{start}{rest}\n")).unwrap();
        session.catch_up().unwrap();
        assert!(session.session.stop().is_some());
        // A shorter file is another one.
        fs::write(&file, "{}\n").unwrap();
        session.catch_up().unwrap();
        assert_eq!(session.session.stop(), None);
    }

    fn stop(at: &str, until: Option<&str>) -> Stop {
        Stop {
            kind: Kind::Weekly,
            at: time(at),
            until: until.map(time),
        }
    }

    #[test]
    fn a_reset_time_counts_only_when_it_can_be_one() {
        let until = |reset| {
            let pause = after_stop(Harness::default(), &stop(AT, reset), "r1");
            let pause = pause.pause.unwrap();
            assert_eq!(pause.since, time(AT));
            (pause.known, iso(pause.until))
        };
        let unknown = (false, "2026-03-01T10:05:00Z".to_string());
        for good in ["2026-03-01T10:00:01Z", "2026-04-02T10:00:00Z"] {
            assert_eq!(until(Some(good)), (true, good.to_string()));
        }
        for bad in ["2026-03-01T10:00:00Z", "2026-04-03T10:00:00Z"] {
            assert_eq!(until(Some(bad)), unknown, "{bad}");
        }
        assert_eq!(until(None), unknown);
    }

    #[test]
    fn a_stop_into_a_pause_that_holds_never_shortens_it() {
        let after = |harness, at, until| after_stop(harness, &stop(at, until), "r");
        let noon = Some("2026-03-01T12:00:00Z");
        let known = after(Harness::default(), AT, noon);
        for same in [noon, None, Some("2026-03-01T11:00:00Z")] {
            assert_eq!(after(known.clone(), "2026-03-01T10:10:00Z", same), known);
        }
        let later = after(known, "2026-03-01T10:10:00Z", Some("2026-03-02T00:00:00Z"));
        let later = later.pause.unwrap();
        assert_eq!(iso(later.until), "2026-03-02T00:00:00Z");
        assert_eq!(later.since, time(AT));
        // A known time takes the place of an unknown one.
        let unknown = after(Harness::default(), AT, None);
        let known = after(
            unknown,
            "2026-03-01T10:01:00Z",
            Some("2026-03-01T10:02:00Z"),
        );
        let known = known.pause.unwrap();
        assert!(known.known);
        assert_eq!(iso(known.until), "2026-03-01T10:02:00Z");
    }
}
