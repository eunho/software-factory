//! Bringing the project's checkout up to date before a triage run, so triage
//! judges a ticket against the remote base's current code. Only a
//! fast-forward of the checked-out base branch ever changes the checkout.

use crate::branch;
use crate::queue::QueueItem;
use crate::state::FactoryPaths;
use crate::tickets::Ticket;
use crate::util::FileLock;
use std::path::Path;
use std::time::{Duration, Instant};

/// The most one update takes, under the 60 seconds a triage start may lose.
const UPDATE_LIMIT: Duration = Duration::from_secs(55);
/// Kept back from the remote calls, to read the state after them.
const LOCAL_RESERVE: Duration = Duration::from_secs(5);
/// A fast-forward starts only with this much time left, so it is not cut off
/// while it writes files.
const MERGE_MINIMUM: Duration = Duration::from_secs(20);

/// Why the checkout may be behind, and what to read instead.
struct Note {
    reason: &'static str,
    /// The base branch, when it could be resolved.
    base: Option<String>,
    /// The remote base commit, when one is known.
    commit: Option<String>,
    /// The commit is from an earlier fetch: the remote was not read now.
    stale: bool,
}

pub(crate) fn starts_triage(item: &QueueItem) -> bool {
    item.phase.as_deref() == Some("triage") && item.ticket.is_some()
}

/// Update the checkout for the triage run that is about to start. It never
/// fails the start: what goes wrong leaves the checkout as it is.
pub(crate) fn before_triage(paths: &FactoryPaths, instance: &str, item: &QueueItem) {
    let deadline = Instant::now() + UPDATE_LIMIT;
    let Some(ticket) = item
        .ticket
        .as_deref()
        .and_then(|id| crate::tickets::load_ticket(paths, instance, id).ok())
    else {
        return;
    };
    // One update at a time: two would contend for the index, and the loser
    // would report a checkout the winner then brought up to date.
    let _lock = FileLock::acquire(
        &paths.instance_dir(instance).join("checkout.lock"),
        UPDATE_LIMIT,
        "checkout update",
    )
    .ok();
    let _scope = branch::update_scope(deadline);
    let _note = update(&ticket, deadline);
}

/// Fast-forward the checkout where that is safe. `None`: it is current, or
/// there is no remote base to be behind.
fn update(ticket: &Ticket, deadline: Instant) -> Option<Note> {
    let repo = Path::new(&ticket.repo);
    // A directory that is not a git repository has nothing to update.
    if !repo.ancestors().any(|dir| dir.join(".git").exists()) || !branch::has_origin(repo) {
        return None;
    }
    let reserve = LOCAL_RESERVE.min(deadline.saturating_duration_since(Instant::now()) / 4);
    let (base, fetched) = {
        let _remote = branch::update_scope(deadline - reserve);
        match crate::sdlc::ticket_base(ticket) {
            Ok(base) => {
                let fetched = branch::fetch_branch(repo, &base);
                (Ok(base), fetched)
            }
            Err(_) => (Err(()), false),
        }
    };
    let Ok(base) = base else {
        let base = last_known_base(repo);
        return Some(Note {
            reason: "the base branch could not be resolved",
            commit: base
                .as_deref()
                .and_then(|base| branch::base_head(repo, base)),
            base,
            stale: true,
        });
    };
    let commit = branch::base_head(repo, &base);
    let note = |reason, stale| {
        Some(Note {
            reason,
            base: Some(base.clone()),
            commit: commit.clone(),
            stale,
        })
    };
    if !fetched {
        return note("the remote could not be read", true);
    }
    let Some(target) = commit.as_deref() else {
        return note("the checkout could not be read", false);
    };
    if is_current(repo, &base, target) {
        return None;
    }
    let reason = match why_not(repo, &base, target) {
        Some(reason) => reason,
        None => {
            if deadline.saturating_duration_since(Instant::now()) >= MERGE_MINIMUM {
                // Its result is read from the checkout below, not from here.
                let _ = branch::git_run(
                    repo,
                    &[
                        "merge",
                        "--ff-only",
                        "--no-squash",
                        "--no-autostash",
                        "--no-overwrite-ignore",
                        "--quiet",
                        target,
                    ],
                );
            }
            "the fast-forward did not complete"
        }
    };
    if is_current(repo, &base, target) {
        return None;
    }
    note(reason, false)
}

/// The base as the last fetch left it, for a note when it cannot be resolved.
fn last_known_base(repo: &Path) -> Option<String> {
    let head = read(
        repo,
        &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    )?;
    let default = head.strip_prefix("refs/remotes/origin/")?.to_string();
    let configured = branch::base_head(repo, &default)
        .and_then(|head| branch::show_at(repo, &head, crate::sdlc::CONFIG_RELATIVE))
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| Some(config.get("base_branch")?.as_str()?.to_string()));
    Some(configured.unwrap_or(default))
}

fn read(repo: &Path, args: &[&str]) -> Option<String> {
    branch::git_output(repo, args).map(|out| String::from_utf8_lossy(&out).trim().to_string())
}

fn on_branch(repo: &Path, base: &str) -> bool {
    read(repo, &["symbolic-ref", "--quiet", "HEAD"])
        .is_some_and(|head| head == format!("refs/heads/{base}"))
}

fn is_current(repo: &Path, base: &str, target: &str) -> bool {
    on_branch(repo, base) && branch::rev_parse(repo, "HEAD").as_deref() == Some(target)
}

/// Why the checkout must stay where it is; `None`: it may be fast-forwarded.
fn why_not(repo: &Path, base: &str, target: &str) -> Option<&'static str> {
    const UNREADABLE: &str = "the checkout could not be read";
    if !on_branch(repo, base) {
        return Some("the checkout is on another branch or its head is detached");
    }
    let mut args = vec!["rev-parse"];
    for state in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
    ] {
        args.extend(["--git-path", state]);
    }
    let Some(states) = read(repo, &args) else {
        return Some(UNREADABLE);
    };
    if states.lines().any(|path| repo.join(path).exists()) {
        return Some("a merge, rebase, cherry-pick, or revert is in progress");
    }
    match read(
        repo,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
        ],
    ) {
        None => return Some(UNREADABLE),
        Some(changes) if !changes.is_empty() => {
            return Some("the checkout has uncommitted changes to tracked files")
        }
        Some(_) => {}
    }
    match branch::ancestry(repo, "HEAD", target) {
        Ok(true) => None,
        Ok(false) => Some("the checkout has commits the remote base does not have"),
        Err(_) => Some(UNREADABLE),
    }
}
