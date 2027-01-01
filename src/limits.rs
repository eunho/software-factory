//! How the sessions of the harnesses end: at a usage limit, which pauses that
//! harness for every project of this factory home, or with another error
//! (`errors`).
//!
//! Only this module and `errors` know what the programs record. Each writes one JSON
//! record per line to a session file; a record counts only by its own
//! top-level fields, so a message somebody quotes never does. Anything
//! that cannot be read, or has an unknown form, is no stop. Nothing but the
//! harness, the kind, the code of an error, and times leaves this module.

use crate::errors::{self, SessionError};
use crate::queue::{self, QueueItem};
use crate::runs::{self, Run};
use crate::state::{emit_event, AgentSession, FactoryPaths, InstanceState, NewEvent, SeatState};
use crate::util::{hash_str, home_dir, read_json, write_json, FileLock};
use anyhow::{bail, Result};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

const CLAUDE: &str = "claude-code";
const CODEX: &str = "codex";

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

/// How the session of an open run now stands still.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum End {
    Limit(Stop),
    Error(SessionError),
    /// An error that is too new: the program may still go on by itself.
    TooNew,
}

/// How old an error is before it counts.
const ERROR_COUNTS_AFTER_SECONDS: i64 = 20;

/// The last error that ended a turn, and when.
type Failed = (DateTime<Utc>, SessionError);

/// `failed` at the time `now`. One from the future has no known age.
fn error_now((at, error): Failed, now: DateTime<Utc>) -> Option<End> {
    let wait = Duration::seconds(ERROR_COUNTS_AFTER_SECONDS);
    if now - at >= wait {
        Some(End::Error(error))
    } else {
        (at - now < wait).then_some(End::TooNew)
    }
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
    /// The error it stands at, a usage limit included.
    failed: Option<Failed>,
}

impl Claude {
    fn feed(&mut self, record: &Value) {
        // A subagent's records are not the session's own.
        if record["isSidechain"] == true {
            return;
        }
        // Any of these shows that the session went on.
        if matches!(
            record["type"].as_str(),
            Some("user" | "assistant" | "api-request")
        ) {
            self.failed = errors::claude(record).and_then(|error| Some((time_of(record)?, error)));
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

// ---- Codex

/// The errors the program ends a turn with at a usage limit.
const CODEX_LIMIT: &str = "usage_limit_exceeded";
const CODEX_SPEND_LIMITS: [&str; 4] = [
    "api_key_spend_limit_exceeded",
    "project_spend_limit_exceeded",
    "organization_spend_limit_exceeded",
    "gateway_spend_limit_exceeded",
];

/// The usage windows of a `token_count` record that has any.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Windows {
    at: DateTime<Utc>,
    /// Those used up: their length in minutes, and when they reset.
    full: Vec<(i64, DateTime<Utc>)>,
}

/// Where a Codex session stands after the records read so far.
#[derive(Debug, Default)]
struct Codex {
    /// When its last turn ended at a usage limit, and whether the error names
    /// a spend limit.
    stopped: Option<(DateTime<Utc>, bool)>,
    /// The error its last turn ended with, a usage limit included.
    failed: Option<Failed>,
    windows: Option<Windows>,
    /// The newest state of the limits, with or without windows.
    of_one_model: bool,
    reached: Option<String>,
}

impl Codex {
    fn feed(&mut self, record: &Value) {
        if record["type"] != "event_msg" {
            return;
        }
        let event = &record["payload"];
        match event["type"].as_str() {
            Some("task_started") => self.failed = None,
            Some("task_complete" | "turn_complete" | "turn_aborted") => {
                self.failed = errors::codex(&event["error"])
                    .and_then(|error| Some((time_of(record)?, error)));
            }
            _ => {}
        }
        match event["type"].as_str() {
            Some("task_started") => self.stopped = None,
            Some("task_complete" | "turn_complete") => {
                self.stopped = event["error"]["codex_error_info"]
                    .as_str()
                    .filter(|error| *error == CODEX_LIMIT || CODEX_SPEND_LIMITS.contains(error))
                    .and_then(|error| Some((time_of(record)?, error != CODEX_LIMIT)));
            }
            Some("token_count") if event["rate_limits"].is_object() => {
                let limits = &event["rate_limits"];
                self.of_one_model = !limits["limit_name"].is_null();
                self.reached = limits["rate_limit_reached_type"]
                    .as_str()
                    .map(str::to_string);
                let windows = [&limits["primary"], &limits["secondary"]];
                if self.of_one_model || !windows.iter().any(|window| window.is_object()) {
                    return;
                }
                let full = |window: &&Value| {
                    window["used_percent"]
                        .as_f64()
                        .filter(|used| *used >= 100.0)?;
                    Some((
                        window["window_minutes"].as_i64().unwrap_or(0),
                        unix_time(&window["resets_at"])?,
                    ))
                };
                if let Some(at) = time_of(record) {
                    self.windows = Some(Windows {
                        at,
                        full: windows.iter().filter_map(full).collect(),
                    });
                }
            }
            _ => {}
        }
    }

    /// When it stopped, if it stands at a usage limit now.
    fn stopped_at(&self) -> Option<DateTime<Utc>> {
        self.stopped
            .filter(|_| !self.of_one_model)
            .map(|(at, _)| at)
    }

    /// The stop in full. The stop itself has no time: that stands in the
    /// newest record with windows, here or else (`earlier`) in the file of
    /// another run.
    fn stop(&self, earlier: impl FnOnce(DateTime<Utc>) -> Option<Windows>) -> Option<Stop> {
        let at = self.stopped_at()?;
        let windows = self.windows.clone().or_else(|| earlier(at));
        // Work goes on once every full window has reset.
        let last = windows
            .into_iter()
            .flat_map(|windows| windows.full)
            .filter(|(_, reset)| can_be_reset(at, *reset))
            .max_by_key(|(_, reset)| *reset);
        let kind = match (&last, self.reached.as_deref()) {
            (Some((300, _)), _) => Kind::FiveHour,
            (Some((10080, _)), _) => Kind::Weekly,
            (Some(_), _) => Kind::Unknown,
            (None, Some(why)) if why.ends_with("_credits_depleted") => Kind::Credits,
            (None, Some(why)) if why.ends_with("_usage_limit_reached") => Kind::Spend,
            _ if self.stopped.is_some_and(|(_, spend)| spend) => Kind::Spend,
            _ => Kind::Unknown,
        };
        Some(Stop {
            kind,
            at,
            until: last.map(|(_, reset)| reset),
        })
    }
}

/// What the beginning of a Codex session file says: whose it is.
#[derive(Debug, Clone, Default)]
struct Head {
    id: String,
    /// Digests of the user messages before the agent's first own record. The
    /// program writes one itself before the typed prompt.
    prompts: Vec<String>,
}

/// How much of a file is looked through for its prompt.
const HEAD_BYTES: u64 = 1024 * 1024;

/// The head of a session file, and whether it can still grow. `None`: it is
/// not a session of its own.
fn read_head(file: &Path) -> std::io::Result<(Option<Head>, bool)> {
    let mut lines = BufReader::new(fs::File::open(file)?.take(HEAD_BYTES));
    let (mut head, mut line, mut read) = (Head::default(), Vec::new(), 0);
    loop {
        line.clear();
        read += lines.read_until(b'\n', &mut line)? as u64;
        if !line.ends_with(b"\n") {
            return Ok((Some(head), read < HEAD_BYTES));
        }
        let Ok(record) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        let payload = &record["payload"];
        match record["type"].as_str() {
            Some("session_meta") if !payload["forked_from_id"].is_null() => {
                return Ok((None, false));
            }
            Some("session_meta") => {
                head.id = payload["id"].as_str().unwrap_or_default().to_string();
            }
            Some("response_item") => {
                let role = payload["role"].as_str().unwrap_or_default();
                if !matches!(role, "user" | "developer" | "system") {
                    return Ok((Some(head), false));
                }
                // Such as the list of its tools, before any message.
                if payload["type"] != "message" {
                    continue;
                }
                if let Some(text) = payload["content"][0]["text"]
                    .as_str()
                    .filter(|_| role == "user")
                {
                    head.prompts.push(hash_str(text));
                }
            }
            _ => {}
        }
    }
}

/// The heads that cannot change any more: each file is looked into once.
static HEADS: Mutex<Option<HashMap<PathBuf, Option<Head>>>> = Mutex::new(None);

fn head_of(file: &Path) -> Option<Head> {
    let mut heads = HEADS.lock().unwrap_or_else(PoisonError::into_inner);
    let heads = heads.get_or_insert_with(HashMap::new);
    if let Some(known) = heads.get(file) {
        return known.clone();
    }
    let (head, grows) = read_head(file).ok()?;
    if !grows {
        heads.insert(file.to_path_buf(), head.clone());
    }
    head
}

/// The session files of the days around `start`, with their last change. The
/// folders are named by the local date of the start.
fn codex_files(home: &Path, start: DateTime<Utc>) -> Vec<(SystemTime, PathBuf)> {
    (-1..=1)
        .filter_map(|days| {
            let day = start + Duration::days(days);
            let day = day.format("sessions/%Y/%m/%d").to_string();
            fs::read_dir(home.join(day)).ok()
        })
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.path();
            file.extension().filter(|end| *end == "jsonl")?;
            Some((entry.metadata().ok()?.modified().ok()?, file))
        })
        .collect()
}

