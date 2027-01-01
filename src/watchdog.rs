//! Custody recovery, run by the dispatcher on every tick.
//!
//! A claimed item whose run went silent (no heartbeat for `stale_minutes`)
//! or whose session died is taken back: under the queue lock the run ends
//! as `stalled` and the item is queued again for a takeover (a heartbeat
//! that landed since the sweep looked keeps the run), then a per-run
//! session is killed. The run id is the fencing token, so the old process
//! can no longer close the item. Once `max_attempts` runs are used the item
//! goes to a person. A per-run session gets `STARTUP_GRACE_SECONDS` to
//! appear before its absence counts.
//!
//! A per-run session that stopped at a usage limit (`limits`) is no silent run:
//! its harness is paused, and its item is queued again without counting a try.
//! One whose session ended with another error (`errors`) is queued again too;
//! `runs::next_step` says what comes next.
//!
//! A ticket with no open item that stays `in-progress` without a new status
//! for `stale_minutes` (a seat closed its item without pushing a status)
//! goes to a person as well.

use crate::limits::{self, End};
use crate::questions::Why;
use crate::queue::{self, QueueItem, QueueStatus};
use crate::runs;
use crate::sdlc::{self, Limits};
use crate::state::{FactoryPaths, InstanceState, SeatState};
use crate::supervise;
use crate::tickets;
use anyhow::Result;
use chrono::{DateTime, Utc};

