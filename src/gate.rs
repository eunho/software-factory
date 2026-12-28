//! The factory's own deterministic gate.
//!
//! A seat can run `factory gate` as a tool, but the router does not trust a
//! seat's word that the gate passed. Before verify or ship, the dispatcher
//! runs the gate itself, on the exact pushed commit of the ticket branch, in
//! a detached worktree the factory owns, with the gate policy (commands and
//! limits) read from `origin/<base>:docs/sdlc/config.json` so a ticket branch
//! cannot weaken its own checks. A missing policy fails closed. Results are
//! recorded per commit: `instances/<i>/gates/<ticket>/<oid>.json`.

use crate::branch;
use crate::sdlc::{run_one_command_with, ProjectConfig, CONFIG_RELATIVE};
use crate::state::FactoryPaths;
use crate::util::{is_safe_name, now_iso, read_json, write_json, write_text, FileLock};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GateRecord {
    pub ticket: String,
    pub oid: String,
    pub passed: bool,
    /// The first failing check (`typecheck`, `lint`, `test`), or `policy`
    /// when no gate policy could be read from the base branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_check: Option<String>,
    /// Log of the failing check, under the instance directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    /// Where the policy came from, e.g. `origin/main@<oid>`.
    pub policy: String,
    /// `policy_digest` of the commands the gate ran with. A record made
    /// under other commands does not count.
    #[serde(default)]
    pub policy_digest: String,
    /// For a gate that could not run (`gate-error`): the ticket's answer
    /// count it was tried under. A later answer may have fixed the cause, so
    /// the record stops counting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<u32>,
    pub checks: Vec<String>,
    pub at: String,
}

fn gates_dir(paths: &FactoryPaths, instance: &str, ticket: &str) -> PathBuf {
    paths.instance_dir(instance).join("gates").join(ticket)
}

fn record_path(paths: &FactoryPaths, instance: &str, ticket: &str, oid: &str) -> PathBuf {
    gates_dir(paths, instance, ticket).join(format!("{oid}.json"))
}

pub fn record_for(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    oid: &str,
) -> Option<GateRecord> {
    if !is_safe_name(ticket) || !is_safe_name(oid) {
        return None;
    }
    read_json::<GateRecord>(&record_path(paths, instance, ticket, oid))
        .ok()
        .filter(|record| {
            record.failed_check.as_deref() != Some("gate-error")
                || record.answers.unwrap_or(0) == answers(paths, instance, ticket)
        })
}

fn answers(paths: &FactoryPaths, instance: &str, ticket: &str) -> u32 {
    crate::tickets::load_ticket(paths, instance, ticket)
        .map(|ticket| ticket.answers_recorded)
        .unwrap_or(0)
}

fn records(paths: &FactoryPaths, instance: &str, ticket: &str) -> Vec<GateRecord> {
    fs::read_dir(gates_dir(paths, instance, ticket))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| read_json::<GateRecord>(&entry.path()).ok())
        .collect()
}

/// What the router needs to know about the gate for one ticket head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateState {
    /// A passing gate ran on this head, or on one with the same code (only
    /// the ticket's artifact directory differs).
    Green { oid: String },
    /// The gate failed on this head.
    Red { check: String, log: Option<String> },
    /// No gate has run on this head yet.
    Pending,
}

pub fn state_for(
    paths: &FactoryPaths,
    instance: &str,
    repo: &Path,
    ticket: &str,
    head: &str,
    policy: &ProjectConfig,
) -> GateState {
    let digest = policy_digest(policy);
    let artifact_dir = policy.artifact_dir.as_str();
    if let Some(record) =
        record_for(paths, instance, ticket, head).filter(|record| record.policy_digest == digest)
    {
        return if record.passed {
            GateState::Green { oid: record.oid }
        } else {
            GateState::Red {
                check: record.failed_check.unwrap_or_else(|| "gate".to_string()),
                log: record.log,
            }
        };
    }
    // Phases after build push artifacts only (verify notes, review findings).
    // A gate that passed on an earlier commit with the same code still holds.
    let artifacts = format!("{}/{ticket}", artifact_dir.trim_matches('/'));
    records(paths, instance, ticket)
        .into_iter()
        .filter(|record| record.passed && record.policy_digest == digest)
        .find(|record| branch::code_equivalent(repo, &record.oid, head, &artifacts))
        .map(|record| GateState::Green { oid: record.oid })
        .unwrap_or(GateState::Pending)
}