/// The file of a Codex session, its last change, and its id: the one `known`
/// names, or else the newest that began with `prompt` and is not older than
/// `start`. The program cannot be given an id.
fn codex_file(
    home: &Path,
    start: DateTime<Utc>,
    known: Option<&str>,
    prompt: impl FnOnce() -> Option<String>,
) -> Option<(SystemTime, PathBuf, String)> {
    let mut files = codex_files(home, start);
    if let Some(id) = known {
        let end = format!("-{id}.jsonl");
        return files
            .into_iter()
            .find(|(_, file)| file.to_string_lossy().ends_with(&end))
            .map(|(changed, file)| (changed, file, id.to_string()));
    }
    files.retain(|(changed, _)| *changed >= SystemTime::from(start));
    files.sort_by(|left, right| right.cmp(left));
    let prompt = hash_str(&prompt()?);
    files.into_iter().find_map(|(changed, file)| {
        let head = head_of(&file).filter(|head| head.prompts.contains(&prompt))?;
        Some((changed, file, head.id))
    })
}

fn start_of(run: &Run) -> Option<DateTime<Utc>> {
    let start = DateTime::parse_from_rfc3339(&run.started_at).ok()?;
    Some(start.with_timezone(&Utc))
}

/// The newest usage windows on record in the files of earlier factory runs on
/// Codex, in any project.
fn earlier_windows(
    paths: &FactoryPaths,
    home: &Path,
    except: (&str, &str),
    latest_start: DateTime<Utc>,
) -> Option<Windows> {
    // No window that was full longer ago can still be waited for.
    let oldest = Utc::now() - Duration::days(LONGEST_DAYS);
    let mut files = Vec::new();
    for state in crate::state::list_instances_lenient(paths).0 {
        let mut items: Option<Vec<QueueItem>> = None;
        for run in runs::list(paths, &state.name) {
            let Some(start) =
                start_of(&run).filter(|start| *start >= oldest && *start <= latest_start)
            else {
                continue;
            };
            if !run.per_run
                || run.runtime.as_deref() != Some(CODEX)
                || (state.name.as_str(), run.id.as_str()) == except
            {
                continue;
            }
            // From before the id was kept: found by its prompt.
            let prompt = || {
                let items = items.get_or_insert_with(|| {
                    let mut items = queue::archived_items(paths, &state.name);
                    items.extend(queue::load_all_items(paths, &state.name).unwrap_or_default());
                    items
                });
                let item = items.iter().rfind(|item| item.id == run.item)?;
                launch_prompt(&state, item, &run)
            };
            files.extend(codex_file(
                home,
                start,
                run.agent_session.as_deref(),
                prompt,
            ));
        }
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    let mut newest: Option<Windows> = None;
    for (changed, file, _) in files {
        if newest
            .as_ref()
            .is_some_and(|newest| changed < SystemTime::from(newest.at))
        {
            break;
        }
        let mut session = Watched::new(file, Session::Codex(Codex::default()));
        if session.catch_up().is_err() {
            continue;
        }
        if let Session::Codex(Codex {
            windows: Some(windows),
            ..
        }) = session.session
        {
            if newest.as_ref().is_none_or(|newest| windows.at > newest.at) {
                newest = Some(windows);
            }
        }
    }
    newest
}

// ---- session files

/// The prompt the run's session was started with.
fn launch_prompt(state: &InstanceState, item: &QueueItem, run: &Run) -> Option<String> {
    let seat = state.seats.iter().find(|seat| seat.address == run.seat)?;
    let packet = crate::agent::packet_of(item);
    Some(crate::agent::run_prompt(
        run,
        &state.name,
        &packet,
        &seat.startup_path,
    ))
}

/// The folder of Claude Code's own files.
fn claude_home() -> Option<PathBuf> {
    folder("CLAUDE_CONFIG_DIR", ".claude")
}

/// The folder of Codex's own files.
pub(crate) fn codex_home() -> Option<PathBuf> {
    folder("CODEX_HOME", ".codex")
}

fn folder(variable: &str, default: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_dir().ok().map(|home| home.join(default)))
}

