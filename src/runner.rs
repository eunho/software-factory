//! Per-run execution: the dispatcher starts one fresh session per queue item
//! for seats whose spec says `execution: per-run`.
//!
//! The dispatcher reserves the item for one new run under the queue lock
//! (the run record names the session, which is unique to the run), then
//! starts the harness in that tmux session with `FACTORY_RUN` set. Two
//! dispatchers cannot start the same item: only one reservation succeeds.
//! A run process can close only the item its run holds; the watchdog fences
//! a silent run by stopping its session. The session of a run that ended is
//! stopped once on the next tick; a retry has a different session name, so
//! that cleanup never reaches it.

use crate::agent;
use crate::limits;
use crate::questions::{step, Why};
use crate::queue::{self, QueueStatus};
use crate::runs::{self, Next};
use crate::state::{FactoryPaths, InstanceState};
use crate::supervise;
use crate::util::{sanitize_id, FileLock};
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Default, serde::Serialize)]
pub struct Launches {
    pub started: Vec<String>,
    pub stopped: Vec<String>,
    pub errors: Vec<String>,
    /// Threads that see each new session past its first-run dialogs.
    #[serde(skip)]
    pub watchers: Vec<std::thread::JoinHandle<()>>,
}

/// The tmux session of one run. Named by the run id, so every attempt of an
/// item gets its own session.
pub fn run_session_name(instance: &str, run: &str) -> String {
    sanitize_id(&format!("factory-{instance}-run-{run}"))
}

/// Close a ticket for good because a person said so, and stop the agent on it.
pub fn cancel(paths: &FactoryPaths, instance: &str, reference: &str) -> anyhow::Result<()> {
    // From here on nothing new can be claimed for the ticket.
    let ticket = crate::tickets::set_ticket_state(
        paths,
        instance,
        reference,
        "wontfix",
        Some("cancelled by a person"),
    )?;
    let own = |item: &&queue::QueueItem| item.ticket.as_deref() == Some(ticket.id.as_str());
    let items = queue::load_all_items(paths, instance)?;
    for item in items.iter().filter(own) {
        let Some(run_id) = item
            .run
            .as_deref()
            .filter(|_| item.status == QueueStatus::Claimed)
        else {
            continue;
        };
        queue::take_back(
            paths,
            instance,
            &item.id,
            run_id,
            "cancelled",
            u32::MAX,
            None,
        )?;
    }
    queue::withdraw_stale_for_ticket(paths, instance, &ticket.id, None, None, "cancelled")?;
    for item in items
        .iter()
        .filter(own)
        .filter(|item| item.status == QueueStatus::Blocked)
    {
        queue::unblock(paths, instance, &item.id, "cancelled", None)?;
    }
    queue::withdraw_stale_for_ticket(paths, instance, &ticket.id, None, None, "cancelled")?;
    queue::resolve_human_items_for_ticket(
        paths,
        instance,
        &ticket.id,
        "the ticket was cancelled",
        "factory",
    )?;
    // A seat's own session serves other tickets too: it only lost its claim.
    // A per-run session is this ticket's alone.
    for run in runs::list(paths, instance).into_iter().filter(|run| {
        run.per_run && !run.session_closed && run.ticket.as_deref() == Some(ticket.id.as_str())
    }) {
        if let Some(session) = &run.session {
            supervise::kill_session(session)?;
        }
        runs::update(paths, instance, &run.id, |run| run.session_closed = true)?;
    }
    Ok(())
}

/// Start each `on-demand` seat that has work and no session: the lead when a
/// question is open, any other when an item waits for it. Once per newest
/// item, so a session that ends is not started again for the same work. While
/// its harness is paused at a usage limit, nothing is started or typed; what was
/// held back is made good once afterwards, for the same item too.
fn start_on_demand(paths: &FactoryPaths, state: &InstanceState, report: &mut Launches) {
    let instance = state.name.as_str();
    for seat in state.seats.iter().filter(|seat| seat.launch.is_some()) {
        let Ok(items) = queue::load_all_items(paths, instance) else {
            return;
        };
        let newest = items.iter().rev().find(|item| {
            item.status == QueueStatus::Queued
                && (item.destination == seat.address
                    || seat.role == "lead"
                        && item.destination.starts_with("human@")
                        && item.merge.is_none())
        });
        let live = supervise::tmux_has_session(&seat.session);
        let to_tell = limits::is_to_tell(paths, seat);
        let due = newest
            .is_some_and(|newest| !live && seat.started_for.as_deref() != Some(newest.id.as_str()));
        if !to_tell && !due {
            continue;
        }
        let Some(newest) = newest.filter(|_| !live) else {
            let go_on = || -> anyhow::Result<()> {
                if limits::hold_back(paths, seat)?.is_some() {
                    return Ok(());
                }
                limits::told(paths, seat)?;
                if newest.is_some() {
                    supervise::tmux_send(&seat.session, supervise::GO_ON)?;
                }
                Ok(())
            };
            if let Err(error) = go_on() {
                report.errors.push(format!("{}: {error:#}", seat.address));
            }
            continue;
        };
        // It asks about a pause itself, once it knows the harness.
        match supervise::start_seat(paths, instance, &seat.address, &newest.id, to_tell) {
            Ok(Some(watcher)) => {
                report.watchers.push(watcher);
                report.started.push(seat.session.clone());
            }
            Ok(None) => {}
            Err(error) => report.errors.push(format!("{}: {error:#}", seat.address)),
        }
    }
}