/// The record that makes a head green.
pub fn green_record(
    paths: &FactoryPaths,
    instance: &str,
    repo: &Path,
    ticket: &str,
    head: &str,
    policy: &ProjectConfig,
) -> Option<GateRecord> {
    match state_for(paths, instance, repo, ticket, head, policy) {
        GateState::Green { oid } => record_for(paths, instance, ticket, &oid),
        _ => None,
    }
}

/// The gate policy: the config at the base branch's current head, without
/// fetching (the job fetches first), and the
/// `<base>@<oid>` it came from. `None`: the base has no config file.
pub fn policy_at_base(repo: &Path, base: &str) -> Result<Option<(ProjectConfig, String)>> {
    let Some(oid) = branch::base_head(repo, base) else {
        bail!("base branch '{base}' not found");
    };
    let Some(text) = branch::show_at(repo, &oid, CONFIG_RELATIVE) else {
        return Ok(None);
    };
    let config: ProjectConfig = serde_json::from_str(&text)
        .with_context(|| format!("parse {CONFIG_RELATIVE} on {base}"))?;
    Ok(Some((config, format!("{base}@{oid}"))))
}

/// A short digest of the gate commands and limits a policy runs with, so a
/// record made under another policy is not reused.
pub fn policy_digest(policy: &ProjectConfig) -> String {
    crate::util::hash_str(&format!(
        "{:?}|{}",
        policy.commands, policy.limits.run_minutes
    ))
}

/// Gate jobs this process is running, so a tick does not start a second one.
static RUNNING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn mark_running(key: &str) -> bool {
    let mut guard = RUNNING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard
        .get_or_insert_with(HashSet::new)
        .insert(key.to_string())
}

fn clear_running(key: &str) {
    let mut guard = RUNNING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(set) = guard.as_mut() {
        set.remove(key);
    }
}

/// Start a gate job on a background thread unless one is already running for
/// this ticket head. The thread advances the ticket when it finishes.
pub fn spawn_job(paths: &FactoryPaths, instance: &str, ticket: &str, head: &str) -> bool {
    let key = format!("{instance}/{ticket}/{head}");
    if !mark_running(&key) {
        return false;
    }
    let paths = paths.clone();
    let instance = instance.to_string();
    let ticket = ticket.to_string();
    let head = head.to_string();
    std::thread::spawn(move || {
        let result = run_job(&paths, &instance, &ticket, &head);
        if let Err(error) = &result {
            let _ = crate::state::emit_event(
                &paths,
                crate::state::NewEvent {
                    event: "gate-error",
                    instance: Some(&instance),
                    ticket: Some(&ticket.to_ascii_uppercase()),
                    message: &format!(
                        "{} gate could not run: {error}",
                        ticket.to_ascii_uppercase()
                    ),
                    ..crate::state::NewEvent::default()
                },
            );
        }
        clear_running(&key);
        // A recorded result, or a failure recorded after the retries, moves
        // the ticket on.
        if result.is_ok() || job_errors(&paths, &instance, &ticket, &head) >= MAX_JOB_ERRORS {
            let _ = crate::sdlc::advance_ticket(&paths, &instance, &ticket, false);
        }
    });
    true
}

/// How many times the gate may fail to run on one head (a checkout error, a
/// missing tool) before the failure is recorded and a person is asked.
pub const MAX_JOB_ERRORS: u32 = 3;

fn errors_path(paths: &FactoryPaths, instance: &str, ticket: &str, head: &str) -> PathBuf {
    gates_dir(paths, instance, ticket).join(format!("{head}.errors"))
}

