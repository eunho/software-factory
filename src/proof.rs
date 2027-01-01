//! Evidence checks the router applies after `route_status`.
//!
//! `route_status` reads what an agent wrote. These checks compare it with
//! what the factory can see for itself: the pushed branch, the base branch,
//! its own run records, and its own gate records.
//!
//! - **Identity**: `status.ticket` names this ticket.
//! - **Scope**: the commits a phase pushed stay inside its lane.
//! - **Gate**: verify and ship need a green factory gate on the current code.
//! - **Verdicts**: ship and closing need a verify and a review pass, each
//!   from its own run, that cover the current code.
//! - **Closure**: `done` needs proof. Ship closes only code the factory
//!   gate passed, and only once that code is on the base branch; define
//!   closes only by naming child tickets filed with `--parent`.
//! - **Attempts**: the factory counts runs since the latest answer.

use crate::branch;
use crate::gate::{self, GateState};
use crate::questions::{step, Why};
use crate::runs;
use crate::sdlc::{ProjectConfig, Route, RouteKind, Status};
use crate::state::FactoryPaths;
use crate::tickets::{self, Ticket};
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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
    /// The judge's result this status reports, once its scope checked out:
    /// the phase and whether it passed. `advance` records it.
    pub verdict: Option<(String, bool)>,
    /// The status is the result of a finished phase that kept to its lane.
    pub finished: bool,
    /// The route asks a person about merging this commit.
    pub merge: Option<Asked>,
    /// Ship is due again without an answer: what it waited for is over.
    pub resumed: bool,
}

/// A merge a person is asked about.
#[derive(Debug, Clone)]
pub struct Asked {
    pub commit: String,
    pub cases: Vec<crate::merging::Case>,
}

/// What `check` finds besides the route (see `Checked`).
#[derive(Default)]
struct Found {
    notes: Vec<String>,
    verdict: Option<(String, bool)>,
    finished: bool,
    merge: Option<Asked>,
    resumed: bool,
}

/// A judge's pass, recorded by the factory when the router accepted it.
/// Like a gate record it is evidence for one commit, not ticket state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verdict {
    pub ticket: String,
    pub phase: String,
    pub oid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    pub at: String,
    /// How each criterion was proven, as the judge pushed it (`outside`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proofs: Option<serde_json::Value>,
    /// Review: the commit of the verify pass it followed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

pub(crate) fn verdict_path(facts: &Facts<'_>, phase: &str) -> PathBuf {
    receipt_path(facts.paths, facts.instance, &facts.ticket.id, phase)
}

pub(crate) fn receipt_path(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    name: &str,
) -> PathBuf {
    paths
        .instance_dir(instance)
        .join("verdicts")
        .join(ticket)
        .join(format!("{name}.json"))
}

/// Ship was allowed to merge this ticket, so its branch may be deleted.
pub fn has_clearance(paths: &FactoryPaths, instance: &str, ticket: &str) -> bool {
    receipt_path(paths, instance, ticket, "cleared").exists()
}

/// The one commit the factory allowed ship to merge: the synced head, its gate
/// green and both verdicts covering it, checked while it was not yet merged.
/// Closing trusts this rather than working out afterwards, from a base that
/// already contains the ticket, what was judged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clearance {
    pub ticket: String,
    pub oid: String,
    /// The base head the commit contains.
    pub base: String,
    pub at: String,
    /// Whether the merge needed a person when it was cleared. The router asks
    /// one from this. `None`: written by a version that did not know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<bool>,
}

/// The clearance that covers `head`: the same code, whatever ship wrote into
/// the ticket's artifacts since.
pub fn cleared(facts: &Facts<'_>, head: &str) -> Option<Clearance> {
    read_json::<Clearance>(&verdict_path(facts, "cleared"))
        .ok()
        .filter(|clearance| {
            branch::code_equivalent(facts.repo, &clearance.oid, head, &own_dir(facts))
        })
}

/// Whether the head is proven: what a merge needs, for exactly this commit.
/// The gate has run; everything is read again here, also for code cleared
/// before: the base or its policy may have moved since. `true`: the code is
/// already on the base, nothing is left to merge. An error says what ship
/// does next. Nothing is recorded (`keep_clearance` does that).
pub fn prove(facts: &Facts<'_>) -> anyhow::Result<(Clearance, bool)> {
    use anyhow::{anyhow, bail};
    let (Some(head), Some(status)) = (facts.head, facts.status) else {
        bail!("no pushed status.json on the ticket branch");
    };
    let earlier = cleared(facts, head);
    let base = &facts.config.base_branch;
    let base_head = facts_base(facts).map_err(|error| anyhow!(error))?;
    if landed(facts, head, &base_head).map_err(|error| anyhow!(error))? {
        if let Some(clearance) = earlier {
            return Ok((clearance, true));
        }
        bail!("the ticket branch is already on {base}; it was merged without a clearance");
    }
    if !status.ticket.trim().eq_ignore_ascii_case(&facts.ticket.id)
        || !status.phase.trim().eq_ignore_ascii_case("ship")
        || !status.status.trim().eq_ignore_ascii_case("running")
    {
        bail!("push status.json for this ticket with phase ship and status running first");
    }
    if !branch::ancestry(facts.repo, &base_head, head).map_err(|error| anyhow!(error))? {
        if let Some(earlier) = earlier {
            bail!(
                "{base} moved after {} was cleared, so that clearance no longer allows a merge. If it was merged already (a squash or rebase merge), push the final status.json with its merged_sha; otherwise merge origin/{base} into the ticket branch, push, and run this again",
                short(&earlier.oid)
            );
        }
        bail!("{base} moved: merge origin/{base} into the ticket branch, push, and run this again");
    }
    if let Some(violation) = scope_violation(facts, status).map_err(|error| anyhow!(error))? {
        bail!("{}", violation.0);
    }
    if let Some(open) = open_blocking(status) {
        bail!(
            "open blocker or major findings: {}; set status fail and next build",
            open.join(", ")
        );
    }
    match gate::state_for(
        facts.paths,
        facts.instance,
        facts.repo,
        &facts.ticket.id,
        head,
        facts.config,
    ) {
        GateState::Green { .. } => {}
        GateState::Red { check, log } => bail!(
            "the factory gate is red at {} ({check}){}; set status fail and next build",
            short(head),
            log.map(|log| format!(", log: {log}")).unwrap_or_default()
        ),
        GateState::Pending => bail!("the branch or the gate policy moved; run this again"),
    }
    if let Some(phase) =
        missing_verdict(facts, head, &None, false).map_err(|error| anyhow!(error))?
    {
        bail!("no {phase} pass covers this code; set status fail and next verify");
    }
    let clearance = Clearance {
        ticket: facts.ticket.id.clone(),
        oid: head.to_string(),
        base: base_head,
        at: now_iso(),
        person: None,
    };
    // Kept before the merge is allowed: the merge may delete the branch.
    if !branch::retain(facts.repo, facts.instance, &facts.ticket.id, head) {
        bail!("could not keep the cleared head in the local repository; run this again");
    }
    Ok((clearance, false))
}

