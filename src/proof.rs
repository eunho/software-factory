//! Evidence checks the router applies after `route_status`.
//!
//! `route_status` reads what an agent wrote. These checks compare it with
//! what the factory can see for itself: the pushed branch, the base branch,
//! its own run records, and its own gate records.
//!
//! - **Identity**: `status.ticket` names this ticket.
//! - **Scope**: the commits a phase pushed stay inside its lane.
//! - **Gate**: verify and ship need a green factory gate on the current code.
//! - **Closure**: `done` needs proof. Ship closes only code the factory
//!   gate passed, and only once that code is on the base branch; define
//!   closes only by naming child tickets filed with `--parent`.
//! - **Attempts**: the factory counts runs since the latest answer.

use crate::branch;
use crate::gate::{self, GateState};
use crate::runs;
use crate::sdlc::{ProjectConfig, Route, RouteKind, Status};
use crate::state::FactoryPaths;
use crate::tickets::{self, Ticket};
use std::path::Path;

pub struct Facts<'a> {
    pub paths: &'a FactoryPaths,
    pub instance: &'a str,
    pub ticket: &'a Ticket,
    pub repo: &'a Path,
    pub config: &'a ProjectConfig,
    pub status: Option<&'a Status>,
    /// The commit the status was read at (`None`: read from a plain file).
    pub head: Option<&'a str>,
}

pub struct Checked {
    pub route: Route,
    /// Extra packet lines (gate log paths and the like). Paths only.
    pub notes: Vec<String>,
}

fn human(reason: String, label: &str) -> Route {
    Route {
        kind: RouteKind::Human { reason },
        reason: label.to_string(),
    }
}

pub fn check(facts: &Facts<'_>, route: Route) -> Checked {
    let mut notes = Vec::new();
    let route = check_inner(facts, route, &mut notes);
    Checked { route, notes }
}

fn check_inner(facts: &Facts<'_>, route: Route, notes: &mut Vec<String>) -> Route {
    let ticket_id = facts.ticket.id.as_str();
    if let Some(status) = facts.status {
        // A phase that reports `running` while its run is live is left
        // alone: the cap and takeover rules are for new admissions, not for
        // work in progress.
        let phase = status.phase.trim().to_ascii_lowercase();
        if status.status.trim().eq_ignore_ascii_case("running") && live_run(facts, &phase).is_some()
        {
            return Route {
                kind: RouteKind::Waiting {
                    reason: format!("{phase} is running"),
                },
                reason: "running".to_string(),
            };
        }
        let named = status.ticket.trim();
        let finished = matches!(
            status.status.trim().to_ascii_lowercase().as_str(),
            "pass" | "fail"
        );
        if status.answers_consumed > facts.ticket.answers_recorded {
            return human(
                format!(
                    "status.json acknowledges {} answers, but only {} were recorded",
                    status.answers_consumed, facts.ticket.answers_recorded
                ),
                "answers",
            );
        }
        if (!named.is_empty() || finished) && !named.eq_ignore_ascii_case(ticket_id) {
            return human(
                format!(
                    "status.json names ticket '{named}', not {}",
                    facts.ticket.reference()
                ),
                "wrong ticket",
            );
        }
        if finished && matches!(route.kind, RouteKind::Phase { .. } | RouteKind::Done) {
            match scope_violation(facts, status) {
                Ok(Some(violation)) => return human(violation, "scope"),
                Ok(None) => {}
                Err(reason) => {
                    return Route {
                        kind: RouteKind::Waiting {
                            reason: format!("evidence unavailable: {reason}"),
                        },
                        reason: "evidence unavailable".to_string(),
                    }
                }
            }
        }
    }
    let route = match &route.kind {
        RouteKind::Done => match facts.status {
            Some(status) => {
                // Ship closes only gated code: a pending gate runs first, a
                // red one sends the ticket back to build (within its cap).
                let gated = if status.phase.trim() == "ship" {
                    gate_route(facts, &route, "close", notes)
                } else {
                    None
                };
                match gated {
                    Some(changed) => changed,
                    None => match closure_proof(facts, status) {
                        Ok(()) => route,
                        Err(reason) => {
                            return human(format!("closure unproven: {reason}"), "closure")
                        }
                    },
                }
            }
            None => route,
        },
        RouteKind::Phase { phase, .. } if phase == "verify" || phase == "ship" => {
            match gate_route(facts, &route, phase, notes) {
                Some(changed) => changed,
                None => route,
            }
        }
        _ => route,
    };
    if let RouteKind::Phase { phase, .. } = &route.kind {
        if live_run(facts, phase).is_some() {
            // The phase is already running; advance reuses its item.
            return route;
        }
        let attempts = runs::attempts(
            facts.paths,
            facts.instance,
            ticket_id,
            phase,
            facts.ticket.answers_recorded,
        );
        let cap = facts.config.limits.max_attempts;
        if attempts >= cap {
            return human(
                format!("{phase} reached the attempt cap: the factory started it {attempts} times since the latest answer (cap {cap})"),
                "attempt-cap",
            );
        }
    }
    route
}

