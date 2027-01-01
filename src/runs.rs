//! Run records: one file per claim of a queue item.
//!
//! A run is the factory's own account of an attempt: who claimed which item,
//! at which branch head, when it last showed life, and how it ended. The
//! queue item names its current run (`QueueItem::run`); that name is the
//! fencing token, so a run the watchdog took back cannot close the item that
//! a newer run now holds. Attempt caps count runs, not the `attempts` map an
//! agent writes into `status.json`.

use crate::errors::{Kind, SessionError};
use crate::questions::{CountedError, HarnessErrors, Limit, Why};
use crate::queue::{QueueEvent, QueueItem};
use crate::state::{FactoryPaths, SeatState};
use crate::tickets;
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use anyhow::{anyhow, bail, Result};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub item: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// The claimant (canonical seat address).
    pub seat: String,
    /// The harness when the run started: the model family that did the work,
    /// whatever the seat is configured with later. A session the dispatcher
    /// starts is started with exactly this harness, model, and effort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    /// `None`: left to the harness, or not known (work claimed by hand).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Why this run used the seat's fallback instead of its main harness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// The seat had a fallback when the run started, used or not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fallback_set: bool,
    /// The harness this run would have used, had it not been paused at a usage
    /// limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<String>,
    /// The tmux session doing the work: the seat's own session, or a per-run
    /// session the dispatcher started for this run alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default)]
    pub per_run: bool,
    /// The harness's own id of that session, which names its session file
    /// (see `limits`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_session: Option<String>,
    pub started_at: String,
    pub heartbeat_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// For the outcome `session-error`: what ended the session's turn.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "SessionError::or_none"
    )]
    pub error: Option<SessionError>,
    /// Ticket branch head when the run started (`None`: no branch yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_sha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_sha: Option<String>,
    /// The digest of the result a judge had pushed when it finished: an edit
    /// made later is not its judgment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_result: Option<String>,
    /// The base branch head when the run started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_sha: Option<String>,
    /// The answers the run's packet delivered. Attempts count only runs that
    /// saw the latest answer: a new answer resets the count.
    #[serde(default)]
    pub answers_seen: u32,
    /// The answers already acknowledged when the run started: no later
    /// result counts fewer.
    #[serde(default)]
    pub answers_settled: u32,
    /// The dispatcher stopped this run's per-run session after it ended.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub session_closed: bool,
    /// For a per-run session: `ready` once its prompt came up, `unconfirmed`,
    /// or `failed: <why>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startup: Option<String>,
}

impl Run {
    pub fn is_open(&self) -> bool {
        self.ended_at.is_none()
    }

    /// The latest sign of life: start or heartbeat.
    pub fn last_seen(&self) -> Option<DateTime<Utc>> {
        [&self.started_at, &self.heartbeat_at]
            .into_iter()
            .filter_map(|value| DateTime::parse_from_rfc3339(value).ok())
            .map(|time| time.with_timezone(&Utc))
            .max()
    }

    /// The run used no try: no harness ran, a usage limit stopped it, or an
    /// error that the work did not cause.
    pub(crate) fn used_no_try(&self) -> bool {
        match self.outcome.as_deref() {
            Some("launch-failed" | "usage-limit") => true,
            _ => self.error_kind().is_some_and(|kind| kind != Kind::Other),
        }
    }

    /// The kind of the error that ended the run's session, if one did. A record
    /// that does not say which has another error.
    fn error_kind(&self) -> Option<Kind> {
        self.is_error_end()
            .then(|| self.error.as_ref().map_or(Kind::Other, |error| error.kind))
    }

    pub(crate) fn is_error_end(&self) -> bool {
        self.outcome.as_deref() == Some("session-error")
    }

    /// The harness on record, for the rule that a builder is no judge. An
    /// error when the record names none, or none there is.
    pub(crate) fn harness(&self) -> std::result::Result<&str, &'static str> {
        match self.runtime.as_deref() {
            None => Err("names no harness"),
            Some(name) if crate::team::HARNESSES.contains(&name) => Ok(name),
            Some(_) => Err("names an unknown harness"),
        }
    }
}

pub fn runs_dir(paths: &FactoryPaths, instance: &str) -> PathBuf {
    paths.instance_dir(instance).join("runs")
}

fn run_path(paths: &FactoryPaths, instance: &str, id: &str) -> Result<PathBuf> {
    if !is_safe_name(id) {
        bail!("invalid run id '{id}'");
    }
    Ok(runs_dir(paths, instance).join(format!("{id}.json")))
}

/// The id a claim of `item` gets: the item id and the claim count, so every
/// claim (including a resume after a block) is its own run.
pub fn next_run_id(item: &QueueItem) -> String {
    format!("{}-r{}", item.id, claims(&item.history) + 1)
}

/// How often an item was claimed.
pub(crate) fn claims(history: &[QueueEvent]) -> u32 {
    let claimed = history.iter().filter(|event| event.to == "claimed");
    claimed.count() as u32
}

pub fn load(paths: &FactoryPaths, instance: &str, id: &str) -> Result<Run> {
    read_json(&run_path(paths, instance, id)?)
}

pub fn save(paths: &FactoryPaths, instance: &str, run: &Run) -> Result<()> {
    write_json(&run_path(paths, instance, &run.id)?, run)
}

/// Whether `list` leaves out a run it cannot read.
pub fn some_unreadable(paths: &FactoryPaths, instance: &str) -> bool {
    match fs::read_dir(runs_dir(paths, instance)) {
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        Ok(entries) => entries.into_iter().any(|entry| {
            entry.map_or(true, |entry| {
                entry.path().extension().is_some_and(|ext| ext == "json")
                    && read_json::<Run>(&entry.path()).is_err()
            })
        }),
    }
}

/// Which claim of its item a run is (`next_run_id`).
fn claim_number(run: &Run) -> u32 {
    run.id
        .rsplit_once("-r")
        .and_then(|(_, number)| number.parse().ok())
        .unwrap_or(0)
}

/// The runs on record, oldest first. A record that cannot be read is left out;
/// `builder` does not overlook one.
pub fn list(paths: &FactoryPaths, instance: &str) -> Vec<Run> {
    records(paths, instance).unwrap_or_default().0
}

/// The runs on record, oldest first, and the ids of the records that cannot be
/// read. An error when the folder itself cannot be.
fn records(paths: &FactoryPaths, instance: &str) -> std::io::Result<(Vec<Run>, Vec<String>)> {
    let entries = match fs::read_dir(runs_dir(paths, instance)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        entries => entries?,
    };
    let (mut runs, mut unreadable) = (Vec::new(), Vec::new());
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            match read_json::<Run>(&path) {
                Ok(run) => runs.push(run),
                Err(_) => unreadable.extend(
                    path.file_stem()
                        .map(|name| name.to_string_lossy().into_owned()),
                ),
            }
        }
    }
    unreadable.sort();
    runs.sort_by(|left, right| {
        (&left.started_at, &left.item, claim_number(left)).cmp(&(
            &right.started_at,
            &right.item,
            claim_number(right),
        ))
    });
    Ok((runs, unreadable))
}

/// Whether the run of `item` is a retry: a takeover, or a phase that already
/// ran since the latest answer. It may use a stronger model.
pub(crate) fn is_retry(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> bool {
    if item.retries > 0 {
        return true;
    }
    let Some((ticket, phase)) = phase_of(paths, instance, item) else {
        return false;
    };
    let answers =
        tickets::load_ticket(paths, instance, ticket).map_or(0, |ticket| ticket.answers_recorded);
    let earlier = list(paths, instance)
        .iter()
        .filter(|run| item.run.as_ref() != Some(&run.id))
        .filter(|run| is_attempt(run, ticket, phase, answers))
        .count();
    let own = usize::from(item.answers_delivered.unwrap_or(0) >= answers);
    earlier + own > 1
}

/// The ticket's phase whose runs and answers count for `item`. `None`: the runs
/// of the item itself count. That is so for work that is no ticket's phase, and
/// for the phase of an external reference once an error ended one of its runs:
/// no answer can be recorded there, so a person hands the item itself back.
fn phase_of<'a>(
    paths: &FactoryPaths,
    instance: &str,
    item: &'a QueueItem,
) -> Option<(&'a str, &'a str)> {
    let (ticket, phase) = item.ticket.as_deref().zip(item.phase.as_deref())?;
    let by_item = tickets::is_external(paths, instance, ticket)
        && list(paths, instance)
            .iter()
            .any(|run| is_of(run, ticket, phase, 0) && run.is_error_end());
    (!by_item).then_some((ticket, phase))
}

/// The earlier runs of the work that `item` continues, newest first: those of
/// the ticket's phase, or of the item itself when it is no ticket's phase. The
/// work goes on only after a start that failed, a run that was taken back, a
/// usage limit, or an error that ended the session; another phase, an answer,
/// or any other end begins new work.
fn same_work(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> Vec<Run> {
    row_of(paths, instance, item, None)
}

fn goes_on(run: &Run) -> bool {
    matches!(
        run.outcome.as_deref(),
        Some("launch-failed" | "stalled" | "usage-limit" | "session-error")
    )
}

/// `same_work`, with the run `ending` as the one that is just being taken back.
fn row_of(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    ending: Option<&str>,
) -> Vec<Run> {
    let earlier = list(paths, instance)
        .into_iter()
        .rev()
        .filter(|run| item.run.as_ref() != Some(&run.id))
        .map(|mut run| {
            if Some(run.id.as_str()) == ending {
                run.outcome = Some("stalled".to_string());
            }
            run
        });
    if let Some(work) = phase_of(paths, instance, item) {
        let answers = item.answers_delivered.unwrap_or(0);
        return phase_row(paths, instance, earlier, work, answers);
    }
    // No answer is recorded for such work: a person who hands it back after
    // errors has dealt with them (`queue::handoff_item`).
    earlier
        .filter(|run| run.item == item.id)
        .take_while(|run| claim_number(run) > item.settled_claims && goes_on(run))
        .collect()
}

/// Whether an error ended a run of `item`, whose own runs count (`phase_of`).
/// Its tries start anew when a person hands it back to a seat.
pub(crate) fn erred_without_a_ticket(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
) -> bool {
    phase_of(paths, instance, item).is_none()
        && list(paths, instance)
            .iter()
            .any(|run| run.item == item.id && run.is_error_end())
}

/// The unbroken row of runs of a ticket's phase that saw so many answers, from
/// the newest of `earlier` on.
fn phase_row(
    paths: &FactoryPaths,
    instance: &str,
    earlier: impl Iterator<Item = Run>,
    (ticket, phase): (&str, &str),
    answers: u32,
) -> Vec<Run> {
    // Cancelling a ticket takes its run back too: its harness did not fail.
    let cancelled = tickets::load_ticket(paths, instance, ticket)
        .ok()
        .and_then(|ticket| {
            ticket
                .history
                .into_iter()
                .rfind(|event| event.state == "wontfix")
        })
        .map(|event| event.at);
    earlier
        .filter(|run| run.ticket.as_deref() == Some(ticket) && run.phase.is_some())
        .take_while(|run| {
            run.phase.as_deref() == Some(phase)
                && run.answers_seen == answers
                && cancelled.as_ref().is_none_or(|at| run.started_at > *at)
                && goes_on(run)
        })
        .collect()
}

/// Why the next run uses `fallback` rather than `main`. `None`: it uses the
/// main. `earlier` are the runs of the same work, newest first. A harness that
/// cannot run the work hands it to the other one, and back: a take-back, or an
/// error that the work may have caused, shows that at once, a failed start only
/// the second time in a row.
fn fallback_reason(main: &str, fallback: &str, earlier: &[Run]) -> Option<String> {
    let last = earlier.first()?;
    let used = last
        .runtime
        .as_deref()
        .filter(|used| [main, fallback].contains(used))?;
    let cannot = if last.outcome.as_deref() == Some("stalled") {
        Some(format!("run {} on {used} was taken back", last.id))
    } else if last.error_kind() == Some(Kind::Other) {
        Some(ended_with_an_error(last, used))
    } else {
        earlier
            .get(1)
            .is_some_and(|before| {
                [last, before]
                    .iter()
                    .all(|run| run.outcome.as_deref() == Some("launch-failed"))
                    && before.runtime.as_deref() == Some(used)
            })
            .then(|| format!("{used} failed to start twice in a row"))
    };
    match cannot {
        Some(why) => (used == main).then_some(why),
        None => (used == fallback).then(|| {
            last.fallback
                .clone()
                .unwrap_or_else(|| format!("run {} used {used} already", last.id))
        }),
    }
}

/// Shown, and in an event. It names no kind: an agent may read it.
fn ended_with_an_error(run: &Run, used: &str) -> String {
    format!("run {} on {used} ended with an error", run.id)
}

/// How many error ends, and how many refusals, the same work may have before a
/// person is asked.
const MAX_ERRORS: usize = 12;
const MAX_REFUSALS: usize = 2;
/// The longest wait after an error. The first is a minute, and each further
/// error doubles it.
const LONGEST_WAIT_MINUTES: i64 = 30;

fn wait_after(errors: usize) -> Duration {
    let doubled = 1 << errors.saturating_sub(1).min(5);
    Duration::minutes(LONGEST_WAIT_MINUTES.min(doubled))
}

/// The harnesses of a per-run seat, and what keeps one from an item.
struct Harnesses<'a> {
    main: &'a str,
    fallback: Option<&'a str>,
    /// Harness and run that built the code this seat is to judge.
    author: Option<(&'a str, &'a str)>,
    /// At a usage limit.
    paused: &'a [String],
}

impl Harnesses<'_> {
    fn other(&self, than: &str) -> Option<&str> {
        [Some(self.main), self.fallback]
            .into_iter()
            .flatten()
            .find(|name| *name != than)
    }
}