/// Record what `prove` found. The caller holds the queue lock and has checked
/// once more that it holds the work.
pub fn keep_clearance(facts: &Facts<'_>, clearance: &Clearance) -> anyhow::Result<()> {
    write_json(&verdict_path(facts, "cleared"), clearance)
}

/// How a cleared commit stands on the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    No,
    /// Merged as it is: the commit that brought it in.
    As(String),
    /// Its code is there, but the merge changed more than it: why.
    Altered(String),
}

/// Whether the cleared commit is on the base: merged, fast-forwarded,
/// squashed, or rebased, whoever did it.
pub fn landing(
    facts: &Facts<'_>,
    clearance: &Clearance,
    base_head: &str,
) -> Result<Landing, String> {
    let (repo, commit, own) = (facts.repo, clearance.oid.as_str(), own_dir(facts));
    let found = |merged: String, altered: Option<String>| {
        altered.map_or(Landing::As(merged), Landing::Altered)
    };
    if branch::ancestry(repo, commit, base_head)? {
        // Its merge, or the commit itself when it lies on the base's line.
        let merged = branch::landed_by(repo, commit, base_head)?
            .filter(|landing| {
                branch::rev_parse(repo, &format!("{landing}^1")).as_deref() != Some(commit)
            })
            .unwrap_or_else(|| commit.to_string());
        return Ok(found(
            merged,
            faithful_merge(facts, commit, base_head, &own)?,
        ));
    }
    let changed = branch::changed_paths(repo, &clearance.base, commit)
        .ok_or_else(|| "could not list the branch's changes".to_string())?;
    let paths = merged_paths(changed, &own);
    if paths.is_empty() {
        return Ok(Landing::No);
    }
    // What the step saw right after its command stays true when others change
    // the same paths later.
    if let Some(merged) = seen_by_step(facts, clearance) {
        if branch::ancestry(repo, &merged, base_head)? {
            return Ok(Landing::As(merged));
        }
    }
    // A rebase replays every commit, so the change can be complete on the way
    // and altered after that. One commit with the ticket's code says that it
    // came; what the base holds at the end says whether it is what was checked.
    let touched = replayed_paths(facts, clearance, &paths, &own)?;
    let listed = branch::changes_after(repo, &clearance.base, base_head, &touched)?;
    let uncompared = || "could not compare the base with the cleared commit".to_string();
    let mut came = false;
    for merged in &listed {
        if branch::same_paths(repo, merged, commit, &paths).ok_or_else(uncompared)? {
            came = true;
            break;
        }
    }
    let Some(end) = listed.last().filter(|_| came) else {
        return Ok(Landing::No);
    };
    if !branch::same_paths(repo, base_head, commit, &touched).ok_or_else(uncompared)? {
        return Ok(Landing::Altered(format!(
            "the base at {} does not hold the checked code on every path the ticket's commits touched",
            short(base_head)
        )));
    }
    let altered = faithful_squash(facts, &clearance.base, end, commit, &touched, &own)?;
    Ok(found(end.clone(), altered))
}

/// The commit the merge step found the cleared commit merged by, if it did.
fn seen_by_step(facts: &Facts<'_>, clearance: &Clearance) -> Option<String> {
    crate::merging::merged(facts.paths, facts.instance, &facts.ticket.id)
        .filter(|known| known.step && known.commit == clearance.oid)
        .map(|known| known.merged)
}

/// `paths`, and what else the cleared commits touched on the way outside the
/// ticket's artifacts: the paths a rebase of them changes on the base.
fn replayed_paths(
    facts: &Facts<'_>,
    clearance: &Clearance,
    paths: &[String],
    own: &str,
) -> Result<Vec<String>, String> {
    let mut all = branch::touched_paths(facts.repo, &clearance.base, &clearance.oid)
        .ok_or_else(|| "could not list what the branch's commits changed".to_string())?;
    all.retain(|path| !path.starts_with(own) && !paths.contains(path));
    all.extend_from_slice(paths);
    Ok(all)
}

/// What a merge must have brought in of the branch's changes: its code. A
/// ticket that changed only its own artifacts landed when they did; ship
/// still writes two of them after the merge.
fn merged_paths(changed: Vec<String>, own: &str) -> Vec<String> {
    let (notes, code): (Vec<_>, Vec<_>) = changed.into_iter().partition(|p| p.starts_with(own));
    if !code.is_empty() {
        return code;
    }
    let late = [format!("{own}status.json"), format!("{own}ship.md")];
    notes.into_iter().filter(|p| !late.contains(p)).collect()
}

/// The branch's code is on the base through the ticket's own commits, and
/// nothing but its artifacts came after.
fn landed(facts: &Facts<'_>, head: &str, base_head: &str) -> Result<bool, String> {
    let own = own_dir(facts);
    let fork = branch::merge_base(facts.repo, base_head, head)
        .ok_or_else(|| "could not read the head's fork".to_string())?;
    Ok(
        branch::show_at(facts.repo, &fork, &format!("{own}status.json")).is_some()
            && branch::changed_paths(facts.repo, &fork, head)
                .ok_or_else(|| "could not list the branch's changes".to_string())?
                .iter()
                .all(|path| path.starts_with(&own)),
    )
}

/// The result a judge's finished run left, by the digest of its text.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Reported {
    run: String,
    result: String,
}

fn result_at(facts: &Facts<'_>, head: &str) -> Option<String> {
    branch::show_at(facts.repo, head, &format!("{}status.json", own_dir(facts)))
        .map(|text| crate::util::hash_str(&text))
}

