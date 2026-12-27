//! Run records: one file per claim of a queue item.
//!
//! A run is the factory's own account of an attempt: who claimed which item,
//! at which branch head, when it last showed life, and how it ended. The
//! queue item names its current run (`QueueItem::run`); that name is the
//! fencing token, so a run the watchdog took back cannot close the item that
//! a newer run now holds. Attempt caps count runs, not the `attempts` map an
//! agent writes into `status.json`.

use crate::queue::QueueItem;
use crate::state::{FactoryPaths, SeatState};
use crate::tickets;
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use anyhow::{bail, Result};
use chrono::{DateTime, Utc};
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
    /// The tmux session doing the work: the seat's own session, or a per-run
    /// session the dispatcher started for this run alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default)]
    pub per_run: bool,
    pub started_at: String,
    pub heartbeat_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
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
    let claims = item
        .history
        .iter()
        .filter(|event| event.to == "claimed")
        .count();
    format!("{}-r{}", item.id, claims + 1)
}

pub fn load(paths: &FactoryPaths, instance: &str, id: &str) -> Result<Run> {
    read_json(&run_path(paths, instance, id)?)
}

pub fn save(paths: &FactoryPaths, instance: &str, run: &Run) -> Result<()> {
    write_json(&run_path(paths, instance, &run.id)?, run)
}

pub fn list(paths: &FactoryPaths, instance: &str) -> Vec<Run> {
    let mut runs: Vec<Run> = fs::read_dir(runs_dir(paths, instance))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| read_json::<Run>(&entry.path()).ok())
        .collect();
    let claim_number = |run: &Run| {
        run.id
            .rsplit_once("-r")
            .and_then(|(_, n)| n.parse::<u32>().ok())
            .unwrap_or(0)
    };
    runs.sort_by(|left, right| {
        (&left.started_at, &left.item, claim_number(left)).cmp(&(
            &right.started_at,
            &right.item,
            claim_number(right),
        ))
    });
    runs
}

/// Whether the run of `item` is a retry: a takeover, or a phase that already
/// ran since the latest answer. It may use a stronger model.
pub(crate) fn is_retry(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> bool {
    if item.retries > 0 {
        return true;
    }
    let (Some(ticket), Some(phase)) = (item.ticket.as_deref(), item.phase.as_deref()) else {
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

/// Harness, model, and effort of the run that `item` starts on `seat`. A
/// claim by hand on a per-run seat started no session of the factory's, so
/// only the harness is known.
fn started_with(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    seat: &SeatState,
    per_run: bool,
) -> [Option<String>; 3] {
    let (runtime, model, effort) = match (&seat.run_template, per_run) {
        (Some(template), true) => {
            let retry = is_retry(paths, instance, item);
            let or_main = |retried: &Option<String>, main: &Option<String>| {
                retried.clone().filter(|_| retry).or_else(|| main.clone())
            };
            (
                &template.runtime,
                or_main(&template.retry_model, &template.model),
                or_main(&template.retry_effort, &template.effort),
            )
        }
        (Some(_), false) => (&seat.runtime, None, None),
        (None, _) => (&seat.runtime, seat.model.clone(), seat.effort.clone()),
    };
    [Some(runtime.clone()), model, effort].map(|value| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    })
}

/// Record the start of the run a claim just created (`item.run`). Called under
/// the queue lock, as is every change of the seat's settings: what is recorded
/// here is what the session is started with.
pub fn begin(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    session: Option<String>,
) -> Result<Run> {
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
    let [runtime, model, effort] = known
        .map(|known| started_with(paths, instance, item, &known, per_run))
        .unwrap_or_default();
    let run = Run {
        id,
        item: item.id.clone(),
        ticket: item.ticket.clone(),
        phase: item.phase.clone(),
        seat,
        runtime,
        model,
        effort,
        session,
        per_run,
        started_at: now.clone(),
        heartbeat_at: now,
        ended_at: None,
        outcome: None,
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
    Ok(run)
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
/// `stalled`). The branch head at the end is recorded for scope checks.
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
    run.end_result = result;
    if let Some(ticket) = run.ticket.as_deref() {
        if let Ok(ticket) = tickets::load_ticket(paths, instance, ticket) {
            run.end_sha = crate::sdlc::ticket_head(paths, instance, &ticket);
        }
    }
    save(paths, instance, &run)
}

/// Supervised starts of `phase` for `ticket` since the latest answer. A run
/// whose session never started is not an attempt.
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
    run.ticket.as_deref() == Some(ticket)
        && run.phase.as_deref() == Some(phase)
        && run.answers_seen >= answers_recorded
        && run.outcome.as_deref() != Some("launch-failed")
}

/// The session of an ended run of the ticket that is still there. Its agent
/// can still push, so no other run of the ticket starts beside it.
pub fn still_running(paths: &FactoryPaths, instance: &str, ticket: &str) -> Option<String> {
    list(paths, instance)
        .into_iter()
        .filter(|run| {
            run.ticket.as_deref() == Some(ticket)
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
    fn fixture(tag: &str) -> FactoryPaths {
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-runs-{tag}-{}-{}",
            std::process::id(),
            now_iso().replace(':', "-")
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
    fn setup(run: &Run) -> [Option<&str>; 3] {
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
            setup(&first),
            [Some("claude-code"), Some("new"), Some("medium")]
        );
        assert_eq!(
            setup(&load(&paths, "demo", &first.id).unwrap()),
            setup(&first)
        );
        // Another try uses the retry values.
        queue::take_back(&paths, "demo", &build.id, &first.id, "gone", 9, None).unwrap();
        let second = reserve(&paths, &build.id);
        assert_eq!(
            setup(&second),
            [Some("claude-code"), Some("large"), Some("high")]
        );
        queue::take_back(&paths, "demo", &build.id, &second.id, "gone", 9, None).unwrap();
        // What is left to the harness is not recorded.
        template(&paths, |template| {
            template.retry_model = None;
            template.model = Some(" ".to_string());
        });
        assert_eq!(
            setup(&reserve(&paths, &build.id)),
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
            setup(&claim("assurance-review", "review")),
            [Some("codex"), Some("seat-model"), Some("low")]
        );
        assert_eq!(
            setup(&claim("delivery-build", "build")),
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
        assert_eq!(setup(&run), [Some("codex"), None, None]);
        let seat: SeatState = serde_json::from_value(json!({
            "address": "a-b@demo", "pod": "a", "member": "b", "role": "b", "cwd": ".",
            "runtime": "codex", "session": "s", "startup_path": "s.md", "status": "running",
            "run_template": {"runtime": "codex", "yolo": true, "capacity": 1},
        }))
        .unwrap();
        assert!(seat.effort.is_none());
    }
}