/// Times the gate failed to run on `head` since the latest answer.
pub fn job_errors(paths: &FactoryPaths, instance: &str, ticket: &str, head: &str) -> u32 {
    if !is_safe_name(ticket) || !is_safe_name(head) {
        return 0;
    }
    fs::read_to_string(errors_path(paths, instance, ticket, head))
        .ok()
        .filter(|text| {
            text.lines().nth(2).and_then(|line| line.parse().ok())
                == Some(answers(paths, instance, ticket))
        })
        .and_then(|text| {
            text.lines()
                .next()
                .and_then(|line| line.trim().parse().ok())
        })
        .unwrap_or(0)
}

/// Run the gate on `head` and record the result. Holds a per-ticket lock so
/// two processes never share the gate worktree. A job that cannot run is
/// counted; after `MAX_JOB_ERRORS` the failure is recorded (failed check
/// `gate-error`), which the router sends to a person instead of retrying
/// every tick.
pub fn run_job(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    head: &str,
) -> Result<GateRecord> {
    if !is_safe_name(ticket) || !is_safe_name(head) {
        bail!("invalid gate job {ticket}@{head}");
    }
    let dir = gates_dir(paths, instance, ticket);
    fs::create_dir_all(&dir)?;
    // Another process running this ticket's gate is busy, not broken: the
    // job is not counted and the next tick asks again. Counting and
    // recording happen under the lock, so only the owner publishes.
    let _lock = FileLock::acquire(&dir.join(".lock"), Duration::from_secs(5), "gate")
        .context("the gate is busy in another process; retried next tick")?;
    // A failure counts toward the answers it started under: an answer that
    // arrives meanwhile starts a fresh count.
    let generation = answers(paths, instance, ticket);
    match run_job_once(paths, instance, ticket, head) {
        Ok(record) => {
            let _ = fs::remove_file(errors_path(paths, instance, ticket, head));
            Ok(record)
        }
        Err(error) if is_safe_name(ticket) && is_safe_name(head) => {
            let digest = crate::tickets::load_ticket(paths, instance, ticket)
                .ok()
                .and_then(|loaded| crate::sdlc::ticket_config(&loaded).ok())
                .map(|config| policy_digest(&config))
                .unwrap_or_default();
            // Tries count per policy: another policy is another job.
            let path = errors_path(paths, instance, ticket, head);
            let earlier = fs::read_to_string(&path)
                .is_ok_and(|text| text.lines().nth(1) == Some(digest.as_str()))
                && generation == answers(paths, instance, ticket);
            let count = if earlier {
                job_errors(paths, instance, ticket, head) + 1
            } else {
                1
            };
            let _ = write_text(
                &path,
                &format!("{count}\n{digest}\n{generation}\n{error:#}\n"),
            );
            // A result under this policy stands; one under another does not.
            let settled = record_for(paths, instance, ticket, head)
                .is_some_and(|record| record.policy_digest == digest);
            if count >= MAX_JOB_ERRORS && !settled {
                let record = GateRecord {
                    ticket: ticket.to_string(),
                    oid: head.to_string(),
                    passed: false,
                    failed_check: Some("gate-error".to_string()),
                    log: Some(path.display().to_string()),
                    policy: "unrun".to_string(),
                    policy_digest: digest,
                    answers: Some(generation),
                    checks: Vec::new(),
                    at: now_iso(),
                };
                write_json(&record_path(paths, instance, ticket, head), &record)?;
            }
            Err(error)
        }
        Err(error) => Err(error),
    }
}