/// The run of the judge that wrote the result at the head: the latest one
/// that started before `status.json` last changed, from another text. A retry
/// that wrote nothing is not its author, also when a rebase replayed the old
/// text under a new commit. `None`: no run of this series wrote it.
fn reporter(facts: &Facts<'_>, phase: &str) -> Result<Option<runs::Run>, String> {
    let mut series = run_series(facts, phase);
    let Some(head) = facts.head else {
        return Ok(series.pop());
    };
    let file = format!("{}status.json", own_dir(facts));
    let change = branch::last_change(facts.repo, head, &file)
        .ok_or_else(|| "could not read when status.json last changed".to_string())?;
    while let Some(run) = series.pop() {
        let Some(start) = &run.start_sha else {
            return Ok(Some(run));
        };
        if !branch::ancestry(facts.repo, &change, start)?
            && branch::show_at(facts.repo, start, &file) != branch::show_at(facts.repo, head, &file)
        {
            return Ok(Some(run));
        }
    }
    Ok(None)
}

/// The result is not what the run that wrote it had reported when it ended.
fn changed_after_run(facts: &Facts<'_>, phase: &str, run: &runs::Run) -> bool {
    let reported = run.end_result.clone().or_else(|| {
        read_json::<Reported>(&verdict_path(facts, &format!("{phase}-result")))
            .ok()
            .filter(|known| known.run == run.id)
            .map(|known| known.result)
    });
    reported.is_some_and(|reported| {
        facts.head.and_then(|head| result_at(facts, head)) != Some(reported)
    })
}

/// Keep a judge's pass; a fail withdraws the earlier pass and any clearance.
pub fn record_verdict(facts: &Facts<'_>, phase: &str, passed: bool) -> anyhow::Result<()> {
    let (Some(head), true) = (facts.head, is_safe_name(&facts.ticket.id)) else {
        return Ok(());
    };
    let author = reporter(facts, phase).map_err(|error| anyhow::anyhow!(error))?;
    // What a judge's finished run reported is final. A run that ended without
    // saying (it died after its push) is held to what is seen first.
    if let (Some(run), Some(result)) = (
        author.as_ref().filter(|run| run.end_result.is_none()),
        result_at(facts, head),
    ) {
        let path = verdict_path(facts, &format!("{phase}-result"));
        if read_json::<Reported>(&path).map_or(true, |known| known.run != run.id) {
            write_json(
                &path,
                &Reported {
                    run: run.id.clone(),
                    result,
                },
            )?;
        }
    }
    let path = verdict_path(facts, phase);
    let withdraw = || -> anyhow::Result<()> {
        for stale in [&path, &verdict_path(facts, "cleared")] {
            if stale.exists() {
                std::fs::remove_file(stale)?;
            }
        }
        Ok(())
    };
    if !passed {
        return withdraw();
    }
    if read_json::<Verdict>(&path).is_ok_and(|verdict| verdict.oid == head) {
        return Ok(());
    }
    let after = if phase == "review" {
        // What review weakened counts only for the verify pass it followed.
        // While that cannot be read, this pass is not on record, and no earlier
        // one stands in for it. It is taken in once the receipt can be read;
        // otherwise review judges again after the next verify.
        match read_json::<Verdict>(&verdict_path(facts, "verify")) {
            Ok(verify) => Some(verify.oid),
            Err(_) => return withdraw(),
        }
    } else {
        None
    };
    write_json(
        &path,
        &Verdict {
            ticket: facts.ticket.id.clone(),
            phase: phase.to_string(),
            oid: head.to_string(),
            run: author.map(|run| run.id),
            at: now_iso(),
            proofs: crate::outside::record_in(facts.status),
            after,
        },
    )
}

/// The first judge (`verify`, then `review`) without a pass that covers the
/// head: the code is what it judged, plus at most a clean merge of the base.
fn missing_verdict(
    facts: &Facts<'_>,
    head: &str,
    current: &Option<(String, bool)>,
    accept_clearance: bool,
) -> Result<Option<&'static str>, String> {
    if accept_clearance && cleared(facts, head).is_some() {
        return Ok(None);
    }
    for phase in ["verify", "review"] {
        if current
            .as_ref()
            .is_some_and(|(judged, passed)| judged == phase && *passed)
        {
            continue;
        }
        let Ok(verdict) = read_json::<Verdict>(&verdict_path(facts, phase)) else {
            return Ok(Some(phase));
        };
        if !covers(facts, &verdict.oid, head)? {
            return Ok(Some(phase));
        }
    }
    Ok(None)
}

/// Whether what was said about `judged` holds for `head`: the same code, plus
/// at most a clean merge of the base and the ticket's own notes.
pub fn covers(facts: &Facts<'_>, judged: &str, head: &str) -> Result<bool, String> {
    let own = own_dir(facts);
    // A judged commit is the ticket's own. When it is already on the base,
    // compare against the base from before the ticket landed.
    let base = facts_base(facts)?;
    let before = branch::base_before(facts.repo, judged, &base)?;
    Ok(changes_since(facts, &before, judged, head)?
        .iter()
        .all(|path| path.starts_with(&own)))
}

/// Whether a phase after triage ever ran on the ticket.
fn delivery_started(facts: &Facts<'_>) -> bool {
    runs::list(facts.paths, facts.instance).iter().any(|run| {
        run.ticket.as_deref() == Some(facts.ticket.id.as_str())
            && run.phase.as_deref().is_some_and(|phase| phase != "triage")
    })
}

pub(crate) fn own_dir(facts: &Facts<'_>) -> String {
    let root = facts.config.artifact_dir.trim_matches('/');
    format!("{root}/{}/", facts.ticket.id)
}

pub(crate) fn facts_base(facts: &Facts<'_>) -> Result<String, String> {
    branch::base_head(facts.repo, &facts.config.base_branch)
        .ok_or_else(|| "could not read the base branch".to_string())
}

fn waiting(reason: String) -> Route {
    Route {
        kind: RouteKind::Waiting {
            reason: format!("evidence unavailable: {reason}"),
        },
        reason: "evidence unavailable".to_string(),
    }
}

fn human(reason: String, label: &str, why: Why) -> Route {
    Route {
        kind: RouteKind::Human { reason, why },
        reason: label.to_string(),
    }
}