/// Start sessions for queued items of per-run seats, up to each seat's
/// capacity, and stop sessions whose run has ended.
pub fn dispatch(paths: &FactoryPaths, state: &InstanceState) -> Launches {
    let mut report = Launches::default();
    if state.paused || matches!(state.status.as_str(), "stopping" | "stopped") {
        return report;
    }
    // The factory is about to replace itself.
    let held = crate::update::holding(paths);
    if !held && supervise::tmux_available() {
        start_on_demand(paths, state, &mut report);
    }
    if !state.seats.iter().any(|seat| seat.run_template.is_some()) {
        return report;
    }
    let instance = state.name.as_str();
    if supervise::tmux_available() {
        for run in runs::list(paths, instance)
            .into_iter()
            .filter(|run| run.per_run && !run.is_open() && !run.session_closed)
        {
            if let Some(session) = &run.session {
                match supervise::kill_session(session) {
                    Ok(true) => report.stopped.push(session.clone()),
                    Ok(false) => {}
                    Err(error) => report.errors.push(format!("{}: {error:#}", run.id)),
                }
                // A session that is still there is stopped again next tick.
                if supervise::tmux_has_session(session) {
                    report
                        .errors
                        .push(format!("{}: session {session} did not stop", run.id));
                    continue;
                }
            }
            if let Err(error) =
                runs::update(paths, instance, &run.id, |run| run.session_closed = true)
            {
                report.errors.push(format!("{}: {error}", run.id));
            }
        }
    } else {
        report.errors.push(format!(
            "{instance}: tmux is not available; per-run seats cannot start"
        ));
        return report;
    }
    if held {
        return report;
    }
    let items = match queue::load_all_items(paths, instance) {
        Ok(items) => items,
        Err(error) => {
            report.errors.push(format!("{instance}: {error}"));
            return report;
        }
    };
    // Repositories whose evidence could not be read: asked once per tick.
    let mut unreadable: HashSet<String> = HashSet::new();
    for seat in &state.seats {
        let Some(template) = &seat.run_template else {
            continue;
        };
        let mut busy = items
            .iter()
            .filter(|item| {
                item.status == QueueStatus::Claimed
                    && item.claimed_by.as_deref() == Some(seat.address.as_str())
            })
            .count() as u32;
        for item in items
            .iter()
            .filter(|item| item.status == QueueStatus::Queued && item.destination == seat.address)
        {
            let earlier = item_runs(paths, instance, &item.id);
            // Its last run ended, but that is not on record yet: recovery
            // writes it first, so the start counts.
            if earlier.last().is_some_and(runs::Run::is_open) {
                continue;
            }
            // The limit may have been reached where nobody could ask.
            let spent = item.ticket.is_some() && launch_failures(&earlier) >= MAX_LAUNCH_FAILURES;
            if !spent && launch_backoff(&earlier) {
                continue;
            }
            // An error here comes up again at the launch, which deals with it.
            let next = runs::next_step(paths, instance, item, seat).ok();
            let ask = match next.filter(|_| !spent) {
                // Not an error: it starts by itself once the wait is over.
                Some(Next::Paused(_) | Next::After(_)) => continue,
                Some(Next::Ask(why)) => Some(why),
                Some(Next::Start(_)) | None => None,
            };
            // `reserve_for_run` decides; this only spares the git reads. A
            // question needs no free place.
            if ask.is_none() && busy >= template.capacity {
                continue;
            }
            // The ticket lock is held from the decision to the reservation.
            let _ticket = match admitted(paths, instance, item, &mut unreadable) {
                Ok(Some(lock)) => lock,
                Ok(None) => continue,
                Err(error) => {
                    report.errors.push(format!("{}: {error}", item.id));
                    continue;
                }
            };
            if let Some(why) = ask {
                drop(_ticket);
                report
                    .errors
                    .extend(ask_about_errors(paths, instance, item, why));
                continue;
            }
            if spent {
                drop(_ticket);
                report
                    .errors
                    .extend(hold_if_unstartable(paths, instance, item));
                continue;
            }
            match launch(paths, state, seat, template, item) {
                Ok(Some((session, watcher))) => {
                    busy += 1;
                    report.watchers.push(watcher);
                    report.started.push(session);
                }
                // Taken by another dispatcher, the seat is full, or its harness
                // was paused just now.
                Ok(None) => {}
                Err(error) => {
                    drop(_ticket);
                    report.errors.push(format!("{}: {error}", item.id));
                    report
                        .errors
                        .extend(hold_if_unstartable(paths, instance, item));
                    report
                        .errors
                        .extend(hold_if_unjudgeable(paths, instance, item));
                }
            }
        }
    }
    report
}