fn run_job_once(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    head: &str,
) -> Result<GateRecord> {
    if !is_safe_name(ticket) || !is_safe_name(head) {
        bail!("invalid gate job {ticket}@{head}");
    }
    let dir = gates_dir(paths, instance, ticket);
    let loaded = crate::tickets::load_ticket(paths, instance, ticket)?;
    let repo = PathBuf::from(&loaded.repo);
    // The digest the router will look for: the ticket's policy as the base
    // branch holds it now.
    let digest = crate::sdlc::ticket_config(&loaded)
        .map(|config| policy_digest(&config))
        .unwrap_or_default();
    let base = crate::sdlc::ticket_base(&loaded)?;
    if let Some(record) =
        record_for(paths, instance, ticket, head).filter(|record| record.policy_digest == digest)
    {
        return Ok(record);
    }
    // A fetch that fails is an error to retry, not a verdict on the policy.
    if !branch::refresh_base(&repo, &base) {
        bail!("could not fetch {base} from origin");
    }
    let found = policy_at_base(&repo, &base).and_then(|found| {
        found.ok_or_else(|| {
            anyhow::anyhow!("{CONFIG_RELATIVE} is missing on {base}; the gate fails closed")
        })
    });
    let record = match found {
        Err(error) => {
            let log = dir.join(format!("{head}-policy.log"));
            write_text(&log, &format!("{error:#}\n"))?;
            GateRecord {
                ticket: ticket.to_string(),
                oid: head.to_string(),
                passed: false,
                failed_check: Some("policy".to_string()),
                log: Some(log.display().to_string()),
                policy: format!("{base} (unreadable)"),
                policy_digest: digest.clone(),
                answers: None,
                checks: Vec::new(),
                at: now_iso(),
            }
        }
        Ok((policy, source)) => {
            let mut record =
                run_in_worktree(paths, instance, &repo, ticket, head, &policy, source)?;
            record.policy_digest = policy_digest(&policy);
            record
        }
    };
    write_json(&record_path(paths, instance, ticket, head), &record)?;
    let reference = ticket.to_ascii_uppercase();
    crate::state::emit_event(
        paths,
        crate::state::NewEvent {
            event: if record.passed {
                "gate-green"
            } else {
                "gate-red"
            },
            instance: Some(instance),
            ticket: Some(&reference),
            detail: record.failed_check.as_deref(),
            message: &format!(
                "{reference} gate {} at {}",
                if record.passed { "green" } else { "red" },
                &head[..head.len().min(12)]
            ),
            ..crate::state::NewEvent::default()
        },
    )?;
    Ok(record)
}

/// The running gate job of a ticket, persisted so a restart can find what a
/// crashed owner left: its process group and its worktree.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct JobFile {
    pid: u32,
    #[serde(default)]
    pgid: Option<u32>,
    /// When the check's process started: ids are reused, this pair is not.
    #[serde(default)]
    started: Option<String>,
    worktree: String,
}

fn job_path(paths: &FactoryPaths, instance: &str, ticket: &str) -> PathBuf {
    gates_dir(paths, instance, ticket).join("job.json")
}

/// Under the ticket's gate lock: stop what a dead owner's job left running
/// (its check's process group) and remove its worktree. An error keeps the
/// job on record: what may still run is neither replaced nor forgotten.
fn reconcile_previous_job(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    repo: &Path,
) -> Result<()> {
    let path = job_path(paths, instance, ticket);
    let job = match fs::read_to_string(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
        // A record cut off by a crash names nothing to stop.
        Ok(text) => serde_json::from_str::<JobFile>(&text).unwrap_or_default(),
    };
    // This process holds the gate lock, so the job's owner is gone or gave
    // up. Its check is stopped unless its id now names another process (a
    // group id is never reused while a member lives, so a leader known to be
    // missing does not make the group someone else's).
    #[cfg(unix)]
    if let Some(pgid) = job.pgid {
        let started = crate::supervise::process_started(pgid)
            .context("cannot tell whether an earlier gate check still runs")?;
        if started.is_none() || started == job.started {
            stop_group(pgid)?;
        }
    }
    if !job.worktree.is_empty() {
        let _ = branch::git_output(repo, &["worktree", "remove", "--force", &job.worktree]);
        let _ = fs::remove_dir_all(&job.worktree);
    }
    let _ = branch::git_output(repo, &["worktree", "prune"]);
    let _ = fs::remove_file(&path);
    Ok(())
}