pub fn check(facts: &Facts<'_>, route: Route) -> Checked {
    let mut found = Found::default();
    let route = tell_what_was_tried(facts, check_inner(facts, route, &mut found));
    Checked {
        route,
        notes: found.notes,
        verdict: found.verdict,
        finished: found.finished,
        merge: found.merge,
        resumed: found.resumed,
    }
}

/// An attempt cap, whoever counted it, also says what each harness did.
fn tell_what_was_tried(facts: &Facts<'_>, route: Route) -> Route {
    let RouteKind::Human { reason, why } = &route.kind else {
        return route;
    };
    let capped = crate::sdlc::PHASES
        .iter()
        .find(|phase| reason.starts_with(&format!("{phase} reached the attempt cap")));
    let Some(phase) = capped.filter(|_| route.reason == "attempt-cap") else {
        return route;
    };
    let tried = runs::tried(
        facts.paths,
        facts.instance,
        &facts.ticket.id,
        phase,
        facts.ticket.answers_released(),
    );
    let mut reason = runs::with_tried(reason.clone(), tried);
    if let Some(errors) =
        runs::errors_of_phase(facts.paths, facts.instance, &facts.ticket.id, phase)
    {
        reason.push_str(&format!(". {}", errors.sentence(Some(&facts.ticket.id))));
        return human(reason, &route.reason, errors);
    }
    human(reason, &route.reason, why.clone())
}