/// `Some`: the item may start, under the returned ticket lock (none for
/// triage, and for work that is not a ticket's phase). `None`: its decision no
/// longer holds; the next advance withdraws or replaces it.
fn admitted(
    paths: &FactoryPaths,
    instance: &str,
    item: &queue::QueueItem,
    unreadable: &mut HashSet<String>,
) -> anyhow::Result<Option<Option<FileLock>>> {
    let Some(ticket) = item
        .ticket
        .as_deref()
        .filter(|_| crate::sdlc::needs_admission(item))
    else {
        return Ok(Some(None));
    };
    let triage = crate::sdlc::routed_triage(item);
    let repo = crate::tickets::load_ticket(paths, instance, ticket)?.repo;
    let known = unreadable.contains(&repo);
    if known || !crate::branch::readable(Path::new(&repo)) {
        unreadable.insert(repo.clone());
        // Triage needs no proof from the branch.
        if triage {
            return Ok(Some(None));
        }
        if known {
            return Ok(None);
        }
        anyhow::bail!("could not read {repo}; nothing starts from it this tick");
    }
    let lock = crate::tickets::lock_ticket(paths, instance, ticket)?;
    // Triage starts without the lock, which its checkout update may outlast.
    Ok(crate::sdlc::not_admitted(paths, instance, item)?
        .is_none()
        .then_some((!triage).then_some(lock)))
}

/// Seconds to wait before starting an item again after its session failed
/// to start, doubling per failure up to ten minutes.
const LAUNCH_BACKOFF_SECONDS: i64 = 15;

/// Consecutive failed starts of a ticket's item before a person is asked.
const MAX_LAUNCH_FAILURES: u32 = 6;

/// Ask a person once an item's sessions failed to start too often in a row.
/// An answer or a new status clears the hold. Returns what went wrong.
pub(crate) fn hold_if_unstartable(
    paths: &FactoryPaths,
    instance: &str,
    item: &queue::QueueItem,
) -> Option<String> {
    let failures = launch_failures(&item_runs(paths, instance, &item.id));
    let ticket = item
        .ticket
        .as_deref()
        .filter(|_| failures >= MAX_LAUNCH_FAILURES)?;
    crate::sdlc::escalate_ticket(
        paths,
        instance,
        ticket,
        Why::NotStarted {
            step: step(item.phase.as_deref().unwrap_or_default()),
            starts: failures,
        },
        &runs::with_tried(
            format!("the seat's session failed to start {failures} times in a row; check that its agent (`claude` or `codex`) starts on this machine, and see `factory ps`"),
            runs::tried_for(paths, instance, item, None),
        ),
    )
    .err()
    .map(|error| format!("{ticket}: {error}"))
}

/// Ask a person because of errors that ended the item's sessions. A ticket is
/// held, so that the router does not queue the step again beside the question;
/// other work goes to the person itself, also when it names an issue elsewhere.
fn ask_about_errors(
    paths: &FactoryPaths,
    instance: &str,
    item: &queue::QueueItem,
    why: Why,
) -> Option<String> {
    let own = |ticket: &&str| !crate::tickets::is_external(paths, instance, ticket);
    let asked = match item.ticket.as_deref().filter(own) {
        Some(ticket) => {
            let reason = why.sentence(Some(ticket));
            crate::sdlc::escalate_ticket(paths, instance, ticket, why, &reason).map(|_| ())
        }
        None => queue::ask_instead(paths, instance, &item.id, why).map(|_| ()),
    };
    let about = item.ticket.as_deref().unwrap_or(&item.id);
    asked.err().map(|error| format!("{about}: {error}"))
}

/// Ask a person when no harness of the seat may judge the code. The router asks
/// before it queues a judge; an item somebody filed by hand never met it.
fn hold_if_unjudgeable(
    paths: &FactoryPaths,
    instance: &str,
    item: &queue::QueueItem,
) -> Option<String> {
    let (ticket, phase) = (item.ticket.as_deref()?, item.phase.as_deref()?);
    let state = crate::state::load_instance(paths, instance).ok()?;
    let seat = state
        .seats
        .iter()
        .find(|seat| seat.address == item.destination)?;
    let reason = runs::no_judge(paths, instance, seat, ticket, phase)?;
    crate::sdlc::escalate_ticket(paths, instance, ticket, Why::Other, &reason)
        .err()
        .map(|error| format!("{ticket}: {error}"))
}