/// Kill a process group and wait until it is gone.
#[cfg(unix)]
pub(crate) fn stop_group(pgid: u32) -> Result<()> {
    let signal = |name: &str| {
        std::process::Command::new("kill")
            .args([name, &format!("-{pgid}")])
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .context("run kill")
    };
    for _ in 0..50 {
        // Fails once no member is left.
        if !signal("-KILL")? {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
        // Only the exited leader, not yet collected by its parent, remains.
        if crate::supervise::group_is_gone(pgid)? {
            return Ok(());
        }
    }
    bail!("process group {pgid} did not stop")
}

fn run_in_worktree(
    paths: &FactoryPaths,
    instance: &str,
    repo: &Path,
    ticket: &str,
    head: &str,
    policy: &ProjectConfig,
    source: String,
) -> Result<GateRecord> {
    reconcile_previous_job(paths, instance, ticket, repo)?;
    // A worktree of its own per job: a check a crashed owner left running
    // never shares a directory with this one.
    let worktree = paths
        .instance_dir(instance)
        .join("gate-worktrees")
        .join(format!(
            "{ticket}-{}-{}",
            std::process::id(),
            &head[..head.len().min(12)]
        ));
    let worktree_arg = worktree.display().to_string();
    if worktree.exists() {
        let _ = branch::git_output(repo, &["worktree", "remove", "--force", &worktree_arg]);
        let _ = fs::remove_dir_all(&worktree);
    }
    let _ = branch::git_output(repo, &["worktree", "prune"]);
    let job_file = job_path(paths, instance, ticket);
    let mut job = JobFile {
        pid: std::process::id(),
        pgid: None,
        started: None,
        worktree: worktree_arg.clone(),
    };
    write_json(&job_file, &job)?;
    if let Some(parent) = worktree.parent() {
        fs::create_dir_all(parent)?;
    }
    if branch::git_output(
        repo,
        &[
            "worktree",
            "add",
            "--detach",
            "--force",
            &worktree_arg,
            head,
        ],
    )
    .is_none()
    {
        bail!("could not check out {head} for the gate");
    }
    let timeout = Duration::from_secs(policy.limits.run_minutes.max(1) * 60);
    let mut record = GateRecord {
        ticket: ticket.to_string(),
        oid: head.to_string(),
        passed: true,
        failed_check: None,
        log: None,
        policy: source,
        policy_digest: String::new(),
        answers: None,
        checks: Vec::new(),
        at: String::new(),
    };
    if !["typecheck", "lint", "test"].iter().any(|name| {
        policy
            .commands
            .get(*name)
            .is_some_and(|c| !c.trim().is_empty())
    }) {
        // A policy with no checks proves nothing: fail closed.
        let log_path = gates_dir(paths, instance, ticket).join(format!("{head}-policy.log"));
        write_text(
            &log_path,
            "the base branch's policy names no typecheck, lint, or test command; the gate fails closed\n",
        )?;
        record.passed = false;
        record.failed_check = Some("policy".to_string());
        record.log = Some(log_path.display().to_string());
        record.at = now_iso();
        let _ = branch::git_output(repo, &["worktree", "remove", "--force", &worktree_arg]);
        let _ = fs::remove_dir_all(&worktree);
        let _ = fs::remove_file(&job_file);
        return Ok(record);
    }
    for name in ["typecheck", "lint", "test"] {
        let Some(command) = policy.commands.get(name) else {
            continue;
        };
        record.checks.push(name.to_string());
        let outcome = run_one_command_with(&worktree, name, command, timeout, paths, |pgid| {
            job.pgid = Some(pgid);
            job.started = crate::supervise::process_started(pgid).ok().flatten();
            let _ = write_json(&job_file, &job);
        });
        let (passed, log) = match outcome {
            Ok((passed, _, _, log)) => (passed, log),
            Err(error) => {
                // The check never ran: an error to retry, not a red result.
                let _ = branch::git_output(repo, &["worktree", "remove", "--force", &worktree_arg]);
                let _ = fs::remove_dir_all(&worktree);
                let _ = fs::remove_file(&job_file);
                return Err(error.context(format!("could not run {name}")));
            }
        };
        if !passed {
            let log_path = gates_dir(paths, instance, ticket).join(format!("{head}-{name}.log"));
            write_text(&log_path, &log)?;
            record.passed = false;
            record.failed_check = Some(name.to_string());
            record.log = Some(log_path.display().to_string());
            break;
        }
    }
    record.at = now_iso();
    let _ = branch::git_output(repo, &["worktree", "remove", "--force", &worktree_arg]);
    let _ = fs::remove_dir_all(&worktree);
    let _ = fs::remove_file(&job_file);
    Ok(record)
}