fn check_inner(facts: &Facts<'_>, route: Route, found: &mut Found) -> Route {
    let ticket_id = facts.ticket.id.as_str();
    if let (Some(head), Ok(base)) = (facts.head, facts_base(facts)) {
        // Every later question needs a common history; waiting for one that
        // a force-push removed would never end.
        if branch::related(facts.repo, &base, head) == Ok(false) {
            return human(
                format!(
                    "the ticket branch shares no history with {}: its history was replaced",
                    facts.config.base_branch
                ),
                "history",
                Why::HistoryReplaced,
            );
        }
    }
    let mut route = route;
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
                Why::Unfollowable { step: step(&phase) },
            );
        }
        if (!named.is_empty() || finished) && !named.eq_ignore_ascii_case(ticket_id) {
            return human(
                format!(
                    "status.json names ticket '{named}', not {}",
                    facts.ticket.reference()
                ),
                "wrong ticket",
                Why::Unfollowable { step: step(&phase) },
            );
        }
        if finished && matches!(route.kind, RouteKind::Phase { .. } | RouteKind::Done) {
            match scope_violation(facts, status) {
                Ok(Some((violation, why))) => return human(violation, "scope", why),
                Ok(None) => {
                    found.finished = true;
                    if matches!(phase.as_str(), "verify" | "review") {
                        // A judge at work may still change its result, and a
                        // retry has not judged yet.
                        if live_run(facts, &phase).is_some() {
                            return Route {
                                kind: RouteKind::Waiting {
                                    reason: format!("{phase} is still running"),
                                },
                                reason: "running".to_string(),
                            };
                        }
                        let author = match reporter(facts, &phase) {
                            Ok(author) => author,
                            Err(reason) => return waiting(reason),
                        };
                        let passed = status.status.trim().eq_ignore_ascii_case("pass");
                        if let Some(run) = author.as_ref().filter(|_| passed) {
                            if let Err(reason) = authorized_judge(facts, &phase, run) {
                                return human(
                                    reason,
                                    "judge",
                                    Why::Judgment { step: step(&phase) },
                                );
                            }
                        }
                        // A judge that passes over an open finding has not
                        // resolved it: no receipt.
                        let open = open_blocking(status).map(|open| open.join(", "));
                        if author.is_none_or(|run| changed_after_run(facts, &phase, &run)) {
                            found.notes.extend(due(facts, &phase, "status.json was changed after the judge that wrote it had finished, so its result does not count. Judge the current code yourself"));
                            route = Route {
                                kind: RouteKind::Phase {
                                    phase: phase.clone(),
                                    takeover: false,
                                },
                                reason: format!(
                                    "the {phase} result changed after its run ended; judged again"
                                ),
                            };
                        } else {
                            found.verdict = Some((phase.clone(), passed && open.is_none()));
                            if let Some(open) = open.filter(|_| passed && phase == "verify") {
                                // The next judge writes its own findings, so
                                // this one would be lost.
                                found.notes.extend(due(facts, "build", &format!("verify passed with open findings ({open}). Fix them, push, and set next to verify")));
                                route = Route {
                                    kind: RouteKind::Phase {
                                        phase: "build".to_string(),
                                        takeover: false,
                                    },
                                    reason: format!("verify passed with open findings: {open}"),
                                };
                            }
                        }
                    }
                }
                Err(reason) => return waiting(reason),
            }
        }
    }
    if let Some(decided) = merge_route(facts, found) {
        if matches!(
            decided.kind,
            RouteKind::Human { .. } | RouteKind::Waiting { .. }
        ) {
            return decided;
        }
        route = decided;
    }
    // Before any status, only triage wrote to the branch: its lane is checked
    // here, or its edits would be the starting point of the next phase. The
    // branch of an agent's proposal may hold more from before triage, which
    // the scope check, looking only at what changed since, does not see. A
    // person's answer accepts exactly the head they were asked about.
    let accepted = facts.head.is_some() && facts.ticket.accepted_head.as_deref() == facts.head;
    let unjudged = facts.status.is_none_or(|status| {
        facts.ticket.is_proposal()
            && (status.phase.trim().eq_ignore_ascii_case("triage") || !delivery_started(facts))
    });
    if let (false, true, Some(head), RouteKind::Phase { phase, .. }) =
        (accepted, unjudged, facts.head, &route.kind)
    {
        let own = own_dir(facts);
        let changed = facts_base(facts).and_then(|base| {
            let fork = branch::merge_base(facts.repo, &base, head)
                .ok_or_else(|| "could not read the branch's fork".to_string())?;
            branch::changed_paths(facts.repo, &fork, head)
                .ok_or_else(|| "could not list the branch's changes".to_string())
        });
        match changed {
            Err(reason) => return waiting(reason),
            Ok(changed) => {
                let protected = |path: &String| {
                    let patterns = &facts.config.protected_paths;
                    patterns
                        .iter()
                        .any(|pattern| matches_protected(pattern, path))
                };
                if let Some(path) = changed
                    .iter()
                    .find(|path| !path.starts_with(&own) || protected(path))
                {
                    return human(
                        format!("the branch already changes {path} before {phase}{}; triage may change only {own}. Answering accepts the branch as it is at {}; to have the change gone, take it off the branch and push, then answer", if facts.status.is_none() { " and has no status.json" } else { "" }, short(head)),
                        "lane",
                        Why::ChangedEarly,
                    );
                }
            }
        }
    }
    let route = match &route.kind {
        RouteKind::Done => match facts.status {
            Some(status) => {
                // Ship closes only gated code: a pending gate runs first, a
                // red one sends the ticket back to build (within its cap).
                if status.phase.trim() == "ship" {
                    if let Err(reason) = current_policy(facts) {
                        return waiting(reason);
                    }
                }
                let gated = if status.phase.trim() == "ship" {
                    gate_route(facts, &route, "close", &mut found.notes)
                } else {
                    None
                };
                let phase = status.phase.trim().to_ascii_lowercase();
                let unread = facts.ticket.answers_recorded > status.answers_consumed;
                match gated {
                    Some(changed) => changed,
                    // A reply came while the last phase finished: that phase
                    // reads it before the ticket closes.
                    None if unread
                        && matches!(phase.as_str(), "ship" | "define")
                        && live_run(facts, &phase).is_none() =>
                    {
                        found.notes.extend(due(
                            facts,
                            &phase,
                            "an answer arrived after the result was written (see the note on it)",
                        ));
                        found.notes.push(format!(
                            "An answer arrived after {phase} reported its result. Read it, set `answers_consumed`, and report again, keeping what is still true (`merged_sha`, `split_into`). When the code is merged already, do not merge again; file a new ticket for any change the answer asks for."
                        ));
                        Route {
                            kind: RouteKind::Phase {
                                phase,
                                takeover: false,
                            },
                            reason: "an answer arrived after the last phase finished".to_string(),
                        }
                    }
                    None => match closure_proof(facts, status) {
                        Ok(()) => route,
                        // Ship is still at work: its merge may be landing.
                        Err(reason) if live_run(facts, "ship").is_some() => return waiting(reason),
                        Err(reason) => {
                            return human(
                                format!("closure unproven: {reason}"),
                                "closure",
                                Why::Unproven,
                            )
                        }
                    },
                }
            }
            None => route,
        },
        RouteKind::Phase { phase, .. } if phase == "verify" || phase == "ship" => {
            match gate_route(facts, &route, phase, &mut found.notes) {
                Some(changed) => changed,
                None if phase == "ship" => {
                    match ship_route(facts, &found.verdict, &mut found.notes) {
                        Some(changed) => changed,
                        None => route,
                    }
                }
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
        if let Some(reason) = no_judge(facts, phase) {
            return human(reason, NO_JUDGE, Why::Other);
        }
        let attempts = runs::attempts(
            facts.paths,
            facts.instance,
            ticket_id,
            phase,
            facts.ticket.answers_released(),
        );
        let cap = facts.config.limits.max_attempts;
        if attempts >= cap {
            return human(
                format!("{phase} reached the attempt cap: the factory started it {attempts} times since the latest answer (cap {cap})"),
                "attempt-cap",
                Why::TriesUsedUp {
                    step: step(phase),
                    tries: attempts,
                },
            );
        }
    }
    route
}

/// The label of a route to a person because nobody may judge the code.
/// `advance` holds the ticket on it: a repair counts once it is answered.
pub const NO_JUDGE: &str = "no-judge";

fn no_judge(facts: &Facts<'_>, phase: &str) -> Option<String> {
    let state = crate::state::load_instance(facts.paths, facts.instance).ok()?;
    let seat = crate::state::seat_for_role(&state, phase).ok()?;
    runs::no_judge(facts.paths, facts.instance, &seat, &facts.ticket.id, phase)
}

/// The line that makes `phase` due whatever `next` in `status.json` says.
fn due(facts: &Facts<'_>, phase: &str, why: &str) -> Option<String> {
    Some(due_line(phase, facts.head?, why))
}

pub fn due_line(phase: &str, head: &str, why: &str) -> String {
    format!(
        "Factory route: {phase} is due for {head} whatever status.json says next; this overrides the contract's due check: {why}."
    )
}

/// Closing reads the base as it is now, and only under the policy the gate
/// is asked about: a base that moved to another policy is decided afresh.
fn current_policy(facts: &Facts<'_>) -> Result<(), String> {
    let base = &facts.config.base_branch;
    if facts.head.is_none() {
        return Ok(());
    }
    if !branch::refresh_base(facts.repo, base) {
        return Err(format!("could not fetch {base} from origin"));
    }
    let now = gate::policy_at_base(facts.repo, base)
        .map_err(|error| format!("{error:#}"))?
        .map(|(policy, _)| policy)
        .unwrap_or_default();
    if gate::policy_digest(&now) != gate::policy_digest(facts.config) {
        return Err(format!("the gate policy on {base} just changed"));
    }
    Ok(())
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

/// The label of the route that asks a person about a merge.
pub const MERGE: &str = "merge";

/// What a ship that stopped at its merge waits for. The factory asks the
/// person itself, and decides anew each round: once nothing needs them, or
/// the code is on the base, ship is due without an answer. `None`: this is
/// about something else, and the route stands.
fn merge_route(facts: &Facts<'_>, found: &mut Found) -> Option<Route> {
    let (head, status) = (facts.head?, facts.status?);
    let is = |value: &str, wanted: &str| value.trim().eq_ignore_ascii_case(wanted);
    let blocked = is(&status.status, "blocked");
    if !is(&status.phase, "ship")
        || !(blocked || is(&status.status, "running"))
        || open_blocking(status).is_some()
        // An answer waits: ship reads it first, as after any question.
        || facts.ticket.answers_released() > status.answers_consumed
    {
        return None;
    }
    let clearance: Clearance = read_json(&verdict_path(facts, "cleared")).ok()?;
    // A question of its own is no wait for the merge, and no approval settles
    // it. Only the earlier version let ship ask about the merge itself.
    if blocked && clearance.person.is_some() && !status.questions.is_empty() {
        return None;
    }
    // One without a word on it is from a version that let ship ask.
    if !clearance.person.unwrap_or(blocked) {
        return None;
    }
    let due_again = |found: &mut Found, why: &str| {
        found.notes.extend(due(facts, "ship", why));
        found.resumed = true;
        Some(Route {
            kind: RouteKind::Phase {
                phase: "ship".to_string(),
                takeover: !blocked,
            },
            reason: why.to_string(),
        })
    };
    if !branch::code_equivalent(facts.repo, &clearance.oid, head, &own_dir(facts)) {
        // Judged again on the way to ship.
        return clearance
            .person
            .and_then(|_| due_again(found, "the code changed while its merge waited"));
    }
    let base = match facts_base(facts) {
        Ok(base) => base,
        Err(reason) => return Some(waiting(reason)),
    };
    match landing(facts, &clearance, &base) {
        Err(reason) => return Some(waiting(reason)),
        Ok(Landing::No) => {}
        Ok(_) => {
            return due_again(
                found,
                "the ticket is on the base already. Do not merge again; finish as after a merge",
            )
        }
    }
    let judged = crate::merging::judge(facts, &clearance.oid);
    if judged.needs_person() {
        let kinds = crate::merging::kinds(&judged.cases);
        found.merge = Some(Asked {
            commit: clearance.oid,
            cases: judged.cases,
        });
        return Some(human(
            format!("the merge needs a person: {kinds}"),
            MERGE,
            Why::Merge,
        ));
    }
    if !blocked {
        return None; // A takeover is due as it is.
    }
    due_again(found, "the merge needs no person any more")
}

/// Ship starts only on judged code: it may merge as soon as it runs.
fn ship_route(
    facts: &Facts<'_>,
    current: &Option<(String, bool)>,
    notes: &mut Vec<String>,
) -> Option<Route> {
    let head = facts.head?;
    if let Some(open) = facts.status.and_then(open_blocking) {
        return Some(human(
            format!(
                "status.json routes to ship with open blocker or major findings: {}",
                open.join(", ")
            ),
            "open findings",
            Why::OpenFindings { count: open.len() },
        ));
    }
    match missing_verdict(facts, head, current, true) {
        Err(reason) => Some(waiting(reason)),
        Ok(None) => None,
        Ok(Some(phase)) => {
            notes.push(format!(
                "Factory route: no {phase} pass on record covers the code at {head}. Verify is due for this head even though status.json routes to ship; this overrides the contract's due check. Judge the current code, then set next as usual."
            ));
            Some(Route {
                kind: RouteKind::Phase {
                    phase: "verify".to_string(),
                    takeover: false,
                },
                reason: format!("no {phase} pass covers {} before ship", short(head)),
            })
        }
    }
}

/// The ids of the open blocker and major findings.
pub(crate) fn open_blocking(status: &Status) -> Option<Vec<&str>> {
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
    (!open.is_empty()).then_some(open)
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
            Why::ChecksCannotRun,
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
            Why::ChecksCannotRun,
        )),
        GateState::Red { check, log } if check == "gate-error" => Some(human(
            format!(
                "the factory gate could not run at {} after {} tries{}",
                short(head),
                gate::MAX_JOB_ERRORS,
                log.map(|log| format!(" (log: {log})")).unwrap_or_default()
            ),
            "gate",
            Why::ChecksCannotRun,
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

pub(crate) fn short(oid: &str) -> &str {
    &oid[..oid.len().min(12)]
}

/// What closing a ticket from `status.json` requires.
fn closure_proof(facts: &Facts<'_>, status: &Status) -> Result<(), String> {
    if !status.ticket.trim().eq_ignore_ascii_case(&facts.ticket.id) {
        return Err("status.json does not name this ticket".to_string());
    }
    if let Some(open) = open_blocking(status) {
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

/// The judged head is on the base branch. Either the ticket's commits landed
/// there and nothing but its own artifacts came after, or `merged_sha` is a
/// base commit made after the branch forked whose content matches the head on
/// every path the branch changed (a squash or rebase merge).
fn merge_evidence(facts: &Facts<'_>, status: &Status) -> Result<(), String> {
    let base = &facts.config.base_branch;
    let Some(head) = facts.head else {
        return Err("no pushed ticket branch to prove the merge from".to_string());
    };
    let base_head = facts_base(facts)?;
    let clearance = cleared(facts, head).ok_or_else(|| {
        "the code being closed was never cleared for merging (`factory ship-check`)".to_string()
    })?;
    let own = own_dir(facts);
    // The newest of the branch's commits the base contains.
    let fork = branch::merge_base(facts.repo, &base_head, head)
        .ok_or_else(|| format!("the ticket branch shares no history with {base}"))?;
    let changed = branch::changed_paths(facts.repo, &fork, head)
        .ok_or_else(|| "could not list the branch's changes".to_string())?;
    if landed(facts, head, &base_head)? {
        return faithful_merge(facts, &fork, &base_head, &own)?.map_or(Ok(()), Err);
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
    if !branch::ancestry(facts.repo, &merged, &base_head)? {
        return Err(format!("merged_sha {} is not on {base}", short(&merged)));
    }
    if branch::ancestry(facts.repo, &merged, &fork)? {
        return Err(format!(
            "merged_sha {} predates the ticket branch",
            short(&merged)
        ));
    }
    let compared = merged_paths(changed, &own);
    if compared.is_empty() {
        return Err("the ticket branch changed nothing that could have been merged".to_string());
    }
    let touched = replayed_paths(facts, &clearance, &compared, &own)?;
    match branch::same_paths(facts.repo, &merged, head, &touched) {
        Some(true) => {
            // The end of the replay counts, unless the step saw it already.
            if seen_by_step(facts, &clearance).as_deref() != Some(merged.as_str())
                && !branch::changes_after(facts.repo, &merged, &base_head, &touched)?.is_empty()
            {
                return Err(format!(
                    "the ticket's paths changed on {base} after merged_sha {}, so it may not be the end of the merge",
                    short(&merged)
                ));
            }
            faithful_squash(facts, &clearance.base, &merged, head, &touched, &own)?
                .map_or(Ok(()), Err)
        }
        Some(false) => Err(format!(
            "the code at merged_sha {} differs from the gated head {} on the ticket's paths",
            short(&merged),
            short(head)
        )),
        None => Err("could not compare merged_sha with the head".to_string()),
    }
}

/// A squash or rebase merge brought in the ticket's change and nothing else.
/// From the base just before the first commit that touches one of the paths
/// the ticket's commits touched, a plain merge of the head must give exactly
/// what `merged` holds.
/// The base ship was cleared on bounds the search, so the integration never
/// vouches for itself. A commit that touches none of the ticket's paths and
/// lands before that point looks like anyone else's push and is not judged.
/// `Some`: why it is no such merge.
fn faithful_squash(
    facts: &Facts<'_>,
    cleared_base: &str,
    merged: &str,
    head: &str,
    ticket_paths: &[String],
    own: &str,
) -> Result<Option<String>, String> {
    let unreadable = || "could not read the merge on the base".to_string();
    if !branch::ancestry(facts.repo, cleared_base, merged)? {
        return Ok(Some(format!(
            "merged_sha {} does not contain the base ship was cleared on",
            short(merged)
        )));
    }
    let Some(first) = branch::first_change(facts.repo, cleared_base, merged, ticket_paths)? else {
        return Ok(Some(format!(
            "merged_sha {} did not bring the change in",
            short(merged)
        )));
    };
    let before = branch::rev_parse(facts.repo, &format!("{first}^1")).ok_or_else(unreadable)?;
    let fork = branch::merge_base(facts.repo, &before, head).ok_or_else(unreadable)?;
    let edited = branch::changed_beyond_merge(facts.repo, &fork, &before, head, merged)
        .ok_or_else(unreadable)?;
    Ok(edited
        .iter()
        .find(|path| !path.starts_with(own))
        .map(|path| {
            format!(
                "merged_sha {} changed {path} beyond merging the ticket branch",
                short(merged)
            )
        }))
}

/// The merge that landed `commit` is the plain merge of it: a merge that
/// resolved the ticket's change away, or edited it, proves nothing. `Some`:
/// what it changed beyond that.
fn faithful_merge(
    facts: &Facts<'_>,
    commit: &str,
    base_head: &str,
    own: &str,
) -> Result<Option<String>, String> {
    let unreadable = || "could not read the merge on the base".to_string();
    let Some(landing) = branch::landed_by(facts.repo, commit, base_head)? else {
        return Ok(None); // The base's head is the commit itself.
    };
    let before = branch::rev_parse(facts.repo, &format!("{landing}^1")).ok_or_else(unreadable)?;
    if before == commit {
        return Ok(None); // Fast-forwarded: the commit is on the base's line.
    }
    let fork = branch::merge_base(facts.repo, &before, commit).ok_or_else(unreadable)?;
    let edited = branch::changed_beyond_merge(facts.repo, &fork, &before, commit, &landing)
        .ok_or_else(unreadable)?;
    Ok(edited
        .iter()
        .find(|path| !path.starts_with(own))
        .map(|path| {
            format!(
                "the merge {} changed {path} beyond merging the ticket branch",
                short(&landing)
            )
        }))
}

fn split_evidence(facts: &Facts<'_>, status: &Status) -> Result<(), String> {
    if run_series(facts, "define").is_empty() {
        return Err("the factory has no define run on record".to_string());
    }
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

pub(crate) fn matches_protected(pattern: &str, path: &str) -> bool {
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

/// A pass counts only from the judge the factory assigned: the router queued
/// the item, a seat of that role ran it, and its model family is not the one
/// that built the code. The phase label alone proves none of this: any seat
/// can file an item with it.
fn authorized_judge(facts: &Facts<'_>, phase: &str, run: &runs::Run) -> Result<(), String> {
    let refused = |why: String| format!("the {phase} pass of {} does not count: {why}", run.id);
    let item = crate::queue::get_item(facts.paths, facts.instance, &run.item)
        .map_err(|_| refused("its queue item is gone".to_string()))?;
    if item.source.as_deref() != Some(crate::sdlc::ROUTER_SOURCE) {
        return Err(refused("the router did not queue it".to_string()));
    }
    let state = crate::state::load_instance(facts.paths, facts.instance)
        .map_err(|_| refused("the instance record is unreadable".to_string()))?;
    let seat = |address: &str| state.seats.iter().find(|seat| seat.address == address);
    if !seat(&run.seat).is_some_and(|seat| seat.role == phase || seat.member == phase) {
        return Err(refused(format!("{} is not a {phase} seat", run.seat)));
    }
    // Only the records say what ran: the seat may have changed since.
    let built = runs::builder(facts.paths, facts.instance, &facts.ticket.id)
        .map_err(|why| refused(format!("{why}. Repair or restore that record")))?;
    match (built, run.harness()) {
        (Some(_), Err(why)) => Err(refused(format!("its record {why}"))),
        (Some((author, _)), Ok(judge)) if author == judge => Err(refused(format!(
            "it ran on the same model family as the build ({judge})"
        ))),
        _ => Ok(()),
    }
}

/// The latest unbroken series of `phase` runs for the ticket, oldest first.
/// Runs that follow each other without another phase between them are one
/// piece of work: no result was accepted in between, so what an earlier one
/// pushed (then blocked, stalled, or died) is still unchecked. A run whose
/// session never started did nothing.
fn run_series(facts: &Facts<'_>, phase: &str) -> Vec<runs::Run> {
    let mut series: Vec<runs::Run> = runs::list(facts.paths, facts.instance)
        .into_iter()
        .filter(|run| {
            run.ticket.as_deref() == Some(facts.ticket.id.as_str())
                && run.phase.is_some()
                && run.outcome.as_deref() != Some("launch-failed")
        })
        .rev()
        .skip_while(|run| run.phase.as_deref() != Some(phase))
        .take_while(|run| run.phase.as_deref() == Some(phase))
        .collect();
    series.reverse();
    series
}

/// What the finished phase itself changed: the paths where the head differs
/// from what merging the base's new commits into the run's start would give.
/// A rebase or merge from the base during the phase brings in other work;
/// that is not the phase's change, but an edit made on top of it is, even one
/// that puts a file back to its base content.
fn phase_changes(facts: &Facts<'_>, from: &str, head: &str) -> Result<Vec<String>, String> {
    let base_head = facts_base(facts)?;
    // Once the branch was merged, its own commits are on the base too: look
    // at the base from before that, or they would pass for others' work.
    let shared = branch::merge_base(facts.repo, &base_head, head)
        .ok_or_else(|| "could not read the head's fork".to_string())?;
    let before = branch::base_before(facts.repo, &shared, &base_head)?;
    let base = if before == shared { base_head } else { before };
    changes_since(facts, &base, from, head)
}

fn changes_since(
    facts: &Facts<'_>,
    base_head: &str,
    from: &str,
    head: &str,
) -> Result<Vec<String>, String> {
    let repo = facts.repo;
    let unreadable = |what: &str| format!("could not read {what} to compare the code");
    let fork_start =
        branch::merge_base(repo, base_head, from).ok_or_else(|| unreadable("the run's fork"))?;
    let fork_head =
        branch::merge_base(repo, base_head, head).ok_or_else(|| unreadable("the head's fork"))?;
    if fork_start == fork_head {
        return branch::changed_paths(repo, from, head)
            .ok_or_else(|| unreadable("the phase's diff"));
    }
    branch::changed_beyond_merge(repo, &fork_start, from, &fork_head, head)
        .ok_or_else(|| unreadable("the base integration"))
}

/// A run that reported another phase's result: the ticket's latest run is of
/// another phase, and the reported result was not there when it started.
fn misreported(facts: &Facts<'_>, phase: &str) -> Result<Option<String>, String> {
    let Some(latest) = runs::list(facts.paths, facts.instance)
        .into_iter()
        .rfind(|run| {
            run.ticket.as_deref() == Some(facts.ticket.id.as_str())
                && run.phase.is_some()
                && run.outcome.as_deref() != Some("launch-failed")
        })
        .filter(|run| run.phase.as_deref() != Some(phase))
    else {
        return Ok(None);
    };
    // Unchanged since that run started, it is the predecessor's result still
    // standing. Any edit, a finding closed included, is this run's doing.
    if let (Some(start), Some(head)) = (&latest.start_sha, facts.head) {
        if branch::rev_parse(facts.repo, &format!("{start}^{{commit}}")).is_none() {
            return Err("could not read the latest run's start".to_string());
        }
        let file = format!("{}status.json", own_dir(facts));
        let before = branch::show_at(facts.repo, start, &file);
        if before.is_some() && before == branch::show_at(facts.repo, head, &file) {
            return Ok(None);
        }
    }
    Ok(Some(format!(
        "{} is a {} run but reported a {phase} result",
        latest.id,
        latest.phase.as_deref().unwrap_or("different")
    )))
}

/// A phase before ship whose branch is on the base already: the base as it
/// was when the phase started. The base now holds the phase's own edits, so
/// they would pass for others' work.
fn early_landing(
    facts: &Facts<'_>,
    lane_phase: bool,
    series: &[runs::Run],
) -> Result<Option<String>, String> {
    let Some(before) = series.first().and_then(|run| run.base_sha.clone()) else {
        return Ok(None);
    };
    let file = format!("{}status.json", own_dir(facts));
    let landed = lane_phase
        && branch::show_at(facts.repo, &facts_base(facts)?, &file).is_some()
        && branch::show_at(facts.repo, &before, &file).is_none();
    Ok(landed.then_some(before))
}

/// The first change outside the finished phase's lane, as a reason line and
/// its facts.
///
/// - No phase may touch a `protected_paths` entry.
/// - No phase may touch another ticket's artifact directory.
/// - Phases other than build and ship (triage included) write only their own
///   artifact directory, checked from the head their run started at.
/// - Every result needs a run of that phase on record, and only that run may
///   report it.
///
/// `Err`: git could not answer; the router waits rather than guess.
fn scope_violation(facts: &Facts<'_>, status: &Status) -> Result<Option<(String, Why)>, String> {
    let Some(head) = facts.head else {
        return Ok(None);
    };
    let phase = status.phase.trim().to_ascii_lowercase();
    let lane_phase = !matches!(phase.as_str(), "build" | "ship");
    let unreported = || Why::Unfollowable { step: step(&phase) };
    let outside = || Why::OutsideLane { step: step(&phase) };
    let series = run_series(facts, &phase);
    if series.is_empty() {
        return Ok(Some((
            format!("{phase} reported a result but the factory has no run of it on record"),
            unreported(),
        )));
    }
    if let Some(reason) = misreported(facts, &phase)? {
        return Ok(Some((reason, unreported())));
    }
    // Checked from where the series began, so a retry never hides what the
    // run before it pushed. One that began before the branch existed owns the
    // whole branch.
    let from = match series.first().and_then(|run| run.start_sha.clone()) {
        Some(start) => start,
        None => {
            let base = facts_base(facts)?;
            branch::merge_base(facts.repo, &base, head)
                .ok_or_else(|| "could not read the branch's fork".to_string())?
        }
    };
    match branch::commit_exists(facts.repo, &from) {
        None => return Err("could not read the run's start".to_string()),
        Some(false) => {
            return Ok(Some((
                format!(
                    "the branch's history was replaced: {}, where {phase} started, is gone",
                    short(&from)
                ),
                Why::HistoryReplaced,
            )))
        }
        Some(true) => {}
    }
    if !branch::related(facts.repo, &facts_base(facts)?, &from)? {
        return Ok(Some((
            format!(
                "the history was replaced since {phase} started at {}",
                short(&from)
            ),
            Why::HistoryReplaced,
        )));
    }
    let changed = match early_landing(facts, lane_phase, &series)? {
        // Compared with the base from before this work was on it.
        Some(base) => {
            let from = match series.first().and_then(|run| run.start_sha.clone()) {
                Some(start) => start,
                None => branch::merge_base(facts.repo, &base, head)
                    .ok_or_else(|| "could not read the branch's fork".to_string())?,
            };
            changes_since(facts, &base, &from, head)?
        }
        None => phase_changes(facts, &from, head)?,
    };
    let root = facts.config.artifact_dir.trim_matches('/');
    let own = format!("{root}/{}/", facts.ticket.id);
    for path in &changed {
        if let Some(pattern) = facts
            .config
            .protected_paths
            .iter()
            .find(|pattern| matches_protected(pattern, path))
        {
            return Ok(Some((
                format!("{phase} changed protected path {path} (protected: {pattern})"),
                outside(),
            )));
        }
        if let Some(rest) = path.strip_prefix(&format!("{root}/")) {
            if rest.contains('/') && !path.starts_with(&own) {
                return Ok(Some((
                    format!("{phase} changed another ticket's artifacts: {path}"),
                    outside(),
                )));
            }
        }
        if lane_phase && !path.starts_with(&own) {
            return Ok(Some((
                format!("{phase} may change only {own}, but changed {path}"),
                outside(),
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