/// The file of the Claude Code session `id`: the program names the folder
/// after the working directory in a way of its own, so each is looked into.
fn claude_file(id: &str) -> Option<PathBuf> {
    let projects = claude_home()?.join("projects");
    let name = format!("{id}.jsonl");
    fs::read_dir(projects)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join(&name))
        .find(|file| file.is_file())
}

#[derive(Debug)]
enum Session {
    Claude(Claude),
    Codex(Codex),
}

impl Session {
    fn failed(&self) -> Option<&Failed> {
        match self {
            Self::Claude(session) => session.failed.as_ref(),
            Self::Codex(session) => session.failed.as_ref(),
        }
    }
}

/// One session file, read as far as it had complete lines.
struct Watched {
    file: PathBuf,
    offset: u64,
    session: Session,
}

impl Watched {
    fn new(file: PathBuf, session: Session) -> Self {
        Self {
            file,
            offset: 0,
            session,
        }
    }

    /// Read what was added since.
    fn catch_up(&mut self) -> std::io::Result<()> {
        let mut file = fs::File::open(&self.file)?;
        if file.metadata()?.len() < self.offset {
            self.offset = 0;
            self.session = match &self.session {
                Session::Claude(_) => Session::Claude(Claude::default()),
                Session::Codex(_) => Session::Codex(Codex::default()),
            };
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
                match &mut self.session {
                    Session::Claude(session) => session.feed(&record),
                    Session::Codex(session) => session.feed(&record),
                }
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

/// How a session stands still; a usage limit comes first. `find` gives its file when it is not known
/// yet, `earlier` the newest usage windows of other Codex runs for a stop at
/// that time. A stop up to
/// `handled` is none: nothing more is read for it.
fn end_in(
    key: WatchKey,
    handled: Option<DateTime<Utc>>,
    find: impl FnOnce() -> Option<Watched>,
    earlier: impl FnOnce(DateTime<Utc>) -> Option<Windows>,
) -> Option<End> {
    with_watched(|watched| {
        if !watched.contains_key(&key) {
            watched.insert(key.clone(), find()?);
        }
        let session = watched.get_mut(&key)?;
        if session.catch_up().is_err() {
            // Looked for again in the next round.
            watched.remove(&key);
            return None;
        }
        let new = |at: &DateTime<Utc>| handled.is_none_or(|handled| *at > handled);
        let stop = match &session.session {
            Session::Claude(session) => session.stop().filter(|stop| new(&stop.at)),
            Session::Codex(session) => session
                .stopped_at()
                .filter(new)
                .and_then(|_| session.stop(earlier)),
        };
        stop.map(End::Limit)
            .or_else(|| error_now(session.session.failed()?.clone(), Utc::now()))
    })
}

/// How the session of this open run now stands still, if it does.
pub(crate) fn end_of_run(
    paths: &FactoryPaths,
    state: &InstanceState,
    item: &QueueItem,
    run: &Run,
) -> Option<End> {
    let known = run.agent_session.as_deref();
    end_of(
        paths,
        (&state.name, &run.id),
        &AgentSession {
            runtime: run.runtime.clone()?,
            started_at: start_of(run)?,
            id: run.agent_session.clone(),
        },
        None,
        // A run looks at those that began before it.
        |start, _| start,
        || launch_prompt(state, item, run),
        |id| {
            if known.is_none() {
                let keep = |run: &mut Run| run.agent_session = Some(id);
                let _ = runs::update(paths, &state.name, &run.id, keep);
            }
        },
    )
}

/// The usage limit the latest session of an on-demand seat, live or not, now
/// stands at. `None` also when that stop was handled.
pub(crate) fn stop_of_seat(
    paths: &FactoryPaths,
    state: &InstanceState,
    seat: &SeatState,
) -> Option<Stop> {
    let session = seat.agent.as_ref()?;
    let handled = load(&record_path(paths))
        .unwrap_or_default()
        .seats
        .get(&seat.address)
        .and_then(|seat| seat.handled);
    let end = end_of(
        paths,
        (&state.name, &watched_as(seat)?),
        session,
        handled,
        // Its session stays open for long: runs that began meanwhile count too.
        |_, stopped| stopped,
        || {
            Some(crate::agent::seat_prompt(
                &seat.address,
                &seat.member,
                &state.name,
                &seat.startup_path,
            ))
        },
        |_| {},
    );
    // A person may be using that session, and sees another error there.
    match end {
        Some(End::Limit(stop)) => Some(stop),
        _ => None,
    }
}

/// How the session of an on-demand seat is called among the watched ones.
pub(crate) fn watched_as(seat: &SeatState) -> Option<String> {
    let session = seat.agent.as_ref()?;
    Some(format!("{} {}", seat.address, session.started_at))
}

/// How this session stands still. Its id is kept on the session
/// when there is one; `found` gets that of a Codex session. A stop up to
/// `handled` is none. Usage windows are taken from other runs that began up to
/// `latest`, given the start of the session and the time of the stop.
fn end_of(
    paths: &FactoryPaths,
    (instance, name): (&str, &str),
    session: &AgentSession,
    handled: Option<DateTime<Utc>>,
    latest: impl FnOnce(DateTime<Utc>, DateTime<Utc>) -> DateTime<Utc>,
    prompt: impl FnOnce() -> Option<String>,
    found: impl FnOnce(String),
) -> Option<End> {
    let key = (paths.home.clone(), instance.to_string(), name.to_string());
    let start = session.started_at;
    let known = session.id.as_deref();
    match session.runtime.as_str() {
        CLAUDE => {
            let find = || {
                let session = Session::Claude(Claude::default());
                Some(Watched::new(claude_file(known?)?, session))
            };
            end_in(key, handled, find, |_| None)
        }
        CODEX => {
            let home = codex_home()?;
            let find = || {
                let (_, file, id) = codex_file(&home, start, known, prompt)?;
                found(id);
                Some(Watched::new(file, Session::Codex(Codex::default())))
            };
            end_in(key, handled, find, |at| {
                earlier_windows(paths, &home, (instance, name), latest(start, at))
            })
        }
        _ => None,
    }
}

// ---- pauses

/// The longest time ahead that a reset can be.
const LONGEST_DAYS: i64 = 32;
/// How long to wait when the reset time is not known: at first, and at most
/// after doubling it.
const FIRST_DELAY_MINUTES: i64 = 5;
const LONGEST_DELAY_MINUTES: i64 = 120;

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
    /// The last pause whose reset time was not known.
    unknown: Option<Unknown>,
    /// When a person last ended a pause: stops from before do not pause again.
    ended_by_person_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Unknown {
    since: DateTime<Utc>,
    until: DateTime<Utc>,
    minutes: i64,
}

/// `state/pauses.json`: what holds for every project of this factory home.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    harnesses: BTreeMap<String, Harness>,
    /// The on-demand seats, by address.
    seats: BTreeMap<String, Seat>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Seat {
    /// The latest limit stop of its session that was handled.
    handled: Option<DateTime<Utc>>,
    /// Something was held back from it: once its harness is not paused, it is
    /// started, or told to go on.
    to_tell: bool,
    /// When it was last told so: its next try began then.
    told_at: Option<DateTime<Utc>>,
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

/// The pause of a harness, if one holds now.
pub(crate) fn pause_on(paths: &FactoryPaths, harness: &str) -> Option<Held> {
    held(paths).into_iter().find(|held| held.harness == harness)
}

impl Held {
    /// `claude-code is paused (weekly limit): until <time>`.
    pub(crate) fn words(&self) -> String {
        let end = if self.known {
            format!("until {}", self.until)
        } else {
            format!("its reset time is not known, next try {}", self.until)
        };
        format!("{} is paused ({}): {end}", self.harness, self.kind.words())
    }
}

/// Whether nothing may be started for, or typed into, this on-demand seat now:
/// its harness is paused. It is told once afterwards.
pub(crate) fn hold_back(paths: &FactoryPaths, seat: &SeatState) -> Result<Option<Held>> {
    let runtime = seat
        .agent
        .as_ref()
        .map_or(&seat.runtime, |session| &session.runtime);
    // A session that is gone does not decide what the next one runs on.
    let runtime = if crate::supervise::tmux_has_session(&seat.session) {
        runtime
    } else {
        &seat.runtime
    };
    let Some(pause) = pause_on(paths, runtime).filter(|_| seat.launch.is_some()) else {
        return Ok(None);
    };
    change(paths, |record| {
        record
            .seats
            .entry(seat.address.clone())
            .or_default()
            .to_tell = true;
    })?;
    Ok(Some(pause))
}

/// Whether something was held back from the seat.
pub(crate) fn is_to_tell(paths: &FactoryPaths, seat: &SeatState) -> bool {
    load(&record_path(paths))
        .unwrap_or_default()
        .seats
        .get(&seat.address)
        .is_some_and(|seat| seat.to_tell)
}

/// The seat is told now. Kept before it is, so that it is told once.
pub(crate) fn told(paths: &FactoryPaths, seat: &SeatState) -> Result<()> {
    change(paths, |record| {
        let seat = record.seats.entry(seat.address.clone()).or_default();
        seat.to_tell = false;
        seat.told_at = Some(Utc::now());
    })
}

/// The stop of the seat's session is dealt with.
pub(crate) fn seat_handled(paths: &FactoryPaths, seat: &SeatState, stop: &Stop) -> Result<()> {
    change(paths, |record| {
        let seat = record.seats.entry(seat.address.clone()).or_default();
        seat.handled = Some(stop.at);
        seat.to_tell = true;
    })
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

/// Whether a limit that stopped a session at `at` may reset at `reset`.
fn can_be_reset(at: DateTime<Utc>, reset: DateTime<Utc>) -> bool {
    reset > at && reset <= at + Duration::days(LONGEST_DAYS)
}

/// What a limit stop makes of a harness's record. Everything counts from the
/// stop, not from when it was noticed, so doing it again changes nothing.
/// `started` is when the stopped session began, or was told to go on; `worked_since` says whether a
/// run on the harness ended in another way since a time.
fn after_stop(
    mut harness: Harness,
    stop: &Stop,
    by: &str,
    started: DateTime<Utc>,
    worked_since: impl FnOnce(DateTime<Utc>) -> bool,
) -> Harness {
    let reset = stop.until.filter(|reset| can_be_reset(stop.at, *reset));
    if harness.ended_by_person_at.is_some_and(|at| stop.at <= at) {
        return harness;
    }
    // One that still held when the session stopped.
    let holding = harness.pause.take().filter(|pause| pause.until > stop.at);
    let until = match (reset, &holding) {
        (Some(reset), Some(pause)) if pause.known && pause.until >= reset => {
            harness.pause = holding;
            return harness;
        }
        (Some(reset), _) => reset,
        (None, Some(_)) => {
            harness.pause = holding;
            return harness;
        }
        (None, None) => {
            let minutes = match &harness.unknown {
                Some(last) if !worked_since(last.since) => {
                    // The start of a run is kept in whole seconds.
                    if started.timestamp() >= last.until.timestamp() {
                        (last.minutes * 2).min(LONGEST_DELAY_MINUTES)
                    } else {
                        // Stopped by the same limit as the run before.
                        last.minutes
                    }
                }
                _ => FIRST_DELAY_MINUTES,
            };
            let until = stop.at + Duration::minutes(minutes);
            harness.unknown = Some(Unknown {
                since: stop.at,
                until,
                minutes,
            });
            until
        }
    };
    harness.pause = Some(Pause {
        kind: stop.kind,
        since: holding.map_or(stop.at, |pause| pause.since),
        until,
        known: reset.is_some(),
        by: by.to_string(),
    });
    harness
}

/// Whether a run on the harness, in any project, ended since `time` in another
/// way than by a limit, another error, or a failed start.
fn worked_since(paths: &FactoryPaths, name: &str, time: DateTime<Utc>) -> bool {
    let ended = |run: &Run| {
        let ended = DateTime::parse_from_rfc3339(run.ended_at.as_deref()?).ok()?;
        Some(ended >= time)
    };
    crate::state::list_instances_lenient(paths)
        .0
        .iter()
        .flat_map(|state| runs::list(paths, &state.name))
        .any(|run| {
            run.runtime.as_deref() == Some(name)
                && !matches!(
                    run.outcome.as_deref(),
                    Some("usage-limit" | "launch-failed" | "session-error")
                )
                && ended(&run) == Some(true)
        })
}

/// A person ends the pause of a harness: waiting work starts in the next round.
pub(crate) fn resume(paths: &FactoryPaths, name: &str) -> Result<()> {
    let ended = change(paths, |record| {
        let now = Utc::now();
        let Some(harness) = record.harnesses.get_mut(name) else {
            return false;
        };
        if harness.pause.take().is_none_or(|pause| pause.until <= now) {
            return false;
        }
        harness.ended_by_person_at = Some(now);
        if let Some(unknown) = &mut harness.unknown {
            unknown.until = unknown.until.min(now);
        }
        true
    })?;
    if !ended {
        bail!("{name} is not paused now; look again");
    }
    let _ = emit_event(
        paths,
        NewEvent {
            event: "harness-resumed",
            detail: Some(name),
            message: &format!("a person ended the pause of {name}"),
            ..NewEvent::default()
        },
    );
    Ok(())
}

/// Pause the harness of a run that stopped at a usage limit.
pub(crate) fn pause_for_run(paths: &FactoryPaths, run: &Run, stop: &Stop) -> Result<()> {
    let Some(name) = run.runtime.as_deref() else {
        bail!("no harness is on record for run {}", run.id);
    };
    let started = start_of(run).unwrap_or(stop.at);
    pause(paths, name, stop, &run.id, started)
}

/// Pause the harness of an on-demand seat whose session stopped at a limit.
pub(crate) fn pause_for_seat(paths: &FactoryPaths, seat: &SeatState, stop: &Stop) -> Result<()> {
    let Some(session) = &seat.agent else {
        bail!("no session is on record for {}", seat.address);
    };
    // One session lasts from pause to pause: a try begins when it is told to go on.
    let told_at = load(&record_path(paths))
        .unwrap_or_default()
        .seats
        .get(&seat.address)
        .and_then(|seat| seat.told_at)
        .filter(|told_at| *told_at <= stop.at);
    let started = told_at.map_or(session.started_at, |told_at| {
        told_at.max(session.started_at)
    });
    pause(paths, &session.runtime, stop, &seat.address, started)
}

fn pause(
    paths: &FactoryPaths,
    name: &str,
    stop: &Stop,
    by: &str,
    started: DateTime<Utc>,
) -> Result<()> {
    let changed = change(paths, |record| {
        let harness = record.harnesses.entry(name.to_string()).or_default();
        let before = harness.pause.clone();
        *harness = after_stop(std::mem::take(harness), stop, by, started, |time| {
            worked_since(paths, name, time)
        });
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
        let mut session = Watched::new(file, Session::Claude(Claude::default()));
        session.catch_up().unwrap();
        stop_of(&session)
    }

    fn stop_of(watched: &Watched) -> Option<Stop> {
        match &watched.session {
            Session::Claude(session) => session.stop(),
            Session::Codex(session) => session.stop(|_| None),
        }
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

    /// The kind of the error a session with these records stands at.
    fn fails(session: Session, records: &[Value]) -> Option<errors::Kind> {
        let file = scratch("fails").join("s.jsonl");
        fs::write(&file, lines(records)).unwrap();
        let mut session = Watched::new(file, session);
        session.catch_up().unwrap();
        session.session.failed().map(|(_, error)| error.kind)
    }

    #[test]
    fn a_claude_code_session_stands_at_its_last_error_until_it_goes_on() {
        let kind = |records: &[Value]| fails(Session::Claude(Claude::default()), records);
        let error = json!({
            "type": "assistant", "timestamp": AT, "isApiErrorMessage": true,
            "error": "server_error", "apiErrorStatus": 529,
            "message": {"content": [{"type": "text", "text": "SECRET-TEXT"}]},
        });
        let with = |key: &str, value: Value| {
            let mut record = error.clone();
            record[key] = value;
            record
        };
        let own = |kind: &str| json!({"type": kind, "timestamp": AT, "message": {"content": "x"}});
        let overloaded = Some(errors::Kind::Overloaded);
        assert_eq!(kind(&[own("user"), error.clone()]), overloaded);
        // Lines of the program's own, and a subagent's, do not go on.
        let after = json!({"type": "system", "subtype": "turn_duration", "timestamp": AT});
        let mut subagent = works(AT);
        subagent["isSidechain"] = json!(true);
        assert_eq!(kind(&[error.clone(), after, subagent]), overloaded);
        for next in ["user", "assistant", "api-request"] {
            assert_eq!(kind(&[error.clone(), own(next)]), None, "{next}");
        }
        // The last one counts.
        let last = with("error", json!("billing_error"));
        let access = Some(errors::Kind::Access);
        assert_eq!(kind(&[error.clone(), last]), access);
        let quoted = error.to_string();
        for (what, record) in [
            ("a subagent's", with("isSidechain", json!(true))),
            ("no time", with("timestamp", json!("soon"))),
            ("another form", with("isApiErrorMessage", json!("yes"))),
            (
                "its own retry",
                json!({"type": "system", "subtype": "api_error", "timestamp": AT, "error": "server_error"}),
            ),
            (
                "a refused answer it tries again",
                json!({"type": "assistant", "timestamp": AT, "message": {"stop_reason": "refusal"}}),
            ),
            (
                "in a prompt",
                json!({"type": "user", "timestamp": AT, "message": {"content": quoted}}),
            ),
            (
                "in a text",
                json!({"type": "assistant", "timestamp": AT, "message": {"content": [{"type": "text", "text": quoted}]}}),
            ),
            (
                "in a result",
                json!({"type": "user", "timestamp": AT, "toolUseResult": error, "message": {"content": quoted}}),
            ),
        ] {
            assert_eq!(kind(&[record]), None, "{what}");
        }
        // A usage limit that is no stop is another error.
        let one_model = refused(AT, "seven_day_opus", None);
        assert_eq!(
            kind(std::slice::from_ref(&one_model)),
            Some(errors::Kind::Other)
        );
        assert_eq!(stands(&[one_model]), None);
    }

    #[test]
    fn a_codex_session_stands_at_its_last_error_until_it_goes_on() {
        let kind = |records: &[Value]| fails(Session::Codex(Codex::default()), records);
        let refused = ended(AT, json!("cyber_policy"));
        let stands = Some(errors::Kind::Refused);
        for name in ["task_complete", "turn_complete", "turn_aborted"] {
            let mut record = refused.clone();
            record["payload"]["type"] = json!(name);
            assert_eq!(kind(&[record]), stands, "{name}");
        }
        // A command that was still running.
        let command = event(AT, json!({"type": "item_completed", "item": {}}));
        assert_eq!(kind(&[refused.clone(), command]), stands);
        let started = event(AT, json!({"type": "task_started"}));
        assert_eq!(kind(&[refused.clone(), started.clone()]), None);
        for name in ["task_complete", "turn_aborted"] {
            let fine = event(AT, json!({"type": name, "error": null}));
            assert_eq!(kind(&[refused.clone(), fine]), None, "{name}");
        }
        let quoted = refused.to_string();
        let item =
            |payload: Value| json!({"timestamp": AT, "type": "response_item", "payload": payload});
        for (what, record) in [
            ("no time", ended("soon", json!("cyber_policy"))),
            (
                "another form",
                event(
                    AT,
                    json!({"type": "task_complete", "error": "cyber_policy"}),
                ),
            ),
            (
                "another record",
                event(
                    AT,
                    json!({"type": "error", "codex_error_info": "cyber_policy"}),
                ),
            ),
            (
                "in a text",
                item(json!({"type": "message", "content": [{"text": quoted}]})),
            ),
            (
                "in an output",
                item(json!({"type": "function_call_output", "output": quoted})),
            ),
            ("as an output", item(refused["payload"].clone())),
            (
                "a message of the agent",
                event(AT, json!({"type": "agent_message", "message": quoted})),
            ),
        ] {
            assert_eq!(kind(&[record]), None, "{what}");
        }
    }

    #[test]
    fn an_error_counts_once_it_is_twenty_seconds_old() {
        let now = time(AT);
        let after = |seconds: i64| {
            let error = errors::codex(&json!({"codex_error_info": "other"})).unwrap();
            error_now((now - Duration::seconds(seconds), error), now)
        };
        assert!(matches!(after(20), Some(End::Error(_))));
        assert_eq!(after(19), Some(End::TooNew));
        assert_eq!(after(-19), Some(End::TooNew));
        // Nobody knows how old it is: a silent run like any other.
        assert_eq!(after(-20), None);
    }

    #[test]
    fn a_file_is_read_on_from_its_last_complete_line() {
        let file = scratch("grows").join("s.jsonl");
        let stop = refused(AT, "five_hour", Some("2026-03-01T12:00:00Z")).to_string();
        let mut session = Watched::new(file.clone(), Session::Claude(Claude::default()));
        assert!(session.catch_up().is_err());
        let (start, rest) = stop.split_at(40);
        fs::write(&file, format!("not json\n{start}")).unwrap();
        session.catch_up().unwrap();
        assert_eq!(session.offset, 9);
        assert_eq!(stop_of(&session), None);
        fs::write(&file, format!("not json\n{start}{rest}\n")).unwrap();
        session.catch_up().unwrap();
        assert!(stop_of(&session).is_some());
        // A shorter file is another one.
        fs::write(&file, "{}\n").unwrap();
        session.catch_up().unwrap();
        assert_eq!(stop_of(&session), None);
    }

    fn event(at: &str, payload: Value) -> Value {
        json!({"timestamp": at, "type": "event_msg", "payload": payload})
    }

    /// Codex's record of a turn that ended with an error.
    fn ended(at: &str, error: Value) -> Value {
        event(
            at,
            json!({"type": "task_complete", "error": {"message": "x", "codex_error_info": error}}),
        )
    }

    fn window(used: f64, minutes: i64, resets: &str) -> Value {
        json!({"used_percent": used, "window_minutes": minutes, "resets_at": time(resets).timestamp()})
    }

    fn counts(at: &str, limits: Value) -> Value {
        event(at, json!({"type": "token_count", "rate_limits": limits}))
    }

    fn codex(records: &[Value]) -> Codex {
        let mut session = Codex::default();
        for record in records {
            session.feed(record);
        }
        session
    }

    const HOURS: &str = "2026-03-01T12:00:00Z";
    const WEEK: &str = "2026-03-05T00:00:00Z";

    #[test]
    fn a_codex_stop_has_the_time_and_kind_of_its_full_window() {
        let stop = |five: f64, week: f64| {
            let limits = json!({"primary": window(five, 300, HOURS), "secondary": window(week, 10080, WEEK)});
            codex(&[counts(AT, limits), ended(AT, json!(CODEX_LIMIT))])
                .stop(|_| None)
                .unwrap()
        };
        let is = |stop: Stop| (stop.kind, stop.until.map(iso));
        let at = |time: &str| Some(time.to_string());
        assert_eq!(is(stop(100.0, 20.0)), (Kind::FiveHour, at(HOURS)));
        assert_eq!(is(stop(20.0, 100.0)), (Kind::Weekly, at(WEEK)));
        // Both: work goes on after the later one. More than all can be used.
        assert_eq!(is(stop(104.5, 100.0)), (Kind::Weekly, at(WEEK)));
        assert_eq!(is(stop(99.9, 20.0)), (Kind::Unknown, None));
        // By length, not by position.
        let turned = json!({"primary": window(100.0, 10080, WEEK), "secondary": null});
        let turned = codex(&[counts(AT, turned), ended(AT, json!(CODEX_LIMIT))]);
        assert_eq!(is(turned.stop(|_| None).unwrap()), (Kind::Weekly, at(WEEK)));
    }

    #[test]
    fn a_codex_stop_without_windows_looks_further_back() {
        let full =
            json!({"primary": window(100.0, 300, HOURS), "secondary": window(3.0, 10080, WEEK)});
        let empty = |why: &str| {
            counts(
                AT,
                json!({"limit_name": null, "primary": null, "secondary": null, "rate_limit_reached_type": why}),
            )
        };
        let depleted = "workspace_owner_credits_depleted";
        let own = codex(&[
            counts(AT, full),
            empty(depleted),
            ended(AT, json!(CODEX_LIMIT)),
        ]);
        let own = own.stop(|_| panic!("its own file has windows")).unwrap();
        assert_eq!((own.kind, own.until), (Kind::FiveHour, Some(time(HOURS))));

        let bare = |why: &str, error: &str| codex(&[empty(why), ended(AT, json!(error))]);
        let other = Windows {
            at: time(AT),
            full: vec![(10080, time(WEEK))],
        };
        let found = bare(depleted, CODEX_LIMIT).stop(|_| Some(other)).unwrap();
        assert_eq!((found.kind, found.until), (Kind::Weekly, Some(time(WEEK))));
        // A window that reset before the stop says nothing about it.
        let over = Windows {
            at: time(AT),
            full: vec![(300, time("2026-03-01T09:00:00Z"))],
        };
        let stop = bare(depleted, CODEX_LIMIT).stop(|_| Some(over)).unwrap();
        assert_eq!((stop.kind, stop.until), (Kind::Credits, None));

        let kind = |why, error| bare(why, error).stop(|_| None).unwrap().kind;
        assert_eq!(
            kind("workspace_member_usage_limit_reached", CODEX_LIMIT),
            Kind::Spend
        );
        assert_eq!(kind("something_new", CODEX_LIMIT), Kind::Unknown);
        for error in CODEX_SPEND_LIMITS {
            assert_eq!(kind("something_new", error), Kind::Spend, "{error}");
        }
    }

    #[test]
    fn nothing_more_is_read_for_a_stop_that_was_handled() {
        let file = scratch("handled").join("s.jsonl");
        fs::write(&file, lines(&[ended(AT, json!(CODEX_LIMIT))])).unwrap();
        let stop = |handled: Option<&str>, earlier: fn(DateTime<Utc>) -> Option<Windows>| {
            let key = (file.clone(), "demo".to_string(), "lead".to_string());
            let find = || Some(Watched::new(file.clone(), Session::Codex(Codex::default())));
            match end_in(key, handled.map(time), find, earlier) {
                Some(End::Limit(stop)) => Some(stop),
                _ => None,
            }
        };
        assert!(stop(None, |_| None).is_some());
        assert!(stop(Some("2026-03-01T09:00:00Z"), |_| None).is_some());
        assert_eq!(stop(Some(AT), |_| panic!("other files are read")), None);
    }

    #[test]
    fn what_is_no_codex_usage_limit_is_no_stop() {
        let full = |name: Value| {
            counts(
                AT,
                json!({"limit_name": name, "primary": window(100.0, 300, HOURS)}),
            )
        };
        let stop = ended(AT, json!(CODEX_LIMIT));
        let quoted = stop.to_string();
        for (what, records) in [
            ("a full window", vec![full(Value::Null)]),
            (
                "worked on",
                vec![stop.clone(), event(AT, json!({"type": "task_started"}))],
            ),
            ("one model's", vec![full(json!("GPT-X")), stop.clone()]),
            ("short-term", vec![ended(AT, json!("rate_limit_exceeded"))]),
            (
                "a budget",
                vec![ended(AT, json!("session_budget_exceeded"))],
            ),
            ("overloaded", vec![ended(AT, json!("server_overloaded"))]),
            (
                "an object",
                vec![ended(AT, json!({"usage_limit_exceeded": {}}))],
            ),
            (
                "no error",
                vec![event(AT, json!({"type": "task_complete", "error": null}))],
            ),
            (
                "in a message",
                vec![
                    json!({"timestamp": AT, "type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": quoted}]}}),
                ],
            ),
            (
                "in a result",
                vec![json!({"timestamp": AT, "type": "response_item", "payload": stop["payload"]})],
            ),
        ] {
            assert_eq!(codex(&records).stop(|_| None), None, "{what}");
        }
        // The windows of one model are not the harness's.
        let session = codex(&[
            full(json!("GPT-X")),
            counts(AT, json!({"primary": null})),
            stop,
        ]);
        assert_eq!(session.stop(|_| None).unwrap().until, None);
    }

    #[test]
    fn a_codex_session_is_found_by_the_prompt_it_began_with() {
        let home = scratch("codex");
        let start = Utc::now();
        let day = home.join(start.format("sessions/%Y/%m/%d").to_string());
        fs::create_dir_all(&day).unwrap();
        let says = |role: &str, text: &str| json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": "input_text", "text": text}]}});
        let meta = |id: &str, fork: Value| json!({"type": "session_meta", "payload": {"id": id, "forked_from_id": fork}});
        // The program lists its tools before any message.
        let tools = json!({"type": "response_item", "payload": {"type": "additional_tools", "role": "developer", "content": [{"text": "PROMPT"}]}});
        let calls =
            json!({"type": "response_item", "payload": {"type": "function_call", "name": "x"}});
        let write = |id: &str, records: &[Value]| {
            fs::write(day.join(format!("rollout-x-{id}.jsonl")), lines(records)).unwrap()
        };
        let none = Value::Null;
        // Two that only quote it, before and after the agent's first record.
        write(
            "quote",
            &[meta("quote", none.clone()), says("user", "Look: PROMPT")],
        );
        write(
            "later",
            &[
                meta("later", none.clone()),
                says("assistant", "Hi"),
                says("user", "PROMPT"),
            ],
        );
        write(
            "called",
            &[
                meta("called", none.clone()),
                tools.clone(),
                calls,
                says("user", "PROMPT"),
            ],
        );
        write(
            "fork",
            &[meta("fork", json!("own")), says("user", "PROMPT")],
        );
        let find = |start, known| {
            let prompt = || Some("PROMPT".to_string());
            codex_file(&home, start, known, prompt).map(|(_, _, id)| id)
        };
        let start = start - Duration::seconds(2);
        assert_eq!(find(start, None), None);
        write("own", &[meta("own", none), tools.clone()]);
        assert_eq!(find(start, None), None);
        write(
            "own",
            &[
                meta("own", Value::Null),
                tools,
                says("developer", "rules"),
                says("user", "rules"),
                says("user", "PROMPT"),
            ],
        );
        assert_eq!(find(start, None).as_deref(), Some("own"));
        assert_eq!(find(start, Some("quote")).as_deref(), Some("quote"));
        assert_eq!(find(start, Some("gone")), None);
        // Files from before the start belong to somebody else.
        assert_eq!(find(start + Duration::minutes(5), None), None);
    }

    fn stop(at: &str, until: Option<&str>) -> Stop {
        Stop {
            kind: Kind::Weekly,
            at: time(at),
            until: until.map(time),
        }
    }

    #[test]
    fn a_turn_that_ends_after_the_wrap_up_note_is_a_stop() {
        let note = |note: &str| json!({"type": "user", "isMeta": true, "usageLimitNote": note, "message": {"content": "x"}});
        let end = |at: &str| json!({"type": "system", "subtype": "turn_duration", "timestamp": at});
        let next = "2026-03-01T10:09:00Z";
        let stop = stands(&[works(AT), note("wrap_up"), works(AT), end(next)]).unwrap();
        assert_eq!(
            (stop.kind, stop.at, stop.until),
            (Kind::FiveHour, time(next), None)
        );
        // The turn goes on, the note was taken back, or it goes on by itself.
        for records in [
            vec![note("wrap_up"), works(AT)],
            vec![end(AT), note("wrap_up"), works(AT)],
            vec![note("wrap_up"), note("release"), end(AT)],
            vec![note("wrap_up"), end(AT), note("release")],
            vec![note("wrap_up"), end(AT), works(next), end(next)],
            vec![
                json!({"type": "user", "usageLimitNote": "wrap_up"}),
                end(AT),
            ],
        ] {
            assert_eq!(stands(&records), None, "{records:?}");
        }
        // Refused after it: that one names the time.
        let reset = "2026-03-01T12:00:00Z";
        let stop = stands(&[
            note("wrap_up"),
            refused(AT, "five_hour", Some(reset)),
            end(AT),
        ]);
        assert_eq!(stop.unwrap().until, Some(time(reset)));
    }

    #[test]
    fn the_wait_for_an_unknown_time_doubles_up_to_two_hours() {
        let minutes = |harness: &Harness| {
            let pause = harness.pause.as_ref().unwrap();
            (pause.until - pause.since).num_minutes()
        };
        let mut harness = Harness::default();
        for wait in [5, 10, 20, 40, 80, 120, 120] {
            // Each try starts when the pause before is over, and stops at once.
            let started = harness.pause.as_ref().map_or(time(AT), |pause| pause.until);
            let at = started + Duration::seconds(20);
            let stop = Stop {
                kind: Kind::Unknown,
                at,
                until: None,
            };
            harness = after_stop(harness, &stop, "r", started, |_| false);
            assert_eq!(minutes(&harness), wait);
            // Doing it again changes nothing.
            let again = after_stop(harness.clone(), &stop, "r", started, |_| false);
            assert_eq!(again, harness);
            // Another run that worked before the pause, stopped in it or later.
            for late in [1, wait * 60 + 5] {
                let stop = Stop {
                    at: at + Duration::seconds(late),
                    ..stop.clone()
                };
                let other = after_stop(harness.clone(), &stop, "s", time(AT), |_| false);
                assert_eq!(minutes(&other), wait);
            }
        }
        // Runs keep whole seconds: one begun in the second the pause ended is
        // the next try.
        let mut first = after_stop(Harness::default(), &stop(AT, None), "r", time(AT), |_| {
            false
        });
        let began = time("2026-03-01T10:05:00Z");
        assert!(began < first.pause.as_ref().unwrap().until);
        first = after_stop(
            first,
            &stop("2026-03-01T10:05:02Z", None),
            "r",
            began,
            |_| false,
        );
        assert_eq!(minutes(&first), 10);
        // A run ended in another way since.
        let started = harness.pause.as_ref().unwrap().until;
        let stop = Stop {
            kind: Kind::Unknown,
            at: started,
            until: None,
        };
        assert_eq!(
            minutes(&after_stop(harness, &stop, "r", started, |_| true)),
            5
        );
    }

    #[test]
    fn only_a_run_that_ended_otherwise_shortens_the_wait() {
        let paths = FactoryPaths::with_home(scratch("worked"));
        let state: InstanceState = serde_json::from_value(json!({
            "name": "demo", "spec_name": "x", "cwd": ".", "host": "x", "created_at": AT,
            "updated_at": AT, "status": "running", "seats": [],
        }))
        .unwrap();
        fs::create_dir_all(paths.instance_dir("demo")).unwrap();
        crate::state::save_instance(&paths, &state).unwrap();
        for (outcome, worked) in [
            ("usage-limit", false),
            ("launch-failed", false),
            ("session-error", false),
            ("stalled", true),
            ("done", true),
        ] {
            let run = serde_json::from_value(json!({
                "id": "q-0001-r1", "item": "q-0001", "seat": "x", "runtime": CODEX,
                "started_at": AT, "heartbeat_at": AT, "ended_at": AT, "outcome": outcome,
                "error": {"kind": "other"},
            }))
            .unwrap();
            runs::save(&paths, "demo", &run).unwrap();
            assert_eq!(worked_since(&paths, CODEX, time(AT)), worked, "{outcome}");
        }
    }

    #[test]
    fn a_reset_time_counts_only_when_it_can_be_one() {
        let until = |reset| {
            let pause = after_stop(Harness::default(), &stop(AT, reset), "r1", time(AT), |_| {
                false
            });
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
        let after =
            |harness, at, until| after_stop(harness, &stop(at, until), "r", time(AT), |_| false);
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