fn item_runs(paths: &FactoryPaths, instance: &str, item: &str) -> Vec<runs::Run> {
    runs::list(paths, instance)
        .into_iter()
        .filter(|run| run.item == item)
        .collect()
}

fn launch_failures(runs: &[runs::Run]) -> u32 {
    runs.iter()
        .rev()
        .take_while(|run| run.outcome.as_deref() == Some("launch-failed"))
        .count() as u32
}

/// Whether an item with these `earlier` runs still waits after a failed start.
fn launch_backoff(earlier: &[runs::Run]) -> bool {
    let streak = launch_failures(earlier);
    if streak == 0 {
        return false;
    }
    let Some(ended) = earlier
        .last()
        .and_then(|run| run.ended_at.as_deref())
        .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
    else {
        return false;
    };
    let wait = (LAUNCH_BACKOFF_SECONDS << (streak - 1).min(6)).min(600);
    (chrono::Utc::now() - ended.with_timezone(&chrono::Utc)).num_seconds() < wait
}

fn launch(
    paths: &FactoryPaths,
    state: &InstanceState,
    seat: &crate::state::SeatState,
    template: &agent::RunTemplate,
    item: &queue::QueueItem,
) -> anyhow::Result<Option<(String, std::thread::JoinHandle<()>)>> {
    let instance = state.name.as_str();
    // An earlier run's agent that has not stopped yet may still push,
    // whichever item it had.
    if let Some(run) = runs::still_running(paths, instance, item) {
        anyhow::bail!("waiting for the session of {run} to stop");
    }
    // Before the reservation, so the prompt names the packet as written and
    // no lock is held while the checkout updates.
    if crate::checkout::starts_triage(item) {
        crate::checkout::before_triage(paths, instance, item);
    }
    crate::sdlc::refresh_attempts(paths, instance, item);
    // `down` holds this lock from start to end: a session is either started
    // before it looks for sessions, or refused.
    let Ok(_lifecycle) = crate::state::lock_lifecycle(paths, instance) else {
        return Ok(None);
    };
    let Some((claimed, run)) =
        queue::reserve_for_run(paths, instance, &item.id, &seat.address, template.capacity)?
    else {
        return Ok(None);
    };
    let session = run.session.clone().unwrap_or_default();
    // The session name is unique to this run; one left over from a crash
    // of this same run is stale.
    if supervise::tmux_has_session(&session) {
        let _ = supervise::kill_session(&session);
    }
    let packet = agent::packet_of(&claimed);
    let started = agent::run_command(&run, template.yolo, instance, &packet, &seat.startup_path)
        .and_then(|command| supervise::isolated_command(paths, &command))
        .and_then(|command| {
            let cwd = Path::new(&state.cwd).join(&seat.cwd);
            supervise::tmux_new_session(&session, &cwd, &command)
        });
    if let Err(error) = started {
        // Give the item back without counting an attempt; the next tick
        // tries again after a backoff.
        let _ = queue::release_launch(paths, instance, &claimed.id, &run.id);
        return Err(error);
    }
    let _ = crate::state::emit_event(
        paths,
        crate::state::NewEvent {
            event: "run-started",
            instance: Some(instance),
            seat: Some(&seat.address),
            ticket: claimed.ticket.as_deref(),
            queue_item: Some(&claimed.id),
            detail: Some(if runs::is_retry(paths, instance, &claimed) {
                "retry"
            } else {
                "first"
            }),
            message: &format!(
                "{} run {} started in {session} on {}{}",
                claimed.id,
                run.id,
                run.runtime.as_deref().unwrap_or("an unknown harness"),
                run.fallback
                    .as_ref()
                    .map(|why| format!(" (fallback: {why})"))
                    .unwrap_or_default()
            ),
        },
    );
    let watcher = supervise::clear_startup_dialogs_async(
        paths.clone(),
        instance.to_string(),
        run.id.clone(),
        session.clone(),
    );
    Ok(Some((session, watcher)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_end_breaks_a_row_of_failed_starts() {
        let run = |outcome: &str| runs::Run {
            outcome: Some(outcome.to_string()),
            ..runs::Run::default()
        };
        for end in ["session-error", "usage-limit", "stalled"] {
            let row = [run("launch-failed"), run(end), run("launch-failed")];
            assert_eq!(launch_failures(&row), 1, "{end}");
            assert!(!launch_backoff(&row[..2]), "{end}");
        }
    }
}