/// An open run of `phase` for this ticket.
fn live_run(facts: &Facts<'_>, phase: &str) -> Option<runs::Run> {
    runs::list(facts.paths, facts.instance)
        .into_iter()
        .find(|run| {
            run.is_open()
                && run.ticket.as_deref() == Some(facts.ticket.id.as_str())
                && run.phase.as_deref() == Some(phase)
        })
}

/// Verify and ship need a green factory gate on the head's code.
fn gate_route(
    facts: &Facts<'_>,
    route: &Route,
    phase: &str,
    notes: &mut Vec<String>,
) -> Option<Route> {
    // A status read from a plain file (a directory that is not a git
    // repository) has no commit the gate could check out.
    let Some(head) = facts.head else {
        return Some(human(
            format!(
                "{} cannot pass the factory gate: its status has no commit (plain-file mode)",
                route.label()
            ),
            "gate",
        ));
    };
    match gate::state_for(
        facts.paths,
        facts.instance,
        facts.repo,
        &facts.ticket.id,
        head,
        facts.config,
    ) {
        GateState::Green { oid } => {
            notes.push(format!("Factory gate: green at {oid}."));
            None
        }
        // The base policy is not the ticket's to fix: a person decides.
        GateState::Red { check, log } if check == "policy" => Some(human(
            format!(
                "the factory gate has no usable policy on the base branch at {}{}",
                short(head),
                log.map(|log| format!(" (log: {log})")).unwrap_or_default()
            ),
            "gate",
        )),
        GateState::Red { check, log } if check == "gate-error" => Some(human(
            format!(
                "the factory gate could not run at {} after {} tries{}",
                short(head),
                gate::MAX_JOB_ERRORS,
                log.map(|log| format!(" (log: {log})")).unwrap_or_default()
            ),
            "gate",
        )),
        GateState::Red { check, log } => {
            if let Some(log) = log {
                notes.push(format!("Factory gate log: {log}"));
            }
            notes.push(format!(
                "Factory route: the factory gate is red at {head} ({check}). Build is due for this head even though status.json routes to {phase}; this overrides the contract's due check. Fix the failure, push, and set next to verify again."
            ));
            Some(Route {
                kind: RouteKind::Phase {
                    phase: "build".to_string(),
                    takeover: false,
                },
                reason: format!(
                    "factory gate red at {} ({check}) before {phase}",
                    short(head)
                ),
            })
        }
        GateState::Pending => Some(Route {
            kind: RouteKind::Gate {
                head: head.to_string(),
            },
            reason: format!(
                "factory gate pending at {} before {}",
                short(head),
                route.label()
            ),
        }),
    }
}

fn short(oid: &str) -> &str {
    &oid[..oid.len().min(12)]
}

/// What closing a ticket from `status.json` requires.
fn closure_proof(facts: &Facts<'_>, status: &Status) -> Result<(), String> {
    if !status.ticket.trim().eq_ignore_ascii_case(&facts.ticket.id) {
        return Err("status.json does not name this ticket".to_string());
    }
    let open: Vec<&str> = status
        .open_findings()
        .into_iter()
        .filter(|finding| {
            matches!(
                finding.severity.trim().to_ascii_lowercase().as_str(),
                "blocker" | "major"
            )
        })
        .map(|finding| finding.id.as_str())
        .collect();
    if !open.is_empty() {
        return Err(format!(
            "open blocker or major findings: {}",
            open.join(", ")
        ));
    }
    if facts.ticket.answers_recorded > status.answers_consumed {
        return Err(format!(
            "answers {}..={} were recorded but not read (answers_consumed is {})",
            status.answers_consumed + 1,
            facts.ticket.answers_recorded,
            status.answers_consumed
        ));
    }
    match status.phase.trim() {
        "ship" => merge_evidence(facts, status),
        "define" => split_evidence(facts, status),
        other => Err(format!("{other} cannot close a ticket")),
    }
}