/// What comes next for the work of a per-run seat.
#[derive(Debug, PartialEq)]
enum Choice {
    Start {
        harness: String,
        /// Why it is not the main one.
        fallback: Option<String>,
        /// The one it avoids because of a pause.
        avoids: Option<String>,
    },
    /// Every harness it may run on is paused: these.
    Paused(Vec<String>),
    /// The harness had the error of this run (its place in the row).
    After(DateTime<Utc>, usize),
    Ask(Limit),
}

/// Choose from the earlier runs of the same work, newest first. `judged` says
/// whether somebody could judge the work of a harness, `used_up` whether the
/// tries are. Nothing is kept beside the records, so a restart changes nothing.
fn choose(
    row: &[Run],
    seat: &Harnesses,
    judged: impl Fn(&str) -> bool,
    used_up: impl FnOnce() -> bool,
    now: DateTime<Utc>,
) -> Choice {
    let errors = row.iter().filter(|run| run.is_error_end()).count();
    let refusals = row
        .iter()
        .filter(|run| run.error_kind() == Some(Kind::Refused))
        .count();
    if refusals >= MAX_REFUSALS {
        return Choice::Ask(Limit::Refused);
    }
    if errors >= MAX_ERRORS {
        return Choice::Ask(Limit::Errors);
    }
    let newest = row.first();
    if newest.and_then(Run::error_kind) == Some(Kind::Other) && used_up() {
        return Choice::Ask(Limit::Tries);
    }

    let on = |run: &Run, harness: &str| run.runtime.as_deref() == Some(harness);
    let puts_out = |run: &Run| {
        let kind = run.error_kind();
        matches!(kind, Some(Kind::SignedOut | Kind::Model | Kind::Access))
    };
    let out = |harness: &str| row.iter().any(|run| on(run, harness) && puts_out(run));
    let barred = |harness: &str| seat.author.is_some_and(|(built, _)| built == harness);
    let paused = |harness: &str| seat.paused.iter().any(|name| name == harness);
    // The harness beside this one, when it may do the work, now or after a pause.
    let other = |than: &str| {
        seat.other(than)
            .filter(|name| !barred(name) && !out(name) && judged(name))
    };

    // A harness that reached a usage limit can still run the work, and a run
    // that only avoided one says nothing about either harness.
    let limited = |run: &&Run| run.outcome.as_deref() == Some("usage-limit");
    let by_rules = || {
        let earlier: Vec<Run> = row
            .iter()
            .filter(|run| !limited(run) && run.paused.is_none())
            .cloned()
            .collect();
        match (seat.fallback, seat.author) {
            (None, _) => None,
            (Some(_), Some((built, run))) if built == seat.main => {
                Some(format!("{built} built the code (run {run})"))
            }
            (Some(fallback), Some((built, _))) if built == fallback => None,
            (Some(fallback), _) => fallback_reason(seat.main, fallback, &earlier),
        }
    };
    let last = row.iter().find(|run| !limited(run));
    // With the harness it used, while that is still one of the seat's.
    let erred = last.and_then(|run| {
        let used = run.runtime.as_deref()?;
        let known = [Some(seat.main), seat.fallback].contains(&Some(used)) && !barred(used);
        Some((run.error_kind().filter(|_| known)?, used))
    });
    let mut why = None;
    let mut chosen = match erred {
        Some((Kind::Overloaded, used)) => used,
        Some((Kind::SignedOut | Kind::Model | Kind::Access, used)) => {
            // Signing in may be quicker than a pause that began before it.
            let at_once = newest.is_some_and(puts_out);
            match other(used).filter(|name| !(at_once && paused(name))) {
                Some(other) => other,
                None => return Choice::Ask(Limit::Out),
            }
        }
        Some((Kind::Refused, used)) => other(used).filter(|name| !paused(name)).unwrap_or(used),
        Some((Kind::Other, _)) | None => {
            why = by_rules();
            match seat.fallback.filter(|_| why.is_some()) {
                Some(fallback) => fallback,
                None => seat.main,
            }
        }
    };
    if out(chosen) {
        let Some(other) = other(chosen) else {
            return Choice::Ask(Limit::Out);
        };
        (chosen, why) = (other, None);
    }
    let mut avoids = None;
    if paused(chosen) {
        match other(chosen) {
            Some(other) if !paused(other) => {
                why = Some(format!("{chosen} is paused at a usage limit"));
                avoids = Some(chosen.to_string());
                chosen = other;
            }
            other => {
                let waits = std::iter::once(chosen).chain(other);
                return Choice::Paused(waits.map(str::to_string).collect());
            }
        }
    }
    let latest = row.iter().position(|run| on(run, chosen));
    if let Some(at) = latest.filter(|at| row[*at].is_error_end()) {
        let ended = newest.and_then(|run| run.ended_at.as_deref());
        let ended = ended.and_then(|at| DateTime::parse_from_rfc3339(at).ok());
        let until = ended.map(|ended| ended.with_timezone(&Utc) + wait_after(errors));
        if let Some(until) = until.filter(|until| *until > now) {
            return Choice::After(until, at);
        }
    }
    // The errors chose: say why it is, or stays, on the fallback.
    let by_errors = || {
        let last = last?;
        let built = seat
            .author
            .filter(|(built, _)| *built == seat.main)
            .map(|(built, run)| format!("{built} built the code (run {run})"));
        let stays = last
            .fallback
            .clone()
            .filter(|_| on(last, chosen) && last.paused.is_none());
        let erred = row
            .iter()
            .find(|run| on(run, seat.main) && run.is_error_end());
        built
            .or(stays)
            .or_else(|| erred.map(|run| ended_with_an_error(run, seat.main)))
            .or_else(|| Some(format!("run {} used {chosen} already", last.id)))
    };
    Choice::Start {
        harness: chosen.to_string(),
        fallback: why
            .or_else(by_errors)
            .filter(|_| seat.fallback == Some(chosen)),
        avoids,
    }
}

/// What the session of a run is started with.
#[derive(Debug, Default)]
pub(crate) struct Setup {
    runtime: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    fallback: Option<String>,
    fallback_set: bool,
    paused: Option<String>,
}

/// Work that waits after an error, as the page shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Wait {
    pub harness: String,
    #[serde(flatten)]
    pub error: SessionError,
    /// When the next run starts.
    pub until: String,
}

/// What becomes of an item that is about to start.
#[derive(Debug)]
pub(crate) enum Next {
    Start(Setup),
    /// Every harness it may run on is paused at a usage limit: these.
    Paused(Vec<String>),
    After(Wait),
    /// Nothing starts before a person looked at the errors.
    Ask(Why),
}

/// What comes next for the queued `item` of a per-run `seat`: the one place
/// that decides, for the dispatcher, the reservation, and the page.
pub(crate) fn next_step(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    seat: &SeatState,
) -> Result<Next> {
    setup(paths, instance, item, seat, true)
}