pub(crate) fn limits_for(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> Limits {
    item.ticket
        .as_deref()
        .and_then(|ticket| tickets::load_ticket(paths, instance, ticket).ok())
        .and_then(|ticket| sdlc::ticket_config(&ticket).ok())
        .map(|config| config.limits)
        .unwrap_or_default()
}

fn parse_time(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

fn minutes_since(time: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Option<i64> {
    time.map(|time| (now - time).num_minutes())
}

/// How long a new per-run session may take to show up in tmux.
pub const STARTUP_GRACE_SECONDS: i64 = 60;

/// Why a claimed item's run should be taken back, if it should. The flag
/// says the reason is a stale lease (re-checked under the queue lock).
fn stall_reason(
    item: &QueueItem,
    run: Option<&runs::Run>,
    state: &InstanceState,
    limits: &Limits,
    tmux: bool,
    now: DateTime<Utc>,
) -> Option<(String, bool)> {
    let session = run.and_then(|run| run.session.clone()).or_else(|| {
        state
            .seats
            .iter()
            .find(|seat| Some(&seat.address) == item.claimed_by.as_ref())
            .map(|seat| seat.session.clone())
    });
    let starting = run.is_some_and(|run| {
        run.per_run
            && parse_time(&run.started_at)
                .is_some_and(|started| (now - started).num_seconds() < STARTUP_GRACE_SECONDS)
    });
    if tmux && !starting {
        if let Some(session) = &session {
            if !supervise::tmux_has_session(session) {
                return Some((format!("session {session} is gone"), false));
            }
        }
    }
    let last_seen = run
        .and_then(runs::Run::last_seen)
        .or_else(|| parse_time(&item.updated_at));
    let idle = minutes_since(last_seen, now)?;
    let stale = limits.stale_minutes.max(1) as i64;
    (idle >= stale).then(|| {
        (
            format!("no heartbeat for {idle} minutes (stale after {stale})"),
            true,
        )
    })
}

#[derive(Debug, Default, serde::Serialize)]
pub struct Sweep {
    pub taken_back: Vec<String>,
    /// Items queued again because their run stopped at a usage limit.
    pub limited: Vec<String>,
    /// Items queued again because their run's session ended with an error.
    pub failed: Vec<String>,
    /// Blocked items queued again because what they waited for is over.
    pub woken: Vec<String>,
    pub escalated: Vec<String>,
    pub errors: Vec<String>,
}

/// One pass over an instance's claimed items and in-progress tickets.
pub fn sweep(paths: &FactoryPaths, state: &InstanceState) -> Result<Sweep> {
    let mut report = Sweep::default();
    if state.paused || state.status == "stopped" {
        return Ok(report);
    }
    let instance = state.name.as_str();
    let tmux = supervise::tmux_available();
    let now = Utc::now();
    if let Err(error) = queue::close_orphan_runs(paths, instance) {
        report
            .errors
            .push(format!("{instance}: closing orphan runs: {error}"));
    }
    for seat in state.seats.iter().filter(|seat| seat.launch.is_some()) {
        if let Some(stop) = limits::stop_of_seat(paths, state, seat) {
            match pause_for_seat(paths, instance, seat, &stop) {
                Ok(released) => report.limited.extend(released),
                Err(error) => report.errors.push(format!("{}: {error:#}", seat.address)),
            }
        }
    }
    let items = queue::load_all_items(paths, instance)?;
    let seats: Vec<String> = state.seats.iter().filter_map(limits::watched_as).collect();
    let open: Vec<&str> = items
        .iter()
        .filter_map(|item| item.run.as_deref())
        .chain(seats.iter().map(String::as_str))
        .collect();
    limits::watch_only(paths, instance, &open);
    for item in items.iter().filter(|item| {
        item.status == QueueStatus::Claimed && !item.destination.starts_with("human@")
    }) {
        let Some(run_id) = item.run.as_deref() else {
            continue;
        };
        let run = runs::load(paths, instance, run_id).ok();
        if let Some(run) = run.as_ref().filter(|run| run.per_run && run.is_open()) {
            // One that closed its item meanwhile is done, whatever its last
            // turn says.
            let open = || runs::load(paths, instance, run_id).is_ok_and(|run| run.is_open());
            let end = limits::end_of_run(paths, state, item, run);
            if let Some(end) = end.filter(|_| open()) {
                if matches!(end, End::TooNew) {
                    // Also when the session is gone: the next round knows why.
                    continue;
                }
                match give_back(paths, instance, item, run, &end, &mut report) {
                    Ok(given) => {
                        // One that closed its item meanwhile is done; the
                        // dispatcher ends its session.
                        if given {
                            if let Some(error) = stop_session(paths, instance, run, tmux) {
                                report.errors.push(format!("{}: {error}", item.id));
                            }
                        }
                        continue;
                    }
                    // Handled as any other silent run, so nothing waits
                    // without end.
                    Err(error) => report.errors.push(format!("{}: {error:#}", item.id)),
                }
            }
        }
        if tmux && run.as_ref().is_some_and(never_started) {
            // The agent never came up, so the phase loses no attempt.
            match queue::release_launch(paths, instance, &item.id, run_id) {
                Ok(true) => {
                    report.errors.push(format!(
                        "{}: the session of {run_id} exited during startup",
                        item.id
                    ));
                    report
                        .errors
                        .extend(crate::runner::hold_if_unstartable(paths, instance, item));
                }
                Ok(false) => {}
                Err(error) => report.errors.push(format!("{}: {error}", item.id)),
            }
            continue;
        }
        let limits = limits_for(paths, instance, item);
        let Some((why, stale)) = stall_reason(item, run.as_ref(), state, &limits, tmux, now) else {
            continue;
        };
        let recheck = stale.then_some(limits.stale_minutes.max(1) as i64);
        match queue::take_back(
            paths,
            instance,
            &item.id,
            run_id,
            &why,
            limits.max_attempts,
            recheck,
        ) {
            Ok(Some(taken)) => {
                // The run no longer holds the item; now stop its session.
                if let Some(run) = run.as_ref().filter(|run| run.per_run) {
                    if let Some(error) = stop_session(paths, instance, run, tmux) {
                        report.errors.push(format!("{}: {error}", item.id));
                    }
                }
                if taken.destination.starts_with("human@") {
                    report.escalated.push(taken.id.clone());
                } else {
                    report.taken_back.push(taken.id.clone());
                }
                let _ = supervise::nudge_item(paths, instance, &taken.destination, &taken.id);
            }
            Ok(None) => {}
            Err(error) => report.errors.push(format!("{}: {error}", item.id)),
        }
    }
    wake_blocked(paths, instance, &items, now, &mut report);
    report.escalated.extend(itemless_stalls(
        paths,
        state,
        &items,
        now,
        &mut report.errors,
    ));
    Ok(report)
}

/// Queue the item of a run again whose session ended this way, and report it.
/// At a usage limit, pause its harness first. Doing it twice changes nothing, so
/// a crash in between only repeats it. `false`: the run closed its item
/// meanwhile, and nothing changed.
fn give_back(
    paths: &FactoryPaths,
    instance: &str,
    item: &QueueItem,
    run: &runs::Run,
    end: &End,
    report: &mut Sweep,
) -> Result<bool> {
    let (given, list) = match end {
        End::TooNew => return Ok(false),
        End::Limit(stop) => {
            limits::pause_for_run(paths, run, stop)?;
            let given = queue::release_limited(paths, instance, &item.id, &run.id)?;
            (given, &mut report.limited)
        }
        End::Error(error) => {
            let given = queue::release_failed(paths, instance, &item.id, &run.id, error)?;
            (given, &mut report.failed)
        }
    };
    if given {
        list.push(item.id.clone());
    }
    Ok(given)
}

/// The same for an on-demand seat: the items it claimed are queued again. Its
/// session stays, since a person may be using it. The stop counts as handled
/// last, so a crash in between repeats this with the same result.
fn pause_for_seat(
    paths: &FactoryPaths,
    instance: &str,
    seat: &SeatState,
    stop: &limits::Stop,
) -> Result<Vec<String>> {
    limits::pause_for_seat(paths, seat, stop)?;
    let mut released = Vec::new();
    for item in queue::load_all_items(paths, instance)? {
        let holds = item.status == QueueStatus::Claimed && item.destination == seat.address;
        let Some(run) = item.run.as_deref().filter(|_| holds) else {
            continue;
        };
        if queue::release_limited(paths, instance, &item.id, run)? {
            released.push(item.id);
        }
    }
    limits::seat_handled(paths, seat, stop)?;
    Ok(released)
}

/// Stop the per-run session of a run that no longer holds its item. Returns
/// what went wrong; the run is fenced by its id either way.
fn stop_session(
    paths: &FactoryPaths,
    instance: &str,
    run: &runs::Run,
    tmux: bool,
) -> Option<String> {
    let session = run.session.as_deref().filter(|_| tmux)?;
    let failed = supervise::kill_session(session).err();
    if supervise::tmux_has_session(session) {
        // A process still alive is reported, not ignored.
        return Some(format!(
            "session {session} of ended run {} is still running{}",
            run.id,
            failed
                .map(|error| format!(": {error:#}"))
                .unwrap_or_default()
        ));
    }
    let _ = runs::update(paths, instance, &run.id, |ended| {
        ended.session_closed = true
    });
    failed.map(|error| format!("{error:#}"))
}

/// A per-run session that exited before its prompt came up.
pub(crate) fn never_started(run: &runs::Run) -> bool {
    run.per_run
        && run
            .startup
            .as_deref()
            .is_some_and(|startup| startup.starts_with("failed"))
        && run
            .session
            .as_deref()
            .is_some_and(|session| !supervise::tmux_has_session(session))
}

/// How long an item may stay blocked on something the factory cannot follow
/// before a person is asked. Its seat needs a moment to record the question.
const BLOCKED_GRACE_MINUTES: i64 = 5;

/// The tickets a `blocked_on` names. Empty unless every word is one.
fn tickets_named(all: &[tickets::Ticket], blocked_on: Option<&str>) -> Vec<String> {
    let words: Vec<String> = blocked_on
        .unwrap_or("")
        .split(|ch: char| ch == ',' || ch == ';' || ch.is_whitespace())
        .filter(|word| !word.is_empty() && !word.eq_ignore_ascii_case("and"))
        .map(tickets::canonical_ticket_id)
        .collect();
    if words
        .iter()
        .all(|word| all.iter().any(|ticket| &ticket.id == word))
    {
        words
    } else {
        Vec::new()
    }
}

/// Whether following blocked items from `from` leads back to `ticket`.
fn waits_on(
    all: &[tickets::Ticket],
    items: &[QueueItem],
    from: &[String],
    ticket: Option<&str>,
) -> bool {
    let mut seen: Vec<String> = from.to_vec();
    let mut next = 0;
    while next < seen.len() {
        let current = seen[next].clone();
        if Some(current.as_str()) == ticket {
            return true;
        }
        for item in items.iter().filter(|item| {
            item.status == QueueStatus::Blocked && item.ticket.as_ref() == Some(&current)
        }) {
            for dependency in tickets_named(all, item.blocked_on.as_deref()) {
                if !seen.contains(&dependency) {
                    seen.push(dependency);
                }
            }
        }
        next += 1;
    }
    false
}

/// Blocked items: one that waits for tickets is queued again when they are
/// all closed; one that waits for anything else, for itself, or again for
/// what is already over, goes to a person. Nothing stays blocked unseen.
fn wake_blocked(
    paths: &FactoryPaths,
    instance: &str,
    items: &[QueueItem],
    now: DateTime<Utc>,
    report: &mut Sweep,
) {
    let blocked: Vec<&QueueItem> = items
        .iter()
        .filter(|item| {
            item.status == QueueStatus::Blocked && !item.destination.starts_with("human@")
        })
        .collect();
    if blocked.is_empty() {
        return;
    }
    let all = match tickets::list_tickets(paths, instance) {
        Ok(all) => all,
        Err(error) => {
            report.errors.push(format!("{instance}: {error}"));
            return;
        }
    };
    let closed = |id: &String| {
        all.iter()
            .any(|ticket| &ticket.id == id && matches!(ticket.state.as_str(), "done" | "wontfix"))
    };
    for item in blocked {
        let wanted = tickets_named(&all, item.blocked_on.as_deref());
        let note = format!("{}{} closed", queue::WOKEN, wanted.join(", "));
        let woken = item
            .history
            .iter()
            .any(|event| event.note.as_deref() == Some(note.as_str()));
        let looped = waits_on(&all, items, &wanted, item.ticket.as_deref());
        if !wanted.is_empty() && !looped && !woken {
            if wanted.iter().all(closed) {
                match queue::unblock(paths, instance, &item.id, &note, None) {
                    Ok(Some(woken)) => {
                        report.woken.push(woken.id.clone());
                        let _ =
                            supervise::nudge_item(paths, instance, &woken.destination, &woken.id);
                    }
                    Ok(None) => {}
                    Err(error) => report.errors.push(format!("{}: {error}", item.id)),
                }
            }
            continue;
        }
        if minutes_since(parse_time(&item.updated_at), now)
            .is_none_or(|idle| idle < BLOCKED_GRACE_MINUTES)
        {
            continue;
        }
        let (why, facts) = if looped {
            ("tickets wait for each other", Why::WaitForEachOther)
        } else {
            (
                "it waits for something the factory cannot follow",
                Why::CannotFollow,
            )
        };
        let result = match item.ticket.as_deref() {
            // The ticket's own next step: ask through the ticket, so an
            // answer resumes it. A route already with a person is asked.
            Some(ticket) if sdlc::routed_phase(item) || item.phase.as_deref() == Some("triage") => {
                match sdlc::route_for_ticket(paths, instance, ticket) {
                    Ok((_, route, _)) if route.phase().is_some() => sdlc::escalate_ticket(
                        paths,
                        instance,
                        ticket,
                        facts,
                        &format!(
                            "blocked: {why}; see `factory queue show {}`, then answer",
                            item.id
                        ),
                    )
                    .map(|result| result.queue_item),
                    Ok(_) => Ok(None),
                    Err(error) => Err(error),
                }
            }
            _ => queue::unblock(
                paths,
                instance,
                &item.id,
                &format!("needs a person: {why}"),
                Some(facts),
            )
            .map(|item| item.map(|item| item.id)),
        };
        match result {
            Ok(id) => report.escalated.extend(id),
            Err(error) => report.errors.push(format!("{}: {error}", item.id)),
        }
    }
}

/// In-progress tickets with no open item whose last item closed more than
/// `stale_minutes` ago, and for which the router sees no new status.
fn itemless_stalls(
    paths: &FactoryPaths,
    state: &InstanceState,
    items: &[QueueItem],
    now: DateTime<Utc>,
    errors: &mut Vec<String>,
) -> Vec<String> {
    let instance = state.name.as_str();
    let mut escalated = Vec::new();
    let Ok(all_tickets) = tickets::list_tickets(paths, instance) else {
        return escalated;
    };
    // Closed items move to the archive after a week; a ticket whose items
    // were all archived (a long outage) still has a last closed item.
    let archived = queue::archived_items(paths, instance);
    for ticket in all_tickets
        .iter()
        .filter(|ticket| ticket.state == "in-progress")
    {
        let own: Vec<&QueueItem> = items
            .iter()
            .chain(archived.iter())
            .filter(|item| item.ticket.as_deref() == Some(ticket.id.as_str()))
            .collect();
        if own.is_empty() || own.iter().any(|item| item.status.is_open()) {
            continue;
        }
        let last_closed = own
            .iter()
            .filter_map(|item| parse_time(&item.updated_at))
            .max();
        let stale = sdlc::ticket_config(ticket)
            .map(|config| config.limits.stale_minutes)
            .unwrap_or(30)
            .max(1) as i64;
        let Some(minutes) = minutes_since(last_closed, now).filter(|idle| *idle >= stale) else {
            continue;
        };
        // Only when the router has nothing to dispatch: a new status would
        // have queued the next phase on this same tick.
        match sdlc::route_for_ticket(paths, instance, &ticket.reference()) {
            Ok((_, route, _)) if route.phase().is_some() => {}
            _ => continue,
        }
        if ticket.last_route_key.is_none() {
            continue;
        }
        let reason = format!(
            "stalled: no open item and no new status for {stale}+ minutes after the last item closed"
        );
        match sdlc::escalate_idle_ticket(
            paths,
            instance,
            &ticket.reference(),
            ticket.last_route_key.as_deref(),
            Why::Stalled { minutes },
            &reason,
        ) {
            Ok(result) => escalated.extend(result.and_then(|result| result.queue_item)),
            Err(error) => errors.push(format!("{}: {error}", ticket.reference())),
        }
    }
    escalated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::NewQueueItem;
    use crate::state::SeatState;
    use crate::util::{now_iso, write_json};

    fn fixture(tag: &str) -> (FactoryPaths, InstanceState) {
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-watchdog-{tag}-{}-{}",
            std::process::id(),
            now_iso().replace(':', "-")
        ));
        let paths = FactoryPaths::with_home(&home);
        std::fs::create_dir_all(paths.instance_dir("demo")).unwrap();
        let state = InstanceState {
            name: "demo".to_string(),
            spec_name: "sdlc-factory".to_string(),
            spec_ref: "builtin:sdlc-factory".to_string(),
            cwd: home.display().to_string(),
            host: "test-host".to_string(),
            created_at: now_iso(),
            updated_at: now_iso(),
            status: "running".to_string(),
            culture_path: None,
            paused: false,
            seats: vec![SeatState {
                address: "delivery-build@demo".to_string(),
                pod: "delivery".to_string(),
                member: "build".to_string(),
                role: "build".to_string(),
                runtime: "claude-code".to_string(),
                model: None,
                effort: None,
                policy: None,
                cwd: ".".to_string(),
                session: "factory-demo-watchdog-test-no-such-session".to_string(),
                startup_path: "startup.md".to_string(),
                skills: vec![],
                status: "running".to_string(),
                run_template: None,
                launch: None,
                started_for: None,
                agent: None,
            }],
        };
        write_json(&paths.instance_file("demo"), &state).unwrap();
        (paths, state)
    }

    fn go_silent(paths: &FactoryPaths, run: &str) {
        let mut record = runs::load(paths, "demo", run).unwrap();
        record.started_at = "2020-01-01T00:00:00Z".to_string();
        record.heartbeat_at = "2020-01-01T00:00:00Z".to_string();
        runs::save(paths, "demo", &record).unwrap();
    }

    #[test]
    fn a_run_without_its_claim_is_closed() {
        let (paths, state) = fixture("orphan");
        let new_item = || NewQueueItem {
            destination: "delivery-build@demo".to_string(),
            summary: "work".to_string(),
            ..NewQueueItem::default()
        };
        let seat = Some("delivery-build@demo");
        // The factory died after saving the close, before ending the run.
        let item = queue::create_item(&paths, "demo", new_item()).unwrap();
        let run = queue::claim_item(&paths, "demo", &item.id, seat)
            .unwrap()
            .run
            .unwrap();
        let open = runs::load(&paths, "demo", &run).unwrap();
        queue::complete_item(&paths, "demo", &item.id, None, None).unwrap();
        runs::save(&paths, "demo", &open).unwrap();
        // It died after writing the run, before saving the claim.
        let unclaimed = queue::create_item(&paths, "demo", new_item()).unwrap();
        let mut never = open.clone();
        never.item = unclaimed.id.clone();
        never.id = runs::next_run_id(&unclaimed);
        runs::save(&paths, "demo", &never).unwrap();
        // A held run stays open.
        let held = queue::create_item(&paths, "demo", new_item()).unwrap();
        let live = queue::claim_item(&paths, "demo", &held.id, seat)
            .unwrap()
            .run
            .unwrap();

        let closed = queue::close_orphan_runs(&paths, &state.name).unwrap();
        assert_eq!(closed.len(), 2, "{closed:?}");
        let outcome = |id: &str| runs::load(&paths, "demo", id).unwrap().outcome;
        assert_eq!(outcome(&run).as_deref(), Some("done"));
        assert_eq!(outcome(&never.id).as_deref(), Some("launch-failed"));
        assert_eq!(outcome(&live), None);
    }

    #[test]
    fn a_silent_run_is_taken_back_and_after_the_cap_goes_to_a_person() {
        let (paths, state) = fixture("silent");
        let item = queue::create_item(
            &paths,
            "demo",
            NewQueueItem {
                destination: "delivery-build@demo".to_string(),
                summary: "work".to_string(),
                ..NewQueueItem::default()
            },
        )
        .unwrap();
        let cap = Limits::default().max_attempts;
        for round in 1..=cap {
            let claimed =
                queue::claim_item(&paths, "demo", &item.id, Some("delivery-build@demo")).unwrap();
            let run = claimed.run.clone().unwrap();
            // A live run with a fresh heartbeat is left alone (tmux may be
            // absent here; a missing session also counts as dead, so only
            // check staleness when tmux cannot be asked).
            if !supervise::tmux_available() {
                assert!(sweep(&paths, &state).unwrap().taken_back.is_empty());
            }
            go_silent(&paths, &run);
            let report = sweep(&paths, &state).unwrap();
            let after = queue::get_item(&paths, "demo", &item.id).unwrap();
            assert_eq!(after.status, QueueStatus::Queued);
            assert_eq!(after.retries, round);
            assert!(after.run.is_none());
            assert_eq!(
                runs::load(&paths, "demo", &run).unwrap().outcome.as_deref(),
                Some("stalled")
            );
            if round < cap {
                assert_eq!(report.taken_back, vec![item.id.clone()]);
                assert_eq!(after.destination, "delivery-build@demo");
            } else {
                assert_eq!(report.escalated, vec![item.id.clone()]);
                assert_eq!(after.destination, "human@demo");
            }
        }
    }

    #[test]
    fn a_run_that_finished_meanwhile_is_not_reported() {
        let (paths, state) = fixture("finished");
        let seat = Some("delivery-build@demo");
        for end in [
            End::Error(crate::errors::SessionError {
                kind: crate::errors::Kind::Other,
                code: None,
                status: None,
            }),
            End::TooNew,
        ] {
            let new = NewQueueItem {
                destination: "delivery-build@demo".to_string(),
                summary: "work".to_string(),
                ..NewQueueItem::default()
            };
            let item = queue::create_item(&paths, "demo", new).unwrap();
            let seen = queue::claim_item(&paths, "demo", &item.id, seat).unwrap();
            let run = runs::load(&paths, "demo", seen.run.as_deref().unwrap()).unwrap();
            // It completes after the sweep looked at it.
            queue::complete_item(&paths, "demo", &item.id, None, seat).unwrap();
            let mut report = Sweep::default();
            let given = give_back(&paths, &state.name, &seen, &run, &end, &mut report).unwrap();
            assert!(!given);
            assert!(report.failed.is_empty() && report.errors.is_empty());
            let run = runs::load(&paths, "demo", &run.id).unwrap();
            assert_eq!(run.outcome.as_deref(), Some("done"));
            let item = queue::get_item(&paths, "demo", &item.id).unwrap();
            assert_eq!((item.status, item.retries), (QueueStatus::Done, 0));
        }
    }

    #[test]
    fn a_taken_back_run_cannot_close_the_item() {
        let (paths, state) = fixture("fenced");
        let item = queue::create_item(
            &paths,
            "demo",
            NewQueueItem {
                destination: "delivery-build@demo".to_string(),
                summary: "work".to_string(),
                ..NewQueueItem::default()
            },
        )
        .unwrap();
        let first =
            queue::claim_item(&paths, "demo", &item.id, Some("delivery-build@demo")).unwrap();
        go_silent(&paths, first.run.as_deref().unwrap());
        sweep(&paths, &state).unwrap();
        // The old run's take-back is conditional on still holding the item.
        assert!(queue::take_back(
            &paths,
            "demo",
            &item.id,
            first.run.as_deref().unwrap(),
            "x",
            3,
            None
        )
        .unwrap()
        .is_none());
        // A seat that does not hold the claim cannot complete it.
        assert!(
            queue::complete_item(&paths, "demo", &item.id, None, Some("delivery-build@demo"))
                .is_err()
        );
        let second =
            queue::claim_item(&paths, "demo", &item.id, Some("delivery-build@demo")).unwrap();
        assert_ne!(first.run, second.run);
        queue::complete_item(&paths, "demo", &item.id, None, Some("delivery-build@demo")).unwrap();
    }
}