/// The gated head's code is on the base branch: the head itself was merged,
/// or `merged_sha` is a base commit made after the branch forked whose
/// content matches the head on every path the branch changed (a squash or
/// rebase merge).
fn merge_evidence(facts: &Facts<'_>, status: &Status) -> Result<(), String> {
    let base = &facts.config.base_branch;
    let Some(head) = facts.head else {
        return Err("no pushed ticket branch to prove the merge from".to_string());
    };
    if !branch::fetch_branch(facts.repo, base) && branch::has_origin(facts.repo) {
        return Err(format!("could not fetch {base} from origin"));
    }
    let Some(base_head) = branch::base_head(facts.repo, base) else {
        return Err(format!("base branch '{base}' not found"));
    };
    if branch::is_ancestor(facts.repo, head, &base_head) {
        return Ok(());
    }
    let merged = match status.extra.get("merged_sha") {
        None => {
            return Err(format!(
                "no merge evidence: set merged_sha to the merge commit on {base}"
            ))
        }
        Some(value) => value
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "merged_sha must be a commit id".to_string())?,
    };
    let merged = branch::rev_parse(facts.repo, &format!("{merged}^{{commit}}"))
        .ok_or_else(|| format!("merged_sha {merged} is not a commit"))?;
    if !branch::is_ancestor(facts.repo, &merged, &base_head) {
        return Err(format!("merged_sha {} is not on {base}", short(&merged)));
    }
    let fork = branch::merge_base(facts.repo, &base_head, head)
        .ok_or_else(|| format!("the ticket branch shares no history with {base}"))?;
    let root = facts.config.artifact_dir.trim_matches('/');
    let code: Vec<String> = branch::changed_paths(facts.repo, &fork, head)
        .ok_or_else(|| "could not list the branch's changes".to_string())?
        .into_iter()
        .filter(|path| !path.starts_with(&format!("{root}/")))
        .collect();
    if code.is_empty() {
        return Ok(());
    }
    if branch::is_ancestor(facts.repo, &merged, &fork) {
        return Err(format!(
            "merged_sha {} predates the ticket branch",
            short(&merged)
        ));
    }
    match branch::same_paths(facts.repo, &merged, head, &code) {
        Some(true) => Ok(()),
        Some(false) => Err(format!(
            "the code at merged_sha {} differs from the gated head {} on the ticket's paths",
            short(&merged),
            short(head)
        )),
        None => Err("could not compare merged_sha with the head".to_string()),
    }
}

fn split_evidence(facts: &Facts<'_>, status: &Status) -> Result<(), String> {
    let Some(split) = status
        .extra
        .get("split_into")
        .and_then(|value| value.as_array())
    else {
        return Err("define may close a ticket only by splitting it: set split_into".to_string());
    };
    if split.is_empty() {
        return Err("split_into names no tickets".to_string());
    }
    for value in split {
        let Some(id) = value.as_str() else {
            return Err("split_into must list ticket ids as strings".to_string());
        };
        let canonical = tickets::canonical_ticket_id(id);
        let child = (canonical != facts.ticket.id)
            .then(|| tickets::load_ticket(facts.paths, facts.instance, &canonical).ok())
            .flatten();
        match child {
            Some(child) if child.parent.as_deref() == Some(facts.ticket.id.as_str()) => {}
            Some(_) => {
                return Err(format!(
                    "split_into names '{id}', which was not filed with --parent {}",
                    facts.ticket.reference()
                ))
            }
            None => {
                return Err(format!(
                    "split_into names '{id}', which is not another ticket"
                ))
            }
        }
    }
    Ok(())
}

fn matches_protected(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim().trim_start_matches("./");
    if pattern.is_empty() {
        return false;
    }
    if let Some((prefix, suffix)) = pattern.split_once('*') {
        let suffix = suffix.trim_start_matches('*');
        return path.starts_with(prefix)
            && path.len() >= prefix.len() + suffix.len()
            && path.ends_with(suffix);
    }
    let trimmed = pattern.trim_end_matches('/');
    path == trimmed || path.starts_with(&format!("{trimmed}/"))
}

