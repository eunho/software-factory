//! Run records: one file per claim of a queue item.
//!
//! A run is the factory's own account of an attempt: who claimed which item,
//! at which branch head, when it last showed life, and how it ended. The
//! queue item names its current run (`QueueItem::run`); that name is the
//! fencing token, so a run the watchdog took back cannot close the item that
//! a newer run now holds. Attempt caps count runs, not the `attempts` map an
//! agent writes into `status.json`.

use crate::queue::QueueItem;
use crate::state::FactoryPaths;
use crate::tickets;
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use anyhow::{bail, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub item: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// The claimant (canonical seat address).
    pub seat: String,
    /// The seat's runtime when the run started: the model family that did
    /// the work, whatever the seat is configured with later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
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

/// Record the start of the run a claim just created (`item.run`).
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
    let runtime = crate::state::load_instance(paths, instance)
        .ok()
        .and_then(|state| state.seats.into_iter().find(|known| known.address == seat))
        .map(|known| known.runtime);
    let run = Run {
        id,
        item: item.id.clone(),
        ticket: item.ticket.clone(),
        phase: item.phase.clone(),
        seat,
        runtime,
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
        .filter(|run| {
            run.ticket.as_deref() == Some(ticket)
                && run.phase.as_deref() == Some(phase)
                && run.answers_seen >= answers_recorded
                && run.outcome.as_deref() != Some("launch-failed")
        })
        .count() as u32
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