/// The tries the work of `item` has used: the runs of a ticket's phase since the
/// latest answer, or how often other work was given back with a try used.
pub(crate) fn tries_used(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> u32 {
    let Some((ticket, phase)) = phase_of(paths, instance, item) else {
        return item.retries;
    };
    let answers =
        tickets::load_ticket(paths, instance, ticket).map_or(0, |ticket| ticket.answers_released());
    attempts(paths, instance, ticket, phase, answers)
}

fn tries_used_up(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> bool {
    let limits = crate::watchdog::limits_for(paths, instance, item);
    tries_used(paths, instance, item) >= limits.max_attempts.max(1)
}

/// The facts for the person who is asked because of the errors in `row`.
/// `None`: it has none.
fn errors_in(
    row: &[Run],
    step: &str,
    author: Option<&str>,
    paused: Option<&str>,
    limit: Limit,
) -> Option<Why> {
    let mut harnesses: Vec<HarnessErrors> = Vec::new();
    for run in row.iter().rev() {
        let Some(kind) = run.error_kind() else {
            continue;
        };
        let code = run.error.as_ref().and_then(|error| error.code.clone());
        let harness = run.runtime.clone().unwrap_or_default();
        let at = harnesses
            .iter()
            .position(|known| known.harness == harness)
            .unwrap_or_else(|| {
                harnesses.push(HarnessErrors {
                    harness,
                    errors: Vec::new(),
                });
                harnesses.len() - 1
            });
        let errors = &mut harnesses[at].errors;
        match errors
            .iter_mut()
            .find(|known| known.kind == kind && known.code == code)
        {
            Some(known) => known.times += 1,
            None => errors.push(CountedError {
                kind,
                code,
                times: 1,
            }),
        }
    }
    let stalled = |run: &&Run| run.outcome.as_deref() == Some("stalled");
    (!harnesses.is_empty()).then(|| Why::SessionErrors {
        step: crate::questions::step(step),
        harnesses,
        taken_back: row.iter().filter(stalled).count() as u32,
        builder: author.map(str::to_string),
        paused: paused.map(str::to_string),
        limit,
    })
}

/// The harness that may not judge the ticket's code, for a judging phase.
fn author_for(paths: &FactoryPaths, instance: &str, ticket: &str, phase: &str) -> Option<String> {
    let judges = matches!(phase, "verify" | "review");
    judges
        .then(|| builder(paths, instance, ticket).ok().flatten())?
        .map(|(harness, _)| harness)
}

/// Why a person is asked when the tries of `item` are used up by the run
/// `ending`, which is just being taken back. `None`: no error had a part in it.
pub(crate) fn errors_before(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    ending: &str,
) -> Option<Why> {
    let row = row_of(paths, instance, item, Some(ending));
    let phase = item.phase.as_deref().unwrap_or_default();
    let author = item
        .ticket
        .as_deref()
        .and_then(|ticket| author_for(paths, instance, ticket, phase));
    errors_in(&row, phase, author.as_deref(), None, Limit::Tries)
}

/// The same for a ticket's phase that used up its tries.
pub(crate) fn errors_of_phase(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    phase: &str,
) -> Option<Why> {
    let answers = latest(paths, instance, ticket, phase)?.answers_seen;
    let runs = list(paths, instance).into_iter().rev();
    let row = phase_row(paths, instance, runs, (ticket, phase), answers);
    let author = author_for(paths, instance, ticket, phase);
    errors_in(&row, phase, author.as_deref(), None, Limit::Tries)
}

/// The setup of the run that `item` starts on `seat`. A claim by hand on a
/// per-run seat started no session of the factory's, so only the harness is
/// known, and no pause holds it. An error when the run could not judge what it
/// is to judge.
fn setup(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    seat: &SeatState,
    per_run: bool,
) -> Result<Next> {
    let work = item.ticket.as_deref().zip(item.phase.as_deref());
    let author = match work {
        Some((ticket, phase)) => {
            barred(paths, instance, seat, ticket, phase).map_err(|why| anyhow!(why))?
        }
        None => None,
    };
    let on = |runtime: &String, model, effort| Setup {
        runtime: Some(runtime.clone()),
        model,
        effort,
        fallback: None,
        fallback_set: seat
            .run_template
            .as_ref()
            .is_some_and(|template| template.fallback.is_some()),
        paused: None,
    };
    let chosen = match (&seat.run_template, per_run) {
        (Some(template), true) => {
            let on_main = || {
                let retry = is_retry(paths, instance, item);
                let or_main = |retried: &Option<String>, main: &Option<String>| {
                    retried.clone().filter(|_| retry).or_else(|| main.clone())
                };
                on(
                    &template.runtime,
                    or_main(&template.retry_model, &template.model),
                    or_main(&template.retry_effort, &template.effort),
                )
            };
            let on_fallback = |fallback: &crate::specs::Fallback, why| Setup {
                fallback: Some(why),
                ..on(
                    &fallback.runtime,
                    fallback.model.clone(),
                    fallback.effort.clone(),
                )
            };
            let row = same_work(paths, instance, item);
            let paused: Vec<String> = crate::limits::held(paths)
                .into_iter()
                .map(|held| held.harness)
                .collect();
            let harnesses = Harnesses {
                main: &template.runtime,
                fallback: template
                    .fallback
                    .as_ref()
                    .map(|other| other.runtime.as_str()),
                author: author
                    .as_ref()
                    .map(|(built, run)| (built.as_str(), run.as_str())),
                paused: &paused,
            };
            // Somebody must be able to judge what a harness builds.
            let judged = |harness: &str| {
                item.phase.as_deref() != Some("build") || leaves_judges(paths, instance, harness)
            };
            let used_up = || tries_used_up(paths, instance, item);
            match choose(&row, &harnesses, judged, used_up, Utc::now()) {
                Choice::Start {
                    harness,
                    fallback: why,
                    avoids,
                } => {
                    let other = template.fallback.as_ref();
                    let other = other.filter(|other| other.runtime == harness);
                    let chosen = match other.zip(why) {
                        Some((fallback, why)) => on_fallback(fallback, why),
                        None => on_main(),
                    };
                    Setup {
                        paused: avoids,
                        ..chosen
                    }
                }
                Choice::Paused(names) => return Ok(Next::Paused(names)),
                Choice::After(until, at) => {
                    let run = &row[at];
                    return Ok(Next::After(Wait {
                        harness: run.runtime.clone().unwrap_or_default(),
                        error: run.error.clone().unwrap_or(SessionError {
                            kind: Kind::Other,
                            code: None,
                            status: None,
                        }),
                        until: until.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                    }));
                }
                Choice::Ask(limit) => {
                    let used = row.first().and_then(|run| run.runtime.as_deref());
                    let waits = used.and_then(|used| harnesses.other(used)).filter(|other| {
                        matches!(limit, Limit::Out) && paused.iter().any(|name| name == other)
                    });
                    let phase = item.phase.as_deref().unwrap_or_default();
                    let built = harnesses.author.map(|(built, _)| built);
                    return Ok(match errors_in(&row, phase, built, waits, limit) {
                        Some(why) => Next::Ask(why),
                        None => Next::Ask(Why::Other),
                    });
                }
            }
        }
        (Some(_), false) => {
            if let Some((built, run)) = author.filter(|(built, _)| *built == seat.runtime) {
                bail!(
                    "{built} built the code (run {run}), so {} may not judge it on {built}; the dispatcher starts this item on the fallback",
                    seat.address
                );
            }
            on(&seat.runtime, None, None)
        }
        (None, _) => {
            // A session of the dispatcher's on a seat that has no template.
            let paused = crate::limits::held(paths);
            if per_run && paused.iter().any(|held| held.harness == seat.runtime) {
                return Ok(Next::Paused(vec![seat.runtime.clone()]));
            }
            on(&seat.runtime, seat.model.clone(), seat.effort.clone())
        }
    };
    // As `agent::harness` reads them: blank is left to the harness.
    let given = |value: Option<String>| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    Ok(Next::Start(Setup {
        model: given(chosen.model),
        effort: given(chosen.effort),
        ..chosen
    }))
}

/// The pauses that keep `item` from starting on its per-run or on-demand
/// `seat`. None: it may start, or something else decides.
pub(crate) fn waits_for(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    seat: &SeatState,
) -> Vec<crate::limits::Held> {
    let mut paused = crate::limits::held(paths);
    if seat.launch.is_some() {
        paused.retain(|held| held.harness == seat.runtime);
        return paused;
    }
    if paused.is_empty() || seat.run_template.is_none() {
        return Vec::new();
    }
    match setup(paths, instance, item, seat, true) {
        Ok(Next::Paused(names)) => {
            paused.retain(|held| names.contains(&held.harness));
            paused
        }
        _ => Vec::new(),
    }
}

/// The error after which the queued `item` of a per-run `seat` still waits.
pub(crate) fn waits_after(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    seat: &SeatState,
) -> Option<Wait> {
    seat.run_template.as_ref()?;
    match next_step(paths, instance, item, seat) {
        Ok(Next::After(wait)) => Some(wait),
        _ => None,
    }
}

/// A claim of a ticket's build item, as the queue tells it.
struct BuildClaim {
    run: String,
    at: String,
    /// The factory gave the item back because the session never started.
    released: bool,
}

/// Every claim of the ticket's build items. The queue keeps them apart from
/// the run records, so each can show that the other is wrong.
fn build_claims(paths: &FactoryPaths, instance: &str, ticket: &str) -> Result<Vec<BuildClaim>> {
    // The queue before its archive: an item on its way is in one of them.
    let mut items = crate::queue::load_all_items(paths, instance)?;
    items.extend(crate::queue::archived_items(paths, instance));
    let mut claims: Vec<BuildClaim> = Vec::new();
    for item in items.iter().filter(|item| {
        item.ticket.as_deref() == Some(ticket) && item.phase.as_deref() == Some("build")
    }) {
        let mut number = 0;
        for event in &item.history {
            if event.to == "claimed" {
                number += 1;
                claims.push(BuildClaim {
                    run: format!("{}-r{number}", item.id),
                    at: event.at.clone(),
                    released: false,
                });
            } else if let Some(claim) = claims.last_mut() {
                claim.released |= crate::queue::is_release(event, &claim.run);
            }
        }
    }
    Ok(claims)
}

/// Whether nothing on record shows that a lost or handed-off per-run session
/// ever started: its prompt did not come up, and its agent renewed nothing.
fn may_not_have_started(run: &Run) -> bool {
    run.per_run
        && matches!(run.outcome.as_deref(), Some("stalled" | "handoff"))
        && !matches!(run.startup.as_deref(), Some("ready" | "unconfirmed"))
        && run.heartbeat_at <= run.started_at
}

/// Harness and id of the ticket's latest build run: that harness may not judge
/// the code. `None`: nothing was built. An error, for a person, when the
/// records do not show it: one that cannot be read, that is missing for a
/// claim in the queue, or that contradicts the queue may be the latest build,
/// and one that shows no sign of a session may not be.
pub(crate) fn builder(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
) -> std::result::Result<Option<(String, String)>, String> {
    let unknown = |why: String| {
        Err(format!(
            "it is not known which harness built the code: {why}"
        ))
    };
    // Read before the records: a claim is saved after its record.
    let Ok(claims) = build_claims(paths, instance, ticket) else {
        return unknown("the queue cannot be read".to_string());
    };
    let Ok((mut runs, unreadable)) = records(paths, instance) else {
        return unknown("the run records cannot be read".to_string());
    };
    runs.retain(|run| {
        run.ticket.as_deref() == Some(ticket) && run.phase.as_deref() == Some("build")
    });
    let did_not_start = |run: &Run| run.outcome.as_deref() == Some("launch-failed");
    // Given back, it built nothing, also when its record does not say so.
    let released = |run: &Run| {
        claims
            .iter()
            .any(|claim| claim.released && claim.run == run.id)
    };
    let ran: Vec<&Run> = runs
        .iter()
        .filter(|run| !did_not_start(run) && !released(run))
        .collect();
    // The latest build that certainly ran; one after it may have built too.
    let certain = ran.iter().rposition(|run| !may_not_have_started(run));
    let built = certain.map(|at| ran[at]);
    // The queue rules a claim out as the latest build when its session never
    // started, or when the build on record came after it.
    let ruled_out = |claim: &BuildClaim| {
        claim.released
            || built.is_some_and(|built| match claim.run.rsplit_once("-r") {
                Some((item, number)) if item == built.item => {
                    number.parse().unwrap_or(0) < claim_number(built)
                }
                _ => claim.at < built.started_at,
            })
    };
    // Without a claim, the item of a run still says what the run was for.
    let may_be_latest = |run: &&String| match claims.iter().find(|claim| claim.run == **run) {
        Some(claim) => !ruled_out(claim),
        None => run
            .rsplit_once("-r")
            .and_then(|(item, _)| crate::queue::get_item(paths, instance, item).ok())
            .is_none_or(|item| {
                item.ticket.as_deref() == Some(ticket) && item.phase.as_deref() == Some("build")
            }),
    };
    if let Some(run) = unreadable.iter().find(may_be_latest) {
        return unknown(format!("the record of run {run} cannot be read"));
    }
    for claim in claims.iter().filter(|claim| !ruled_out(claim)) {
        let run = &claim.run;
        match runs.iter().find(|record| record.id == *run) {
            None => return unknown(format!("the record of run {run} is missing")),
            // A release is saved before its record: it may have come since.
            Some(record) if did_not_start(record) && !released_since(paths, instance, run) => {
                return unknown(format!(
                    "the record of run {run} says it did not start, but the queue does not"
                ));
            }
            Some(_) => {}
        }
    }
    let authors = &ran[certain.unwrap_or(0)..];
    let Some(latest) = authors.last() else {
        return Ok(None);
    };
    match latest.harness() {
        // Whichever of them built it, the harness must be the same.
        Ok(_) if authors.iter().any(|run| run.runtime != latest.runtime) => unknown(format!(
            "the record of run {} does not show that its session started",
            latest.id
        )),
        Ok(harness) => Ok(Some((harness.to_string(), latest.id.clone()))),
        Err(why) => unknown(format!("the record of run {} {why}", latest.id)),
    }
}

/// Whether the queue shows by now that the session of `run` never started.
fn released_since(paths: &FactoryPaths, instance: &str, run: &str) -> bool {
    run.rsplit_once("-r")
        .and_then(|(item, _)| crate::queue::get_item(paths, instance, item).ok())
        .is_some_and(|item| {
            item.history
                .iter()
                .any(|event| crate::queue::is_release(event, run))
        })
}

fn judges(seat: &SeatState, phase: &str) -> bool {
    matches!(phase, "verify" | "review") && (seat.role == phase || seat.member == phase)
}

/// Whether the seat's runs have a harness other than `harness`.
fn has_other(seat: &SeatState, harness: &str) -> bool {
    match &seat.run_template {
        Some(template) => {
            let fallback = template.fallback.as_ref();
            template.runtime != harness
                || fallback.is_some_and(|fallback| fallback.runtime != harness)
        }
        None => seat.runtime != harness,
    }
}

/// Whether each judge of the project could judge code that `harness` built,
/// now or once a pause is over.
fn leaves_judges(paths: &FactoryPaths, instance: &str, harness: &str) -> bool {
    crate::state::load_instance(paths, instance).is_ok_and(|state| {
        let judge = |seat: &&SeatState| judges(seat, "verify") || judges(seat, "review");
        let mut seats = state.seats.iter().filter(judge);
        seats.all(|seat| has_other(seat, harness))
    })
}

/// Harness and id of the build run that `phase` judges, when `seat` is a judge.
/// An error, for a person, when `seat` cannot judge it: every harness it has is
/// the one that built the code, or it is not known which one did.
fn barred(
    paths: &FactoryPaths,
    instance: &str,
    seat: &SeatState,
    ticket: &str,
    phase: &str,
) -> std::result::Result<Option<(String, String)>, String> {
    if !judges(seat, phase) {
        return Ok(None);
    }
    let built = builder(paths, instance, ticket).map_err(|why| {
        format!("{phase} may not judge the code: {why}. Repair or restore that record in the factory's `runs` folder, then answer")
    })?;
    let Some((harness, run)) = built else {
        return Ok(None);
    };
    if !has_other(seat, &harness) {
        let way_out = match &seat.run_template {
            Some(_) => "another harness, or a fallback on another one,",
            None => "another harness",
        };
        return Err(format!(
            "{phase} has no harness that may judge the code: {harness} built it (run {run}), and {phase} runs on {harness} only. Give {phase} {way_out} in the agent settings, then answer"
        ));
    }
    Ok(Some((harness, run)))
}

/// Why `seat` cannot judge the ticket's latest build. `None`: it can, or it is
/// no judge.
pub(crate) fn no_judge(
    paths: &FactoryPaths,
    instance: &str,
    seat: &SeatState,
    ticket: &str,
    phase: &str,
) -> Option<String> {
    barred(paths, instance, seat, ticket, phase).err()
}

/// Record the start of the run a claim just created (`item.run`). Called under
/// the queue lock, as is every change of the seat's settings: what is recorded
/// here is what the session is started with. `None`, with nothing written: a
/// session of the dispatcher's would have to wait, or a person comes first. An
/// error, with nothing written, when the seat may not judge this code.
pub fn begin(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    session: Option<String>,
) -> Result<Option<Run>> {
    let Some(id) = item.run.clone() else {
        bail!("queue item '{}' has no run", item.id);
    };
    let ticket = item
        .ticket
        .as_deref()
        .and_then(|ticket| tickets::load_ticket(paths, instance, ticket).ok());
    // The commit the packet was written for; admission found it current.
    let start_sha = match &item.basis {
        Some(_) => item.head.clone(),
        None => ticket
            .as_ref()
            .and_then(|ticket| crate::sdlc::ticket_head(paths, instance, ticket)),
    };
    let base_sha = ticket.as_ref().and_then(crate::sdlc::ticket_base_head);
    let answers_settled = ticket.as_ref().map_or(0, |ticket| {
        crate::sdlc::settled_at(paths, instance, ticket, start_sha.as_deref())
    });
    // What the packet delivered, not what has been recorded since; an item
    // filed by hand delivered nothing.
    let answers_seen = item.answers_delivered.unwrap_or(0);
    // A dispatcher launch passes the session it is about to start.
    let per_run = session.is_some();
    let now = now_iso();
    let seat = item.claimed_by.clone().unwrap_or_default();
    let known = crate::state::load_instance(paths, instance)
        .ok()
        .and_then(|state| state.seats.into_iter().find(|known| known.address == seat));
    let setup = match known {
        None => Setup::default(),
        Some(known) => match setup(paths, instance, item, &known, per_run)? {
            Next::Start(setup) => setup,
            Next::Paused(_) | Next::After(_) | Next::Ask(_) => return Ok(None),
        },
    };
    // Codex cannot be given one: `limits` finds its file.
    let agent_session = (per_run && setup.runtime.as_deref() == Some("claude-code"))
        .then(|| crate::util::new_uuid().ok())
        .flatten();
    let run = Run {
        id,
        item: item.id.clone(),
        ticket: item.ticket.clone(),
        phase: item.phase.clone(),
        seat,
        runtime: setup.runtime,
        model: setup.model,
        effort: setup.effort,
        fallback: setup.fallback,
        fallback_set: setup.fallback_set,
        paused: setup.paused,
        session,
        per_run,
        agent_session,
        started_at: now.clone(),
        heartbeat_at: now,
        ended_at: None,
        outcome: None,
        error: None,
        start_sha,
        end_sha: None,
        end_result: None,
        base_sha,
        answers_seen,
        answers_settled,
        session_closed: false,
        startup: None,
    };
    save(paths, instance, &run)?;
    Ok(Some(run))
}

/// Change one run record under the queue lock, which every run end and
/// renewal also holds, so a late writer (the startup watcher, session
/// cleanup) never saves an old snapshot over an end or a heartbeat.
pub fn update(
    paths: &FactoryPaths,
    instance: &str,
    id: &str,
    change: impl FnOnce(&mut Run),
) -> Result<Run> {
    let _lock = crate::queue::lock_queue(paths, instance)?;
    let mut run = load(paths, instance, id)?;
    change(&mut run);
    save(paths, instance, &run)?;
    Ok(run)
}

/// Mark a run alive now.
pub fn heartbeat(paths: &FactoryPaths, instance: &str, id: &str) -> Result<Run> {
    let mut run = load(paths, instance, id)?;
    if !run.is_open() {
        bail!(
            "run '{id}' already ended ({})",
            run.outcome.as_deref().unwrap_or("closed")
        );
    }
    run.heartbeat_at = now_iso();
    save(paths, instance, &run)?;
    Ok(run)
}

/// Close a run with an outcome word (`done`, `failed`, `blocked`, `handoff`,
/// `stalled`, `launch-failed`, `usage-limit`, `session-error`). The branch head at the end is recorded for scope checks.
pub fn end(paths: &FactoryPaths, instance: &str, id: &str, outcome: &str) -> Result<()> {
    end_with(paths, instance, id, outcome, None)
}

/// `end`, with the result a judge reported.
pub fn end_with(
    paths: &FactoryPaths,
    instance: &str,
    id: &str,
    outcome: &str,
    result: Option<String>,
) -> Result<()> {
    let Ok(mut run) = load(paths, instance, id) else {
        return Ok(());
    };
    if !run.is_open() {
        return Ok(());
    }
    run.ended_at = Some(now_iso());
    run.outcome = Some(outcome.to_string());
    // One it went on after is none.
    run.error = run.error.filter(|_| outcome == "session-error");
    run.end_result = result;
    if let Some(ticket) = run.ticket.as_deref() {
        if let Ok(ticket) = tickets::load_ticket(paths, instance, ticket) {
            run.end_sha = crate::sdlc::ticket_head(paths, instance, &ticket);
        }
    }
    save(paths, instance, &run)
}

/// Supervised starts of `phase` for `ticket` since the latest answer that used
/// a try.
pub fn attempts(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    phase: &str,
    answers_recorded: u32,
) -> u32 {
    list(paths, instance)
        .iter()
        .filter(|run| is_attempt(run, ticket, phase, answers_recorded))
        .count() as u32
}

fn is_attempt(run: &Run, ticket: &str, phase: &str, answers_recorded: u32) -> bool {
    is_of(run, ticket, phase, answers_recorded) && !run.used_no_try()
}

/// How many runs of the ticket's phase a usage limit stopped since the latest
/// answer. They are no attempts.
pub(crate) fn limit_stops(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    phase: &str,
    answers: u32,
) -> u32 {
    list(paths, instance)
        .iter()
        .filter(|run| is_of(run, ticket, phase, answers))
        .filter(|run| run.outcome.as_deref() == Some("usage-limit"))
        .count() as u32
}

/// The same for the runs that ended with an error the work did not cause.
pub(crate) fn error_stops(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    phase: &str,
    answers: u32,
) -> u32 {
    list(paths, instance)
        .iter()
        .filter(|run| is_of(run, ticket, phase, answers))
        .filter(|run| run.is_error_end() && run.used_no_try())
        .count() as u32
}

/// A run of the ticket's phase that saw so many answers.
fn is_of(run: &Run, ticket: &str, phase: &str, answers: u32) -> bool {
    run.ticket.as_deref() == Some(ticket)
        && run.phase.as_deref() == Some(phase)
        && run.answers_seen >= answers
}

/// What came of the runs of a ticket's phase since the latest answer, per
/// harness, for the person who is asked: `Tried: claude-code: 2 taken back;
/// codex: 1 failed start`. `None` when the role had no fallback. It is worded
/// from the run records alone, so it stays the same while nothing runs.
pub(crate) fn tried(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    phase: &str,
    answers: u32,
) -> Option<String> {
    let mut runs = list(paths, instance);
    runs.retain(|run| is_of(run, ticket, phase, answers));
    in_words(&runs, builder(paths, instance, ticket).ok().flatten())
}

/// `tried` for the work of `item`: the ticket's phase or, when it is none, the
/// item itself. `ending` is a run that is just being taken back.
pub(crate) fn tried_for(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    ending: Option<&str>,
) -> Option<String> {
    let mut runs = list(paths, instance);
    let mut built = None;
    match (item.ticket.as_deref(), item.phase.as_deref()) {
        (Some(ticket), Some(phase)) => {
            let answers = tickets::load_ticket(paths, instance, ticket)
                .map_or(0, |ticket| ticket.answers_released());
            runs.retain(|run| is_of(run, ticket, phase, answers));
            built = builder(paths, instance, ticket).ok().flatten();
        }
        _ => runs.retain(|run| run.item == item.id),
    }
    for run in runs
        .iter_mut()
        .filter(|run| Some(run.id.as_str()) == ending)
    {
        run.outcome = Some("stalled".to_string());
    }
    in_words(&runs, built)
}

/// `built` is the ticket's latest build: a judge does not get its harness.
fn in_words(runs: &[Run], built: Option<(String, String)>) -> Option<String> {
    if !runs.iter().any(|run| run.fallback_set) {
        return None;
    }
    let judges = matches!(runs[0].phase.as_deref(), Some("verify" | "review"));
    let barred = built
        .filter(|_| judges)
        .map(|(harness, run)| {
            format!(". {harness} built the code (run {run}), so it may not judge it")
        })
        .unwrap_or_default();
    // Harnesses and outcomes in the order they first came up.
    let mut harnesses: Vec<(&str, Vec<(String, usize)>)> = Vec::new();
    for run in runs {
        let harness = run.runtime.as_deref().unwrap_or("unknown harness");
        let outcome = match (run.error_kind(), &run.error) {
            (Some(_), Some(error)) => format!("ended with an error: {}", error.words()),
            (Some(_), None) => "ended with an error".to_string(),
            _ => run.outcome.as_deref().unwrap_or("at work").to_string(),
        };
        let at = harnesses
            .iter()
            .position(|(known, _)| *known == harness)
            .unwrap_or_else(|| {
                harnesses.push((harness, Vec::new()));
                harnesses.len() - 1
            });
        let outcomes = &mut harnesses[at].1;
        match outcomes.iter_mut().find(|(known, _)| *known == outcome) {
            Some((_, count)) => *count += 1,
            None => outcomes.push((outcome, 1)),
        }
    }
    let harnesses: Vec<String> = harnesses
        .iter()
        .map(|(harness, outcomes)| {
            let outcomes: Vec<String> = outcomes
                .iter()
                .map(|(outcome, count)| match outcome.as_str() {
                    "launch-failed" if *count == 1 => "1 failed start".to_string(),
                    "launch-failed" => format!("{count} failed starts"),
                    "usage-limit" => format!("{count} stopped by a usage limit"),
                    "stalled" => format!("{count} taken back"),
                    "done" => format!("{count} finished"),
                    "handoff" => format!("{count} handed off"),
                    other => format!("{count} {other}"),
                })
                .collect();
            format!("{harness}: {}", outcomes.join(", "))
        })
        .collect();
    Some(format!("Tried: {}{barred}", harnesses.join("; ")))
}

/// `reason`, with what was tried when there is anything to say.
pub(crate) fn with_tried(reason: String, tried: Option<String>) -> String {
    match tried {
        Some(tried) => format!("{reason}. {tried}"),
        None => reason,
    }
}

/// The session of an ended run of the item, or of its ticket, that is still
/// there. Its agent can still work, so no other run starts beside it.
pub fn still_running(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> Option<String> {
    list(paths, instance)
        .into_iter()
        .filter(|run| {
            (run.item == item.id || (run.ticket.is_some() && run.ticket == item.ticket))
                && run.per_run
                && !run.is_open()
                && !run.session_closed
        })
        .find(|run| {
            run.session
                .as_deref()
                .is_some_and(crate::supervise::session_alive)
        })
        .map(|run| run.id)
}

/// The most recent run of `phase` for `ticket`, open or closed.
pub fn latest(paths: &FactoryPaths, instance: &str, ticket: &str, phase: &str) -> Option<Run> {
    list(paths, instance)
        .into_iter()
        .rfind(|run| run.ticket.as_deref() == Some(ticket) && run.phase.as_deref() == Some(phase))
}

/// Renew the runs a seat holds: the run of `item`, or of every item the
/// seat has claimed. A seat may renew only its own claims. A per-run
/// process (`FACTORY_RUN` set) renews its own run and nothing else. The
/// queue lock is held so a take-back cannot interleave with the renewal.
pub fn heartbeat_held(
    paths: &FactoryPaths,
    instance: &str,
    item: Option<&str>,
    seat: Option<&str>,
) -> Result<Vec<Run>> {
    let seat = seat
        .map(str::to_string)
        .or_else(|| std::env::var("FACTORY_SEAT").ok())
        .filter(|seat| !seat.trim().is_empty());
    let state = crate::state::load_instance(paths, instance)?;
    let seat = match seat {
        Some(seat) => Some(crate::state::resolve_destination(&state, &seat)?.address()),
        None => None,
    };
    // A seat process renews only its own claims.
    if let Some(caller) = std::env::var("FACTORY_SEAT")
        .ok()
        .filter(|value| !value.trim().is_empty())
    {
        let caller = crate::state::resolve_destination(&state, &caller)?.address();
        if seat.as_deref() != Some(caller.as_str()) {
            bail!("seat {caller} can renew only its own runs");
        }
    }
    let own_run = std::env::var("FACTORY_RUN")
        .ok()
        .filter(|run| !run.trim().is_empty());
    // A seat process renews the run it holds, by name: a task left over
    // from an older claim must not keep a newer run alive.
    if own_run.is_none()
        && std::env::var("FACTORY_SEAT").is_ok_and(|value| !value.trim().is_empty())
    {
        bail!("a seat renews the run it holds: pass `--run <run>` with the run `factory queue claim` gave you");
    }
    let _lock = crate::queue::lock_queue(paths, instance)?;
    let items = crate::queue::load_all_items(paths, instance)?;
    let mut renewed = Vec::new();
    if let Some(own) = own_run.as_deref() {
        let Some(held) = items.iter().find(|queued| {
            queued.status == crate::queue::QueueStatus::Claimed
                && queued.run.as_deref() == Some(own)
                && item.is_none_or(|wanted| queued.id == wanted)
        }) else {
            bail!("run '{own}' no longer holds an item; stop work");
        };
        if seat.is_some() && held.claimed_by != seat {
            bail!("run '{own}' belongs to another seat");
        }
        renewed.push(heartbeat(paths, instance, own)?);
        return Ok(renewed);
    }
    for queued in items.iter().filter(|queued| {
        queued.status == crate::queue::QueueStatus::Claimed
            && item.is_none_or(|wanted| queued.id == wanted)
    }) {
        if seat.is_some() && queued.claimed_by != seat {
            if item.is_some() {
                bail!(
                    "item '{}' is held by {}, not the calling seat",
                    queued.id,
                    queued.claimed_by.as_deref().unwrap_or("nobody")
                );
            }
            continue;
        }
        if seat.is_none() && item.is_none() {
            bail!("name an item or a seat (FACTORY_SEAT is not set)");
        }
        if let Some(run) = &queued.run {
            renewed.push(heartbeat(paths, instance, run)?);
        }
    }
    if let Some(wanted) = item {
        if renewed.is_empty() && !items.iter().any(|queued| queued.id == wanted) {
            bail!("queue item '{wanted}' not found");
        }
    }
    Ok(renewed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::RunTemplate;
    use crate::queue::{self, NewQueueItem, QueueStatus};
    use crate::state::{load_instance, save_instance, InstanceState};
    use serde_json::json;

    /// An instance `demo` with a per-run build seat and a review seat that has
    /// its own session.
    /// A home of its own for every call: a test may ask for several with one
    /// tag within the same second.
    fn fixture(tag: &str) -> FactoryPaths {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-runs-{tag}-{}-{}-{}",
            std::process::id(),
            now_iso().replace(':', "-"),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let paths = FactoryPaths::with_home(&home);
        fs::create_dir_all(paths.instance_dir("demo")).unwrap();
        let seat = |pod: &str, role: &str, runtime: &str| {
            json!({
                "address": format!("{pod}-{role}@demo"), "pod": pod, "member": role,
                "role": role, "runtime": runtime, "model": "seat-model", "effort": "low",
                "cwd": ".", "session": format!("factory-demo-{role}"),
                "startup_path": "startup.md", "status": "running",
            })
        };
        let mut build = seat("delivery", "build", "claude-code");
        build["run_template"] = json!({
            "runtime": "claude-code", "yolo": true, "model": "small", "effort": "medium",
            "retry_model": "large", "retry_effort": "high", "capacity": 1,
        });
        let state: InstanceState = serde_json::from_value(json!({
            "name": "demo", "spec_name": "sdlc-factory", "cwd": home, "host": "test-host",
            "created_at": now_iso(), "updated_at": now_iso(), "status": "running",
            "seats": [build, seat("assurance", "review", "codex")],
        }))
        .unwrap();
        save_instance(&paths, &state).unwrap();
        paths
    }

    fn template(paths: &FactoryPaths, change: impl FnOnce(&mut RunTemplate)) {
        let mut state = load_instance(paths, "demo").unwrap();
        change(state.seats[0].run_template.as_mut().unwrap());
        save_instance(paths, &state).unwrap();
    }

    fn item(paths: &FactoryPaths, seat: &str, phase: &str) -> QueueItem {
        queue::create_item(
            paths,
            "demo",
            NewQueueItem {
                destination: seat.to_string(),
                summary: "work".to_string(),
                ticket: Some("t-1".to_string()),
                phase: Some(phase.to_string()),
                ..NewQueueItem::default()
            },
        )
        .unwrap()
    }

    fn reserve(paths: &FactoryPaths, id: &str) -> Run {
        queue::reserve_for_run(paths, "demo", id, "delivery-build@demo", 1)
            .unwrap()
            .unwrap()
            .1
    }

    /// Harness, model, and effort of a run.
    fn used(run: &Run) -> [Option<&str>; 3] {
        [&run.runtime, &run.model, &run.effort].map(Option::as_deref)
    }

    #[test]
    fn a_run_records_what_its_session_is_started_with() {
        let paths = fixture("setup");
        let build = item(&paths, "delivery-build", "build");
        // The record as it is when the item is reserved counts, not a copy
        // the dispatcher read before.
        template(&paths, |template| template.model = Some("new".to_string()));
        let first = reserve(&paths, &build.id);
        assert_eq!(
            used(&first),
            [Some("claude-code"), Some("new"), Some("medium")]
        );
        assert_eq!(
            used(&load(&paths, "demo", &first.id).unwrap()),
            used(&first)
        );
        // Another try uses the retry values.
        queue::take_back(&paths, "demo", &build.id, &first.id, "gone", 9, None).unwrap();
        let second = reserve(&paths, &build.id);
        assert_eq!(
            used(&second),
            [Some("claude-code"), Some("large"), Some("high")]
        );
        queue::take_back(&paths, "demo", &build.id, &second.id, "gone", 9, None).unwrap();
        // What is left to the harness is not recorded.
        template(&paths, |template| {
            template.retry_model = None;
            template.model = Some(" ".to_string());
        });
        assert_eq!(
            used(&reserve(&paths, &build.id)),
            [Some("claude-code"), None, Some("high")]
        );
    }

    #[test]
    fn rework_is_a_retry_and_a_failed_start_is_none() {
        let paths = fixture("retry");
        let first = item(&paths, "delivery-build", "build");
        let run = reserve(&paths, &first.id);
        queue::release_launch(&paths, "demo", &first.id, &run.id).unwrap();
        let run = reserve(&paths, &first.id);
        assert_eq!(run.model.as_deref(), Some("small"));
        queue::complete_item(&paths, "demo", &first.id, None, Some("delivery-build")).unwrap();
        let rework = item(&paths, "delivery-build", "build");
        assert_eq!(reserve(&paths, &rework.id).model.as_deref(), Some("large"));
    }

    #[test]
    fn a_claim_by_hand_records_what_is_known() {
        let paths = fixture("by-hand");
        let claim = |seat: &str, phase: &str| {
            let item = item(&paths, seat, phase);
            let claimed = queue::claim_item(&paths, "demo", &item.id, Some(seat)).unwrap();
            assert_eq!(claimed.status, QueueStatus::Claimed);
            load(&paths, "demo", &claimed.run.unwrap()).unwrap()
        };
        assert_eq!(
            used(&claim("assurance-review", "review")),
            [Some("codex"), Some("seat-model"), Some("low")]
        );
        assert_eq!(
            used(&claim("delivery-build", "build")),
            [Some("claude-code"), None, None]
        );
    }

    #[test]
    fn records_from_before_still_load() {
        let run: Run = serde_json::from_value(json!({
            "id": "q-0001-r1", "item": "q-0001", "seat": "delivery-build@demo",
            "runtime": "codex", "started_at": now_iso(), "heartbeat_at": now_iso(),
        }))
        .unwrap();
        assert_eq!(used(&run), [Some("codex"), None, None]);
        let seat: SeatState = serde_json::from_value(json!({
            "address": "a-b@demo", "pod": "a", "member": "b", "role": "b", "cwd": ".",
            "runtime": "codex", "session": "s", "startup_path": "s.md", "status": "running",
            "run_template": {"runtime": "codex", "yolo": true, "capacity": 1},
        }))
        .unwrap();
        assert!(seat.effort.is_none());
    }

    /// A run of the same work: its harness, and how it ended.
    fn ended(number: usize, runtime: &str, outcome: &str) -> Run {
        Run {
            id: format!("r{number}"),
            runtime: Some(runtime.to_string()),
            outcome: Some(outcome.to_string()),
            ..Run::default()
        }
    }

    #[test]
    fn the_harness_changes_when_it_cannot_run_the_work() {
        const FAILED: &str = "launch-failed";
        const DEAD: &str = "stalled";
        let next = |runs: &[(&str, &str)]| {
            let mut earlier: Vec<Run> = runs
                .iter()
                .enumerate()
                .map(|(at, (runtime, outcome))| ended(at + 1, runtime, outcome))
                .collect();
            earlier.reverse();
            fallback_reason("claude-code", "codex", &earlier)
        };
        let (main, other) = ("claude-code", "codex");
        assert_eq!(next(&[]), None);
        // A failed start counts the second time, a take-back at once.
        assert_eq!(next(&[(main, FAILED)]), None);
        assert_eq!(
            next(&[(main, FAILED), (main, FAILED)]).as_deref(),
            Some("claude-code failed to start twice in a row")
        );
        assert_eq!(
            next(&[(main, DEAD)]).as_deref(),
            Some("run r1 on claude-code was taken back")
        );
        assert!(next(&[(main, FAILED), (main, DEAD)]).is_some());
        // The fallback gets the same two chances, then the main is next.
        let twice = [(main, FAILED), (main, FAILED), (other, FAILED)];
        assert!(next(&twice).is_some());
        assert_eq!(next(&[&twice[..], &[(other, FAILED)]].concat()), None);
        assert_eq!(next(&[(main, DEAD), (other, DEAD)]), None);
        assert!(next(&[(main, DEAD), (other, FAILED)]).is_some());
        // An earlier failure on the other harness is no second one in a row.
        assert_eq!(
            next(&[(other, FAILED), (other, FAILED), (main, FAILED)]),
            None
        );
        // Settings that changed in between: neither of the two is the main.
        assert_eq!(next(&[("gone", DEAD)]), None);
        assert_eq!(next(&[("gone", FAILED), ("gone", FAILED)]), None);

        // Failing by turns: two starts each, up to the sixth.
        let mut runs: Vec<Run> = Vec::new();
        let mut order = Vec::new();
        for number in 1..=6 {
            let why = fallback_reason(main, other, &runs);
            let runtime = if why.is_some() { other } else { main };
            order.push(runtime);
            let run = Run {
                fallback: why,
                ..ended(number, runtime, FAILED)
            };
            runs.insert(0, run);
        }
        assert_eq!(order, [main, main, other, other, main, main]);
        // The second try on the fallback says why it is there.
        assert_eq!(runs[2].fallback, runs[3].fallback);
        assert!(runs[2].fallback.is_some());
    }

    fn with_fallback(tag: &str) -> FactoryPaths {
        let paths = fixture(tag);
        template(&paths, |template| {
            template.fallback = Some(crate::specs::Fallback {
                runtime: "codex".to_string(),
                model: Some("other".to_string()),
                effort: None,
            })
        });
        paths
    }

    fn take_back(paths: &FactoryPaths, run: &Run) {
        queue::take_back(paths, "demo", &run.item, &run.id, "gone", 9, None).unwrap();
    }

    #[test]
    fn a_fallback_run_uses_only_the_fallbacks_values() {
        let paths = with_fallback("values");
        let build = item(&paths, "delivery-build", "build");
        let first = reserve(&paths, &build.id);
        assert_eq!(first.fallback, None);
        take_back(&paths, &first);
        // A retry too, but the retry values are the main's.
        let second = reserve(&paths, &build.id);
        assert_eq!(used(&second), [Some("codex"), Some("other"), None]);
        assert_eq!(
            second.fallback.as_deref(),
            Some("run q-0001-r1 on claude-code was taken back")
        );
        take_back(&paths, &second);
        let third = reserve(&paths, &build.id);
        assert_eq!(
            used(&third),
            [Some("claude-code"), Some("large"), Some("high")]
        );
        assert_eq!(third.fallback, None);
        // The settings read under the lock decide, also when they just changed.
        take_back(&paths, &third);
        template(&paths, |template| template.fallback = None);
        let fourth = reserve(&paths, &build.id);
        assert_eq!(fourth.runtime.as_deref(), Some("claude-code"));
    }

    #[test]
    fn other_work_starts_on_the_main() {
        // What came between the taken-back run and the next one.
        let next = |case: &str, between: &dyn Fn(&FactoryPaths, &Run) -> QueueItem| {
            let paths = with_fallback(case);
            let build = item(&paths, "delivery-build", "build");
            let run = reserve(&paths, &build.id);
            take_back(&paths, &run);
            let on_fallback = reserve(&paths, &build.id);
            assert_eq!(on_fallback.runtime.as_deref(), Some("codex"), "{case}");
            let item = between(&paths, &on_fallback);
            reserve(&paths, &item.id).runtime.unwrap()
        };
        let close = |paths: &FactoryPaths, run: &Run, fail: bool| {
            let by = Some("delivery-build");
            if fail {
                queue::fail_item(paths, "demo", &run.item, None, by).unwrap();
            } else {
                queue::complete_item(paths, "demo", &run.item, None, by).unwrap();
            }
        };
        assert_eq!(
            next("control", &|paths, run| {
                queue::release_launch(paths, "demo", &run.item, &run.id).unwrap();
                queue::get_item(paths, "demo", &run.item).unwrap()
            }),
            "codex"
        );
        for (case, fail) in [("done", false), ("failed", true)] {
            assert_eq!(
                next(case, &|paths, run| {
                    close(paths, run, fail);
                    item(paths, "delivery-build", "build")
                }),
                "claude-code",
                "{case}"
            );
        }
        assert_eq!(
            next("blocked", &|paths, run| {
                let by = Some("delivery-build");
                queue::block_item(paths, "demo", &run.item, None, None, by).unwrap();
                queue::unblock(paths, "demo", &run.item, "woken", None)
                    .unwrap()
                    .unwrap()
            }),
            "claude-code"
        );
        assert_eq!(
            next("handoff", &|paths, run| {
                let seat = "delivery-build";
                queue::handoff_item(paths, "demo", &run.item, seat, None, Some(seat)).unwrap()
            }),
            "claude-code"
        );
        // Another phase of the ticket ran in between.
        assert_eq!(
            next("phase", &|paths, run| {
                take_back(paths, run);
                let plan = item(paths, "delivery-build", "plan");
                let failed = reserve(paths, &plan.id);
                assert_eq!(failed.runtime.as_deref(), Some("claude-code"));
                queue::release_launch(paths, "demo", &plan.id, &failed.id).unwrap();
                item(paths, "delivery-build", "build")
            }),
            "claude-code"
        );
        // An answer came: the next item delivers it.
        assert_eq!(
            next("answer", &|paths, run| {
                queue::release_launch(paths, "demo", &run.item, &run.id).unwrap();
                queue::create_item(
                    paths,
                    "demo",
                    NewQueueItem {
                        destination: "delivery-build".to_string(),
                        summary: "work".to_string(),
                        ticket: Some("t-1".to_string()),
                        phase: Some("build".to_string()),
                        answers_delivered: Some(1),
                        ..NewQueueItem::default()
                    },
                )
                .unwrap()
            }),
            "claude-code"
        );
    }

    #[test]
    fn work_goes_on_over_items_and_work_without_a_phase_within_one() {
        let paths = with_fallback("items");
        let first = item(&paths, "delivery-build", "build");
        let run = reserve(&paths, &first.id);
        take_back(&paths, &run);
        // The router replaced the item of the dead run.
        let second = item(&paths, "delivery-build", "build");
        let run = reserve(&paths, &second.id);
        assert_eq!(run.runtime.as_deref(), Some("codex"));
        queue::complete_item(&paths, "demo", &second.id, None, Some("delivery-build")).unwrap();

        let plain = || {
            let new = NewQueueItem {
                destination: "delivery-build".to_string(),
                summary: "other work".to_string(),
                ..NewQueueItem::default()
            };
            queue::create_item(&paths, "demo", new).unwrap()
        };
        let (one, two) = (plain(), plain());
        take_back(&paths, &reserve(&paths, &one.id));
        let other = reserve(&paths, &two.id);
        assert_eq!(other.runtime.as_deref(), Some("claude-code"));
        queue::complete_item(&paths, "demo", &two.id, None, Some("delivery-build")).unwrap();
        assert_eq!(reserve(&paths, &one.id).runtime.as_deref(), Some("codex"));
    }

    #[test]
    fn cancelling_a_ticket_says_nothing_about_its_harness() {
        let paths = with_fallback("cancelled");
        let build = item(&paths, "delivery-build", "build");
        take_back(&paths, &reserve(&paths, &build.id));
        let again = queue::get_item(&paths, "demo", &build.id).unwrap();
        assert_eq!(same_work(&paths, "demo", &again).len(), 1);
        let ticket: tickets::Ticket = serde_json::from_value(json!({
            "id": "t-1", "title": "x", "state": "ready-for-agent", "repo": paths.home,
            "created_at": now_iso(), "updated_at": now_iso(),
            "history": [{"at": now_iso(), "actor": "operator", "state": "wontfix"}],
        }))
        .unwrap();
        tickets::save_ticket(&paths, "demo", &ticket).unwrap();
        assert!(same_work(&paths, "demo", &again).is_empty());
    }

    #[test]
    fn a_person_learns_what_was_tried_on_each_harness() {
        let paths = with_fallback("tried");
        let build = item(&paths, "delivery-build", "build");
        let words = |ending: Option<&str>| {
            let now = queue::get_item(&paths, "demo", &build.id).unwrap();
            tried_for(&paths, "demo", &now, ending)
        };
        assert_eq!(words(None), None);
        for _ in 0..3 {
            let run = reserve(&paths, &build.id);
            queue::release_launch(&paths, "demo", &build.id, &run.id).unwrap();
        }
        assert_eq!(
            words(None).unwrap(),
            "Tried: claude-code: 2 failed starts; codex: 1 failed start"
        );
        take_back(&paths, &reserve(&paths, &build.id));
        // The limit counts both harnesses; the note says so at once.
        let last = reserve(&paths, &build.id);
        let taken = queue::take_back(&paths, "demo", &build.id, &last.id, "gone", 2, None)
            .unwrap()
            .unwrap();
        assert_eq!(taken.destination, "human@demo");
        let said = "Tried: claude-code: 2 failed starts, 1 taken back; codex: 1 failed start, 1 taken back";
        assert_eq!(
            taken.blocked_reason.unwrap(),
            format!("stalled: taken back 2 times (gone). {said}")
        );
        assert_eq!(words(None).unwrap(), said);
        assert_eq!(tried(&paths, "demo", "t-1", "build", 0).unwrap(), said);
        // Runs that saw no later answer are not counted after it.
        assert_eq!(tried(&paths, "demo", "t-1", "build", 1), None);

        // A role without a fallback reads as before.
        let paths = fixture("tried-none");
        let build = item(&paths, "delivery-build", "build");
        let run = reserve(&paths, &build.id);
        let taken = queue::take_back(&paths, "demo", &build.id, &run.id, "gone", 1, None)
            .unwrap()
            .unwrap();
        assert_eq!(
            taken.blocked_reason.as_deref(),
            Some("stalled: taken back 1 times (gone)")
        );
    }

    /// Pause these harnesses for an hour, and no others.
    fn pause_only(paths: &FactoryPaths, harnesses: &[&str]) {
        let now = chrono::Utc::now();
        let pause = json!({"kind": "weekly", "since": now, "until": now + chrono::Duration::hours(1), "known": true, "by": "x"});
        let paused: serde_json::Map<_, _> = harnesses
            .iter()
            .map(|harness| (harness.to_string(), json!({"pause": pause})))
            .collect();
        let file = paths.state_dir().join("pauses.json");
        crate::util::write_json(&file, &json!({"harnesses": paused})).unwrap();
    }

    fn codex() -> Option<crate::specs::Fallback> {
        serde_json::from_value(json!({"runtime": "codex", "model": "other"})).unwrap()
    }

    const CLAUDE_PAUSED: &str = "claude-code is paused at a usage limit";

    #[test]
    fn limits_fallback_runs_the_work_while_the_other_harness_is_paused() {
        let paths = fixture("limits-other");
        template(&paths, |template| template.fallback = codex());
        change_review(&paths, |review| {
            review.run_template = serde_json::from_value(json!({
                "runtime": "codex", "yolo": true, "capacity": 1,
                "fallback": {"runtime": "claude-code"},
            }))
            .unwrap();
        });
        let start = |id: &str| reserve(&paths, id);
        let dies = |item: &QueueItem, run: &Run| {
            queue::take_back(&paths, "demo", &item.id, &run.id, "gone", 9, None).unwrap()
        };
        pause_only(&paths, &["claude-code"]);
        let build = item(&paths, "delivery-build", "build");
        let first = start(&build.id);
        assert_eq!(used(&first), [Some("codex"), Some("other"), None]);
        assert_eq!(first.fallback.as_deref(), Some(CLAUDE_PAUSED));
        assert_eq!(first.paused.as_deref(), Some("claude-code"));
        // Taken back there: that says nothing about Claude Code, which is next
        // once the pause is over.
        dies(&build, &first);
        assert_eq!(
            start_and_drop(&paths, &build).runtime.as_deref(),
            Some("codex")
        );
        pause_only(&paths, &[]);
        let third = start(&build.id);
        assert_eq!(third.runtime.as_deref(), Some("claude-code"));
        assert_eq!((&third.fallback, &third.paused), (&None, &None));
        // Now the fallback is due, and paused: the main goes on.
        dies(&build, &third);
        pause_only(&paths, &["codex"]);
        let fourth = start(&build.id);
        assert_eq!(fourth.runtime.as_deref(), Some("claude-code"));
        assert_eq!(fourth.paused.as_deref(), Some("codex"));
        dies(&build, &fourth);
        pause_only(&paths, &[]);
        let fifth = start(&build.id);
        let why = format!("run {} on claude-code was taken back", third.id);
        assert_eq!(fifth.fallback.as_deref(), Some(why.as_str()));
        // A limit stop on the fallback leaves it the one to use.
        queue::release_limited(&paths, "demo", &build.id, &fifth.id).unwrap();
        assert_eq!(start(&build.id).fallback.as_deref(), Some(why.as_str()));
    }

    /// The next run of the item, taken back at once.
    fn start_and_drop(paths: &FactoryPaths, item: &QueueItem) -> Run {
        let run = reserve(paths, &item.id);
        queue::take_back(paths, "demo", &item.id, &run.id, "gone", 9, None).unwrap();
        run
    }

    fn change_review(paths: &FactoryPaths, change: impl FnOnce(&mut SeatState)) {
        let mut state = load_instance(paths, "demo").unwrap();
        change(&mut state.seats[1]);
        save_instance(paths, &state).unwrap();
    }

    #[test]
    fn limits_fallback_waits_when_no_other_harness_may_do_the_work() {
        let paths = fixture("limits-wait");
        let build = item(&paths, "delivery-build", "build");
        let waits = |item: &QueueItem| -> Vec<String> {
            let state = load_instance(&paths, "demo").unwrap();
            let seat = state
                .seats
                .iter()
                .find(|seat| seat.address == item.destination);
            let seat = seat.unwrap();
            let waits = waits_for(&paths, "demo", item, seat);
            let started = queue::reserve_for_run(&paths, "demo", &item.id, &seat.address, 9);
            assert_eq!(started.unwrap().is_none(), !waits.is_empty());
            waits.into_iter().map(|held| held.harness).collect()
        };
        pause_only(&paths, &["claude-code"]);
        // No fallback.
        assert_eq!(waits(&build), ["claude-code"]);
        // One that would leave the review without a judge: it is on Codex only.
        template(&paths, |template| template.fallback = codex());
        assert_eq!(waits(&build), ["claude-code"]);
        let both = |runtime: &str, fallback: serde_json::Value| json!({"runtime": runtime, "yolo": true, "capacity": 9, "fallback": fallback});
        let judge = both("codex", json!({"runtime": "claude-code"}));
        change_review(&paths, |review| {
            review.run_template = serde_json::from_value(judge).unwrap();
        });
        // Both are paused: it waits for either, and writes nothing.
        pause_only(&paths, &["claude-code", "codex"]);
        assert_eq!(waits(&build), ["claude-code", "codex"]);
        assert!(list(&paths, "demo").is_empty());
        let queued = queue::get_item(&paths, "demo", &build.id).unwrap();
        assert_eq!(
            (queued.status, queued.history.len()),
            (QueueStatus::Queued, 1)
        );

        // Claude Code builds. Its judge may only be Codex, and waits for it.
        pause_only(&paths, &["codex"]);
        assert!(waits(&build).is_empty());
        queue::complete_item(&paths, "demo", &build.id, None, Some("delivery-build")).unwrap();
        let review = item(&paths, "assurance-review", "review");
        assert_eq!(waits(&review), ["codex"]);
        pause_only(&paths, &["claude-code"]);
        assert!(waits(&review).is_empty());
    }

    #[test]
    fn a_judge_gets_the_harness_that_did_not_build() {
        let paths = fixture("judge");
        let seat = "assurance-review@demo";
        let change = |change: &dyn Fn(&mut SeatState)| {
            let mut state = load_instance(&paths, "demo").unwrap();
            change(&mut state.seats[1]);
            save_instance(&paths, &state).unwrap();
        };
        let judge = |fallback: Option<&str>| {
            let template: RunTemplate = serde_json::from_value(json!({
                "runtime": "codex", "yolo": true, "capacity": 9,
                "fallback": fallback.map(|runtime| json!({"runtime": runtime})),
            }))
            .unwrap();
            change(&|seat| seat.run_template = Some(template.clone()));
        };
        let start = |id: &str| {
            queue::reserve_for_run(&paths, "demo", id, seat, 9)
                .map(|started| started.unwrap().1)
                .map_err(|error| error.to_string())
        };
        let built_on = |runtime: &str| {
            let mut run = ended(1, runtime, "done");
            (run.ticket, run.phase) = (Some("t-1".to_string()), Some("build".to_string()));
            run.started_at = "2026-01-01T00:00:00Z".to_string();
            save(&paths, "demo", &run).unwrap();
        };
        let review = item(&paths, seat, "review");

        // Its main built the code: the fallback, and never anything else.
        judge(Some("claude-code"));
        built_on("codex");
        for _ in 0..3 {
            let run = start(&review.id).unwrap();
            assert_eq!(run.runtime.as_deref(), Some("claude-code"));
            assert_eq!(
                run.fallback.as_deref(),
                Some("codex built the code (run r1)")
            );
            queue::release_launch(&paths, "demo", &review.id, &run.id).unwrap();
        }
        // The fallback did: the main, however often it fails.
        built_on("claude-code");
        for _ in 0..3 {
            let run = start(&review.id).unwrap();
            assert_eq!(run.runtime.as_deref(), Some("codex"));
            assert_eq!(run.fallback, None);
            take_back(&paths, &run);
        }
        let said = tried(&paths, "demo", "t-1", "review", 0).unwrap();
        assert_eq!(
            said,
            "Tried: claude-code: 3 failed starts; codex: 3 taken back. claude-code built the code (run r1), so it may not judge it"
        );

        // Nobody is left: refused, and nothing is written.
        built_on("codex");
        judge(None);
        let runs = list(&paths, "demo").len();
        let why = start(&review.id).unwrap_err();
        assert!(why.starts_with("review has no harness"), "{why}");
        let state = load_instance(&paths, "demo").unwrap();
        let known = no_judge(&paths, "demo", &state.seats[1], "t-1", "review");
        assert_eq!(known.as_ref(), Some(&why));
        change(&|seat| seat.run_template = None);
        assert!(queue::claim_item(&paths, "demo", &review.id, Some(seat)).is_err());
        assert_eq!(list(&paths, "demo").len(), runs);
        let untouched = queue::get_item(&paths, "demo", &review.id).unwrap();
        assert_eq!(untouched.status, QueueStatus::Queued);

        // The phase alone does not make a judge, nor a failed start a builder.
        let own = item(&paths, "delivery-build", "review");
        assert!(queue::claim_item(&paths, "demo", &own.id, Some("delivery-build")).is_ok());
        let mut failed = ended(2, "claude-code", "launch-failed");
        (failed.ticket, failed.phase) = (Some("t-1".to_string()), Some("build".to_string()));
        failed.started_at = "2026-01-02T00:00:00Z".to_string();
        save(&paths, "demo", &failed).unwrap();
        assert_eq!(builder(&paths, "demo", "t-1").unwrap().unwrap().1, "r1");
        // One that a usage limit stopped may have pushed code.
        failed.outcome = Some("usage-limit".to_string());
        save(&paths, "demo", &failed).unwrap();
        assert_eq!(builder(&paths, "demo", "t-1").unwrap().unwrap().1, "r2");
        assert_eq!(attempts(&paths, "demo", "t-1", "build", 0), 1);
        assert_eq!(limit_stops(&paths, "demo", "t-1", "build", 0), 1);
    }

    /// An error that ended a run's session.
    fn error(kind: Kind) -> SessionError {
        SessionError {
            kind,
            code: Some("some_code".to_string()),
            status: None,
        }
    }

    const KINDS: [(Kind, bool); 6] = [
        (Kind::Refused, false),
        (Kind::SignedOut, false),
        (Kind::Model, false),
        (Kind::Overloaded, false),
        (Kind::Access, false),
        (Kind::Other, true),
    ];

    #[test]
    fn errors_use_a_try_only_when_the_work_may_have_caused_them() {
        for (kind, counts) in KINDS {
            let paths = fixture("errors-tries");
            let build = item(&paths, "delivery-build", "build");
            let run = reserve(&paths, &build.id);
            assert!(
                queue::release_failed(&paths, "demo", &build.id, &run.id, &error(kind)).unwrap()
            );
            // Once: the run no longer holds the item.
            assert!(
                !queue::release_failed(&paths, "demo", &build.id, &run.id, &error(kind)).unwrap()
            );
            let count = u32::from(counts);
            assert_eq!(attempts(&paths, "demo", "t-1", "build", 0), count);
            assert_eq!(error_stops(&paths, "demo", "t-1", "build", 0), 1 - count);
            assert_eq!(limit_stops(&paths, "demo", "t-1", "build", 0), 0);
            let again = queue::get_item(&paths, "demo", &build.id).unwrap();
            assert_eq!(again.retries, count);
            assert_eq!(is_retry(&paths, "demo", &again), counts);
            // It may have pushed code.
            let built = builder(&paths, "demo", "t-1").unwrap().unwrap();
            assert_eq!(built, ("claude-code".to_string(), run.id.clone()));
            // A record that does not say which error it was counts.
            let mut record = load(&paths, "demo", &run.id).unwrap();
            record.error = None;
            save(&paths, "demo", &record).unwrap();
            assert_eq!(attempts(&paths, "demo", "t-1", "build", 0), 1);
        }
    }

    const C: &str = "claude-code";
    const X: &str = "codex";

    /// A per-run seat and what holds for it.
    #[derive(Clone)]
    struct Case {
        fallback: bool,
        main: &'static str,
        built: Option<&'static str>,
        paused: Vec<String>,
        /// Harnesses whose work nobody could judge.
        unjudged: &'static [&'static str],
        used_up: bool,
    }

    const PAIR: Case = Case {
        fallback: true,
        main: C,
        built: None,
        paused: Vec::new(),
        unjudged: &[],
        used_up: false,
    };

    fn kind_of(word: &str) -> Option<Kind> {
        KINDS
            .into_iter()
            .map(|(kind, _)| kind)
            .find(|kind| json!(kind) == *word)
    }

    /// What `choose` says after these runs, oldest first: their harness and
    /// how each ended, an error by its kind. The last one ended just now.
    fn after(case: &Case, runs: &[(&'static str, &str)]) -> String {
        let now = Utc::now();
        let mut row: Vec<Run> = Vec::new();
        for (at, (runtime, end)) in runs.iter().enumerate() {
            let paused = end.strip_prefix("avoided:");
            let end = paused.unwrap_or(end);
            let kind = kind_of(end);
            let mut run = ended(at + 1, runtime, kind.map_or(end, |_| "session-error"));
            run.error = kind.map(error);
            run.ended_at = Some(now.to_rfc3339());
            run.paused = paused.map(|_| "the other".to_string());
            row.insert(0, run);
        }
        let other = if case.main == C { X } else { C };
        let seat = Harnesses {
            main: case.main,
            fallback: case.fallback.then_some(other),
            author: case.built.map(|built| (built, "b1")),
            paused: &case.paused,
        };
        let judged = |harness: &str| !case.unjudged.contains(&harness);
        match choose(&row, &seat, judged, || case.used_up, now) {
            Choice::Start {
                harness, fallback, ..
            } => {
                assert_eq!(fallback.is_some(), harness != case.main, "{fallback:?}");
                harness
            }
            Choice::Paused(names) => format!("paused {}", names.join(" ")),
            Choice::After(until, at) => {
                let harness = row[at].runtime.clone().unwrap();
                format!("{harness} in {}", (until - now).num_minutes())
            }
            Choice::Ask(limit) => format!("ask {}", json!(limit).as_str().unwrap()),
        }
    }

    #[test]
    fn errors_choose_the_harness_of_the_next_run() {
        let alone = Case {
            fallback: false,
            ..PAIR
        };
        let paused = |name: &str| Case {
            paused: vec![name.to_string()],
            ..PAIR
        };
        // A judge: one harness built the code.
        let judge = |main, built| Case {
            main,
            built: Some(built),
            ..PAIR
        };
        // A build that only one harness could do and have judged.
        let unjudged = Case {
            unjudged: &[X],
            ..PAIR
        };
        for (case, runs, next) in [
            // Overloaded: the same harness, after the wait.
            (&PAIR, &[(C, "overloaded")][..], "claude-code in 1"),
            (&alone, &[(C, "overloaded")], "claude-code in 1"),
            (&PAIR, &[(C, "stalled"), (X, "overloaded")], "codex in 1"),
            (&PAIR, &[(X, "avoided:overloaded")], "codex in 1"),
            (&paused(C), &[(C, "overloaded")], "codex"),
            // Signed out, no model, no access: the other one at once.
            (&PAIR, &[(C, "signed-out")], "codex"),
            (&PAIR, &[(C, "model")], "codex"),
            (&PAIR, &[(C, "access")], "codex"),
            (&alone, &[(C, "signed-out")], "ask out"),
            (&alone, &[(C, "access")], "ask out"),
            (&paused(X), &[(C, "signed-out")], "ask out"),
            (&unjudged, &[(C, "model")], "ask out"),
            (&judge(X, C), &[(X, "signed-out")], "ask out"),
            (&judge(C, C), &[(X, "signed-out")], "ask out"),
            (&PAIR, &[(C, "signed-out"), (X, "model")], "ask out"),
            // Nor is it handed back later.
            (&PAIR, &[(C, "signed-out"), (X, "stalled")], "codex"),
            (&PAIR, &[(C, "signed-out"), (X, "other")], "codex in 2"),
            (&PAIR, &[(C, "signed-out"), (X, "overloaded")], "codex in 2"),
            (&PAIR, &[(C, "signed-out"), (X, "refused")], "codex in 2"),
            (
                &PAIR,
                &[
                    (C, "signed-out"),
                    (X, "launch-failed"),
                    (X, "launch-failed"),
                ],
                "codex",
            ),
            // A limit on the other one after that only waits.
            (
                &paused(X),
                &[(C, "signed-out"), (X, "usage-limit")],
                "paused codex",
            ),
            (&PAIR, &[(C, "signed-out"), (X, "usage-limit")], "codex"),
            // Refused once: the other one at once, or the same after the wait.
            (&PAIR, &[(C, "refused")], "codex"),
            (&PAIR, &[(X, "avoided:refused")], "claude-code"),
            (&alone, &[(C, "refused")], "claude-code in 1"),
            (&paused(X), &[(C, "refused")], "claude-code in 1"),
            (&unjudged, &[(C, "refused")], "claude-code in 1"),
            (&judge(X, C), &[(X, "refused")], "codex in 1"),
            // Twice, on either, whatever lies between.
            (&alone, &[(C, "refused"), (C, "refused")], "ask refused"),
            (&PAIR, &[(C, "refused"), (X, "refused")], "ask refused"),
            (
                &PAIR,
                &[
                    (C, "refused"),
                    (X, "overloaded"),
                    (X, "stalled"),
                    (C, "refused"),
                ],
                "ask refused",
            ),
            // Another error: as after a run that was taken back.
            (&PAIR, &[(C, "other")], "codex"),
            (&PAIR, &[(C, "other"), (X, "other")], "claude-code in 2"),
            (&PAIR, &[(C, "other"), (X, "stalled")], "claude-code in 1"),
            (&alone, &[(C, "other")], "claude-code in 1"),
            (&judge(X, C), &[(X, "other")], "codex in 1"),
            (&judge(C, C), &[(X, "other")], "codex in 1"),
            // Without an error nothing changes.
            (&PAIR, &[][..], "claude-code"),
            (&PAIR, &[(C, "stalled")], "codex"),
            (&PAIR, &[(C, "launch-failed")], "claude-code"),
            (&PAIR, &[(C, "usage-limit")], "claude-code"),
            (&paused(C), &[], "codex"),
            (&judge(C, C), &[], "codex"),
            // The error is not the harness's latest run any more.
            (&alone, &[(C, "overloaded"), (C, "stalled")], "claude-code"),
            // Two errors in a row are no failed starts.
            (
                &PAIR,
                &[(C, "overloaded"), (C, "overloaded")],
                "claude-code in 2",
            ),
        ] {
            assert_eq!(after(case, runs), next, "{runs:?}");
        }
        // No judge ever gets the builder's harness.
        for main in [C, X] {
            for (kind, _) in KINDS {
                let word = json!(kind);
                let word = word.as_str().unwrap();
                let next = after(&judge(main, C), &[(X, word)]);
                assert!(!next.contains(C), "{main} {word}: {next}");
            }
        }
        let used_up = Case {
            used_up: true,
            ..PAIR
        };
        assert_eq!(after(&used_up, &[(C, "other")]), "ask tries");
        assert_eq!(after(&used_up, &[(C, "overloaded")]), "claude-code in 1");
    }

    #[test]
    fn errors_wait_longer_each_time_up_to_the_twelfth() {
        let mut runs = Vec::new();
        for minutes in [1, 2, 4, 8, 16, 30, 30, 30, 30, 30, 30] {
            runs.push((C, "overloaded"));
            assert_eq!(after(&PAIR, &runs), format!("claude-code in {minutes}"));
        }
        runs.push((C, "overloaded"));
        assert_eq!(after(&PAIR, &runs), "ask errors");
        // Of any kind, with other ends in between.
        *runs.last_mut().unwrap() = (C, "other");
        runs.insert(3, (C, "stalled"));
        assert_eq!(after(&PAIR, &runs), "ask errors");
    }

    /// T-1 is a ticket of the factory, not an issue elsewhere.
    fn record_ticket(paths: &FactoryPaths) {
        let ticket: tickets::Ticket = serde_json::from_value(json!({
            "id": "t-1", "title": "x", "state": "in-progress", "repo": "/nowhere",
            "created_at": now_iso(), "updated_at": now_iso(),
        }))
        .unwrap();
        fs::create_dir_all(paths.tickets_dir("demo")).unwrap();
        tickets::save_ticket(paths, "demo", &ticket).unwrap();
    }

    #[test]
    fn errors_are_forgotten_with_an_answer_or_a_run_that_finished() {
        let paths = with_fallback("errors-anew");
        record_ticket(&paths);
        let fails = |item: &QueueItem, kind: Kind| {
            let run = reserve(&paths, &item.id);
            queue::release_failed(&paths, "demo", &item.id, &run.id, &error(kind)).unwrap();
            run
        };
        let next = |item: &QueueItem| {
            let state = load_instance(&paths, "demo").unwrap();
            next_step(&paths, "demo", item, &state.seats[0]).unwrap()
        };
        let build = item(&paths, "delivery-build", "build");
        let first = fails(&build, Kind::SignedOut);
        assert_eq!(first.runtime.as_deref(), Some(C));
        // The review seat has one harness, Codex: it could judge no such code.
        assert!(matches!(next(&build), Next::Ask(_)));
        let started = queue::reserve_for_run(&paths, "demo", &build.id, "delivery-build@demo", 1);
        assert!(started.unwrap().is_none());
        // The item after an answer.
        let answered = queue::create_item(
            &paths,
            "demo",
            NewQueueItem {
                destination: "delivery-build".to_string(),
                summary: "work".to_string(),
                ticket: Some("t-1".to_string()),
                phase: Some("build".to_string()),
                answers_delivered: Some(1),
                ..NewQueueItem::default()
            },
        )
        .unwrap();
        fails(&answered, Kind::Overloaded);
        let Next::After(wait) = next(&answered) else {
            panic!("it waits");
        };
        assert_eq!(
            (wait.harness.as_str(), wait.error.kind),
            (C, Kind::Overloaded)
        );
        // A run that finished.
        let mut record = list(&paths, "demo").pop().unwrap();
        record.outcome = Some("done".to_string());
        save(&paths, "demo", &record).unwrap();
        assert!(matches!(next(&answered), Next::Start(_)));
    }

    #[test]
    fn errors_are_forgotten_when_a_person_hands_work_without_a_ticket_back() {
        let paths = with_fallback("errors-handed");
        let hand = |item: &QueueItem, to: &str| {
            queue::handoff_item(&paths, "demo", &item.id, to, None, Some("operator")).unwrap()
        };
        let plain = |kind: Option<Kind>| {
            let new = NewQueueItem {
                destination: "delivery-build".to_string(),
                summary: "work".to_string(),
                ..NewQueueItem::default()
            };
            let item = queue::create_item(&paths, "demo", new).unwrap();
            let run = reserve(&paths, &item.id);
            match kind {
                Some(kind) => {
                    queue::release_failed(&paths, "demo", &item.id, &run.id, &error(kind)).unwrap();
                }
                None => {
                    queue::take_back(&paths, "demo", &item.id, &run.id, "silent", 3, None).unwrap();
                }
            }
            item
        };
        // Also when the person blocked it in between.
        for between in ["", "blocked"] {
            let item = plain(Some(Kind::Other));
            assert_eq!(hand(&item, "human").retries, 1);
            if between == "blocked" {
                queue::block_item(&paths, "demo", &item.id, None, None, Some("operator")).unwrap();
            }
            let back = hand(&item, "delivery-build");
            assert_eq!(back.retries, 0, "{between}");
            assert!(same_work(&paths, "demo", &back).is_empty(), "{between}");
            assert!(!is_retry(&paths, "demo", &back), "{between}");
        }
        // The phase of an issue elsewhere, which can have no answer, is the same.
        let elsewhere = item(&paths, "delivery-build", "build");
        let run = reserve(&paths, &elsewhere.id);
        queue::release_failed(&paths, "demo", &elsewhere.id, &run.id, &error(Kind::Other)).unwrap();
        hand(&elsewhere, "human");
        let back = hand(&elsewhere, "delivery-build");
        assert_eq!(back.retries, 0);
        assert!(same_work(&paths, "demo", &back).is_empty());
        // Only silent runs, or a ticket's phase: as before.
        record_ticket(&paths);
        let silent = plain(None);
        hand(&silent, "human");
        assert_eq!(hand(&silent, "delivery-build").retries, 1);
        let build = item(&paths, "delivery-build", "build");
        let run = reserve(&paths, &build.id);
        queue::release_failed(&paths, "demo", &build.id, &run.id, &error(Kind::Other)).unwrap();
        hand(&build, "human");
        assert_eq!(hand(&build, "delivery-build").retries, 1);
    }

    #[test]
    fn an_error_on_record_is_read_with_care() {
        let read = |error: serde_json::Value| -> Option<SessionError> {
            let run: Run = serde_json::from_value(json!({
                "id": "q-0001-r1", "item": "q-0001", "seat": "x", "started_at": now_iso(),
                "heartbeat_at": now_iso(), "outcome": "session-error", "error": error,
            }))
            .unwrap();
            run.error
        };
        assert_eq!(
            read(json!({"kind": "signed-out", "code": "some_code"})),
            Some(error(Kind::SignedOut))
        );
        let unknown = read(json!({"kind": "new", "code": "not a code"})).unwrap();
        assert_eq!((unknown.kind, unknown.code), (Kind::Other, None));
        assert_eq!(read(json!("refused")), None);
        assert_eq!(read(json!({"kind": 3})), None);
    }

    #[test]
    fn a_judge_does_not_start_while_the_builder_is_not_known() {
        let paths = fixture("unknown-builder");
        let seat = "assurance-review@demo";
        let known = |id: &str| builder(&paths, "demo", id);
        let write = |id: &str, text: &str| {
            let file = run_path(&paths, "demo", id).unwrap();
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        // Nothing was built: that is known.
        assert_eq!(known("t-1"), Ok(None));
        let build = item(&paths, "delivery-build", "build");
        let run = reserve(&paths, &build.id);
        queue::complete_item(&paths, "demo", &build.id, None, Some("delivery-build")).unwrap();
        let by_claude = Ok(Some(("claude-code".to_string(), run.id.clone())));
        assert_eq!(known("t-1"), by_claude);

        // The unreadable record of another phase says nothing about the build,
        // nor does the build's about another ticket.
        let review = item(&paths, seat, "review");
        write(&format!("{}-r9", review.id), "{");
        assert_eq!(known("t-1"), by_claude);
        let intact = fs::read_to_string(run_path(&paths, "demo", &run.id).unwrap()).unwrap();
        write(&run.id, "{");
        assert_eq!(known("t-2"), Ok(None));

        let start = || queue::reserve_for_run(&paths, "demo", &review.id, seat, 9);
        let mut nameless: serde_json::Value = serde_json::from_str(&intact).unwrap();
        nameless.as_object_mut().unwrap().remove("runtime");
        let on = |runtime: &str| {
            let mut record: serde_json::Value = serde_json::from_str(&intact).unwrap();
            record["runtime"] = json!(runtime);
            record.to_string()
        };
        for (text, why) in [
            ("{".to_string(), "cannot be read"),
            (nameless.to_string(), "names no harness"),
            (on(""), "names an unknown harness"),
            (on("unknown"), "names an unknown harness"),
        ] {
            write(&run.id, &text);
            let said = start().unwrap_err().to_string();
            assert!(said.contains(&format!("run {} {why}", run.id)), "{said}");
            let claimed = queue::claim_item(&paths, "demo", &review.id, Some(seat));
            assert!(claimed.is_err());
            let untouched = queue::get_item(&paths, "demo", &review.id).unwrap();
            assert_eq!(untouched.status, QueueStatus::Queued);
        }
        // A record nobody can place may be the ticket's latest build.
        write(&run.id, &intact);
        write("q-9999-r1", "{");
        assert!(known("t-1").unwrap_err().contains("q-9999-r1"));
        fs::remove_file(run_path(&paths, "demo", "q-9999-r1").unwrap()).unwrap();
        assert!(start().unwrap().is_some());
    }

    #[test]
    fn a_build_whose_record_is_missing_is_noticed() {
        let paths = fixture("missing-builder");
        let known = || builder(&paths, "demo", "t-1");
        let file = |run: &Run| run_path(&paths, "demo", &run.id).unwrap();
        let by = |run: &Run| Ok(Some(("claude-code".to_string(), run.id.clone())));
        let lost = |run: &Run| {
            let why = known().unwrap_err();
            assert!(why.contains(&format!("run {} is missing", run.id)), "{why}");
        };
        let build = item(&paths, "delivery-build", "build");
        let review = item(&paths, "assurance-review@demo", "review");
        let judge = || {
            queue::reserve_for_run(&paths, "demo", &review.id, "assurance-review@demo", 9)
                .map(|run| run.is_some())
        };

        // A start that failed built nothing, with or without its record.
        let failed = reserve(&paths, &build.id);
        queue::release_launch(&paths, "demo", &build.id, &failed.id).unwrap();
        assert_eq!(known(), Ok(None));
        fs::remove_file(file(&failed)).unwrap();
        assert_eq!(known(), Ok(None));

        let first = reserve(&paths, &build.id);
        queue::complete_item(&paths, "demo", &build.id, None, Some("delivery-build")).unwrap();
        assert_eq!(known(), by(&first));
        let intact = fs::read_to_string(file(&first)).unwrap();
        fs::remove_file(file(&first)).unwrap();
        lost(&first);
        assert!(judge().is_err());
        assert_eq!(builder(&paths, "demo", "t-2"), Ok(None));
        // Not even the folder is left.
        fs::rename(runs_dir(&paths, "demo"), paths.home.join("away")).unwrap();
        lost(&first);
        fs::rename(paths.home.join("away"), runs_dir(&paths, "demo")).unwrap();
        // The archive says it as well as the queue.
        assert_eq!(queue::archive_closed(&paths, "demo", -1).unwrap(), 1);
        lost(&first);
        // A record that is there, but not of this build, is no record of it.
        fs::write(file(&first), intact.replace("\"t-1\"", "\"t-2\"")).unwrap();
        lost(&first);

        // An older build says nothing about a later one that is missing; the
        // other way round, the later one is known to be the latest.
        let mut older: Run = serde_json::from_str(&intact).unwrap();
        older.started_at = "2026-01-01T00:00:00Z".to_string();
        save(&paths, "demo", &older).unwrap();
        let rework = item(&paths, "delivery-build", "build");
        let second = reserve(&paths, &rework.id);
        assert_eq!(known(), by(&second));
        let latest = fs::read_to_string(file(&second)).unwrap();
        fs::remove_file(file(&second)).unwrap();
        lost(&second);
        let mut later: Run = serde_json::from_str(&latest).unwrap();
        later.started_at = "2999-01-01T00:00:00Z".to_string();
        save(&paths, "demo", &later).unwrap();
        fs::remove_file(file(&first)).unwrap();
        assert_eq!(known(), by(&second));
        assert!(judge().unwrap());
    }

    /// The factory gave a start back, and could not write that on its record.
    #[test]
    fn a_released_start_is_no_build_while_its_record_does_not_say_so() {
        for (withdrawn, archived) in [(false, false), (true, false), (true, true)] {
            let paths = fixture("released-builder");
            let known = || builder(&paths, "demo", "t-1");
            let build = item(&paths, "delivery-build", "build");
            let first = reserve(&paths, &build.id);
            queue::complete_item(&paths, "demo", &build.id, None, Some("delivery-build")).unwrap();
            let by_first = Ok(Some(("claude-code".to_string(), first.id.clone())));
            let rework = item(&paths, "delivery-build", "build");
            let failed = reserve(&paths, &rework.id);
            let mut open = load(&paths, "demo", &failed.id).unwrap();
            open.started_at = "2999-01-01T00:00:00Z".to_string();
            queue::release_launch(&paths, "demo", &rework.id, &failed.id).unwrap();
            save(&paths, "demo", &open).unwrap();
            assert_eq!(known(), by_first);
            // Nor does it hide an earlier build whose record is missing.
            let file = run_path(&paths, "demo", &first.id).unwrap();
            let intact = fs::read(&file).unwrap();
            fs::remove_file(&file).unwrap();
            let why = known().unwrap_err();
            assert!(
                why.contains(&format!("run {} is missing", first.id)),
                "{why}"
            );
            fs::write(&file, intact).unwrap();

            if withdrawn {
                let gone =
                    queue::withdraw_stale_for_ticket(&paths, "demo", "t-1", None, None, "obsolete")
                        .unwrap();
                assert_eq!(gone, std::slice::from_ref(&rework.id));
            }
            if archived {
                queue::archive_closed(&paths, "demo", -1).unwrap();
            }
            let closed = queue::close_orphan_runs(&paths, "demo").unwrap();
            assert_eq!(closed, std::slice::from_ref(&failed.id));
            let record = load(&paths, "demo", &failed.id).unwrap();
            assert_eq!(record.outcome.as_deref(), Some("launch-failed"));
            assert_eq!(attempts(&paths, "demo", "t-1", "build", 0), 1);
            assert_eq!(known(), by_first);
            // An older version closed it with another word.
            for word in ["done", "stalled"] {
                let mut record = record.clone();
                record.outcome = Some(word.to_string());
                save(&paths, "demo", &record).unwrap();
                assert_eq!(known(), by_first);
            }
        }
    }

    /// A session that was lost before it showed any life may never have
    /// started. Whoever built before it may then be the author.
    #[test]
    fn a_build_that_may_not_have_started_is_not_taken_for_the_builder() {
        let known = |paths: &FactoryPaths| builder(paths, "demo", "t-1");
        for how in ["stalled", "handoff"] {
            let paths = fixture("unsure-builder");
            let change = |id: &str, change: &dyn Fn(&mut Run)| {
                let mut record = load(&paths, "demo", id).unwrap();
                change(&mut record);
                save(&paths, "demo", &record).unwrap();
            };
            let by = |harness: &str, run: &Run| Ok(Some((harness.to_string(), run.id.clone())));
            let build = item(&paths, "delivery-build", "build");
            let first = reserve(&paths, &build.id);
            queue::complete_item(&paths, "demo", &build.id, None, Some("delivery-build")).unwrap();
            let rework = item(&paths, "delivery-build", "build");
            let lost = reserve(&paths, &rework.id);
            if how == "stalled" {
                take_back(&paths, &lost);
            } else {
                let seat = "delivery-build@demo";
                queue::handoff_item(&paths, "demo", &rework.id, seat, None, Some("operator"))
                    .unwrap();
            }
            change(&lost.id, &|run| {
                run.started_at = "2999-01-01T00:00:00Z".to_string();
                run.heartbeat_at = run.started_at.clone();
            });
            assert_eq!(
                load(&paths, "demo", &lost.id).unwrap().outcome.as_deref(),
                Some(how)
            );
            // Either way the same harness built the code.
            assert_eq!(known(&paths), by("claude-code", &lost));
            change(&first.id, &|run| run.runtime = Some("codex".to_string()));
            let unsure = || {
                let why = known(&paths).unwrap_err();
                let expected = format!(
                    "the record of run {} does not show that its session started",
                    lost.id
                );
                assert!(why.contains(&expected), "{why}");
            };
            unsure();
            change(&lost.id, &|run| {
                run.startup = Some("failed: tmux session exited during startup".to_string())
            });
            unsure();
            // The run before it is needed now, so its record is missed too.
            let file = run_path(&paths, "demo", &first.id).unwrap();
            let intact = fs::read(&file).unwrap();
            fs::remove_file(&file).unwrap();
            let why = known(&paths).unwrap_err();
            assert!(why.contains(&first.id) && why.contains("missing"), "{why}");
            fs::write(&file, intact).unwrap();
            // A session that came up, or an agent that renewed its run, ran.
            for startup in ["ready", "unconfirmed"] {
                change(&lost.id, &|run| run.startup = Some(startup.to_string()));
                assert_eq!(known(&paths), by("claude-code", &lost));
            }
            change(&lost.id, &|run| {
                run.startup = None;
                run.heartbeat_at = "2999-01-01T00:05:00Z".to_string();
            });
            assert_eq!(known(&paths), by("claude-code", &lost));
        }
    }

    /// The queue decides whether a start failed: the record alone may be stale.
    #[test]
    fn a_failed_start_counts_only_when_the_queue_shows_it() {
        let paths = fixture("stale-builder");
        let known = || builder(&paths, "demo", "t-1");
        let file = |run: &Run| run_path(&paths, "demo", &run.id).unwrap();
        let by = |run: &Run| Ok(Some(("claude-code".to_string(), run.id.clone())));
        let review = item(&paths, "assurance-review@demo", "review");
        let judge = || {
            queue::reserve_for_run(&paths, "demo", &review.id, "assurance-review@demo", 9)
                .map(|run| run.is_some())
        };
        let stale = |run: &Run| {
            let mut record = load(&paths, "demo", &run.id).unwrap();
            record.outcome = Some("launch-failed".to_string());
            save(&paths, "demo", &record).unwrap();
        };
        let refused = |run: &Run| {
            let why = known().unwrap_err();
            let expected = format!("the record of run {} says it did not start", run.id);
            assert!(why.contains(&expected), "{why}");
        };

        // The factory died between writing the record and saving the claim: the
        // record is no build, and the next claim gets the same id.
        let build = item(&paths, "delivery-build", "build");
        let before = fs::read(paths.queue_file("demo")).unwrap();
        let orphan = reserve(&paths, &build.id);
        fs::write(paths.queue_file("demo"), before).unwrap();
        queue::close_orphan_runs(&paths, "demo").unwrap();
        assert_eq!(known(), Ok(None));
        let left = fs::read(file(&orphan)).unwrap();
        let first = reserve(&paths, &build.id);
        assert_eq!(first.id, orphan.id);
        // A note a caller chose is no release by the factory.
        let note = queue::did_not_start(&first.id);
        queue::complete_item(
            &paths,
            "demo",
            &build.id,
            Some(&note),
            Some("delivery-build"),
        )
        .unwrap();
        assert_eq!(known(), by(&first));
        let intact = fs::read(file(&first)).unwrap();
        fs::write(file(&first), left).unwrap();
        refused(&first);
        assert!(judge().is_err());
        assert_eq!(queue::archive_closed(&paths, "demo", -1).unwrap(), 1);
        refused(&first);
        fs::write(file(&first), &intact).unwrap();
        assert_eq!(known(), by(&first));

        // A start that did fail is no build, whatever is left of its record.
        let rework = item(&paths, "delivery-build", "build");
        let failed = reserve(&paths, &rework.id);
        queue::release_launch(&paths, "demo", &rework.id, &failed.id).unwrap();
        assert_eq!(known(), by(&first));
        fs::write(file(&failed), "{").unwrap();
        assert_eq!(known(), by(&first));
        let second = reserve(&paths, &rework.id);
        assert_eq!(known(), by(&second));
        // Nor does an unreadable record from before the latest build matter.
        let mut later = load(&paths, "demo", &second.id).unwrap();
        later.started_at = "2999-01-01T00:00:00Z".to_string();
        save(&paths, "demo", &later).unwrap();
        fs::write(file(&first), "{").unwrap();
        assert_eq!(known(), by(&second));
        // It does when it may be the latest.
        fs::write(file(&second), "{").unwrap();
        let why = known().unwrap_err();
        assert!(why.contains("cannot be read"), "{why}");
        // A stale older record beside a later build says nothing either.
        fs::write(file(&first), &intact).unwrap();
        stale(&first);
        save(&paths, "demo", &later).unwrap();
        assert_eq!(known(), by(&second));
        stale(&second);
        refused(&second);
        save(&paths, "demo", &later).unwrap();
        assert!(judge().unwrap());
    }
}