/// The run whose result `status` reports: the run named in `status.run.id`
/// when the factory has it, else the latest run of that phase.
fn bound_run(facts: &Facts<'_>, status: &Status, phase: &str) -> Option<runs::Run> {
    let named = status
        .run
        .as_ref()
        .map(|run| run.id.trim())
        .filter(|id| !id.is_empty())
        .and_then(|id| runs::load(facts.paths, facts.instance, id).ok())
        .filter(|run| {
            run.ticket.as_deref() == Some(facts.ticket.id.as_str())
                && run.phase.as_deref() == Some(phase)
        });
    named.or_else(|| runs::latest(facts.paths, facts.instance, &facts.ticket.id, phase))
}

/// What the finished phase itself changed: the paths where the head differs
/// from what merging the base's new commits into the run's start would give.
/// A rebase or merge from the base during the phase brings in other work;
/// that is not the phase's change, but an edit made on top of it is, even one
/// that puts a file back to its base content.
fn phase_changes(facts: &Facts<'_>, from: &str, head: &str) -> Result<Vec<String>, String> {
    let repo = facts.repo;
    let base = &facts.config.base_branch;
    let unreadable = |what: &str| format!("could not read {what} to check the phase's lane");
    let base_head = branch::base_head(repo, base).ok_or_else(|| unreadable("the base branch"))?;
    let fork_start =
        branch::merge_base(repo, &base_head, from).ok_or_else(|| unreadable("the run's fork"))?;
    let fork_head =
        branch::merge_base(repo, &base_head, head).ok_or_else(|| unreadable("the head's fork"))?;
    let expected = if fork_start == fork_head {
        from.to_string()
    } else {
        branch::merge_tree(repo, &fork_start, from, &fork_head)
            .ok_or_else(|| unreadable("the base integration"))?
    };
    branch::changed_paths(repo, &expected, head).ok_or_else(|| unreadable("the phase's diff"))
}

/// The first change outside the finished phase's lane, as a reason line.
///
/// - No phase may touch a `protected_paths` entry.
/// - No phase may touch another ticket's artifact directory.
/// - Phases other than build and ship (triage included) write only their own artifact
///   directory, checked from the head their run started at. Their result
///   needs a run on record: without one there is no range to check.
///
/// `Err`: git could not answer; the router waits rather than guess.
fn scope_violation(facts: &Facts<'_>, status: &Status) -> Result<Option<String>, String> {
    let Some(head) = facts.head else {
        return Ok(None);
    };
    let phase = status.phase.trim().to_ascii_lowercase();
    let lane_phase = !matches!(phase.as_str(), "build" | "ship");
    let run = bound_run(facts, status, &phase);
    if run.is_none() && lane_phase {
        return Ok(Some(format!(
            "{phase} reported a result but the factory has no run of it on record"
        )));
    }
    // A run that started before the branch existed owns the whole branch.
    let from = match run.as_ref().and_then(|run| run.start_sha.clone()) {
        Some(start) => start,
        None => {
            let base = branch::base_head(facts.repo, &facts.config.base_branch)
                .ok_or_else(|| "could not read the base branch".to_string())?;
            branch::merge_base(facts.repo, &base, head)
                .ok_or_else(|| "could not read the branch's fork".to_string())?
        }
    };
    let changed = phase_changes(facts, &from, head)?;
    let root = facts.config.artifact_dir.trim_matches('/');
    let own = format!("{root}/{}/", facts.ticket.id);
    for path in &changed {
        if let Some(pattern) = facts
            .config
            .protected_paths
            .iter()
            .find(|pattern| matches_protected(pattern, path))
        {
            return Ok(Some(format!(
                "{phase} changed protected path {path} (protected: {pattern})"
            )));
        }
        if let Some(rest) = path.strip_prefix(&format!("{root}/")) {
            if rest.contains('/') && !path.starts_with(&own) {
                return Ok(Some(format!(
                    "{phase} changed another ticket's artifacts: {path}"
                )));
            }
        }
        if lane_phase && !path.starts_with(&own) {
            return Ok(Some(format!(
                "{phase} may change only {own}, but changed {path}"
            )));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::matches_protected;

    #[test]
    fn protected_patterns_match_prefixes_and_one_star() {
        assert!(matches_protected(".github/", ".github/workflows/ci.yml"));
        assert!(matches_protected(".github", ".github/workflows/ci.yml"));
        assert!(!matches_protected(".github", ".githubx"));
        assert!(matches_protected(
            "docs/sdlc/config.json",
            "docs/sdlc/config.json"
        ));
        assert!(matches_protected("*.lock", "Cargo.lock"));
        assert!(matches_protected("migrations/*.sql", "migrations/001.sql"));
        assert!(!matches_protected("migrations/*.sql", "migrations/001.rs"));
    }
}
