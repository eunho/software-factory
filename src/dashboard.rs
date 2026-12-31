//! What the dashboard reads beyond the board: every ticket's place in the
//! cycle, one ticket in full, and an agent's terminal. Read-only.
//!
//! Ticket titles and text are for the person at the page. They are served
//! here alone, never on the board, in events, or in notify lines.

use crate::queue::{self, QueueItem};
use crate::runs::{self, Run};
use crate::sdlc::{self, PHASES};
use crate::state::{self, FactoryPaths, InstanceState};
use crate::supervise;
use crate::tickets::{self, Ticket};
use crate::util::is_safe_name;
use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct Work {
    pub instance: String,
    pub ticket: String,
    pub title: String,
    pub state: String,
    pub category: Option<String>,
    pub parent: Option<String>,
    pub issue: Option<tickets::IssueLink>,
    pub repo: String,
    /// Where it stands: `proposed`, `triage`, a phase, `human`, or `done`.
    pub column: String,
    /// `working`, `queued`, `checking` (the factory gate), or `waiting`.
    pub activity: &'static str,
    /// The paused harnesses that a queued ticket waits for.
    pub waits_for: Vec<crate::limits::Held>,
    /// The seat at work or next.
    pub seat: Option<String>,
    pub run: Option<Run>,
    /// When it got there.
    pub since: String,
    /// Runs of the current phase so far.
    pub attempts: usize,
    pub created_at: String,
    pub updated_at: String,
}

fn runs_of<'a>(runs: &'a [Run], ticket: &'a str) -> impl DoubleEndedIterator<Item = &'a Run> {
    runs.iter()
        .filter(move |run| run.ticket.as_deref() == Some(ticket))
}

fn place(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &Ticket,
    items: &[QueueItem],
    runs: &[Run],
) -> Work {
    let open = items.iter().rev().find(|item| {
        item.ticket.as_deref() == Some(ticket.id.as_str())
            && item.status.is_open()
            && !item.destination.starts_with("human@")
    });
    let question = items.iter().rev().find(|item| {
        item.ticket.as_deref() == Some(ticket.id.as_str())
            && item.status.is_open()
            && item.destination.starts_with("human@")
    });
    let run = runs_of(runs, &ticket.id)
        .rev()
        .find(|run| run.is_open())
        .cloned();
    let phase = run
        .as_ref()
        .and_then(|run| run.phase.clone())
        .or_else(|| open.and_then(|item| item.phase.clone()))
        .or_else(|| ticket.queued_phase.clone())
        .filter(|phase| phase == "triage" || PHASES.contains(&phase.as_str()));
    let column = match ticket.state.as_str() {
        tickets::PROPOSED => "proposed".to_string(),
        "done" | "wontfix" => "done".to_string(),
        "ready-for-human" | "blocked" => "human".to_string(),
        "needs-triage" | "needs-info" => "triage".to_string(),
        _ => phase.clone().unwrap_or_else(|| "define".to_string()),
    };
    let checking = paths
        .instance_dir(instance)
        .join("gates")
        .join(&ticket.id)
        .join("job.json")
        .exists();
    let activity = if run.is_some() {
        "working"
    } else if checking {
        "checking"
    } else if open.is_some_and(|item| item.status == queue::QueueStatus::Queued) {
        "queued"
    } else {
        "waiting"
    };
    let waits_for = open
        .filter(|_| activity == "queued" && !crate::limits::held(paths).is_empty())
        .and_then(|item| {
            let state = state::load_instance(paths, instance).ok()?;
            let mut seats = state.seats.iter();
            let seat = seats.find(|seat| seat.address == item.destination)?;
            Some(runs::waits_for(paths, instance, item, seat))
        })
        .unwrap_or_default();
    let since = run
        .as_ref()
        .map(|run| run.started_at.clone())
        .or_else(|| open.map(|item| item.updated_at.clone()))
        .or_else(|| question.map(|item| item.created_at.clone()))
        .or_else(|| ticket.history.last().map(|event| event.at.clone()))
        .unwrap_or_else(|| ticket.updated_at.clone());
    Work {
        instance: instance.to_string(),
        ticket: ticket.reference(),
        title: ticket.title.clone(),
        state: ticket.state.clone(),
        category: ticket.category.clone(),
        parent: ticket.parent.as_deref().map(str::to_ascii_uppercase),
        issue: ticket.issue.clone(),
        repo: ticket.repo.clone(),
        attempts: runs_of(runs, &ticket.id)
            .filter(|run| run.phase == phase)
            .filter(|run| {
                !matches!(
                    run.outcome.as_deref(),
                    Some("launch-failed" | "usage-limit")
                )
            })
            .count(),
        column,
        activity,
        waits_for,
        seat: run
            .as_ref()
            .map(|run| run.seat.clone())
            .or_else(|| open.map(|item| item.destination.clone())),
        run,
        since,
        created_at: ticket.created_at.clone(),
        updated_at: ticket.updated_at.clone(),
    }
}

/// Every ticket of every instance, newest first.
pub fn work(paths: &FactoryPaths) -> Result<Vec<Work>> {
    let mut all = Vec::new();
    for state in state::list_instances(paths)? {
        all.extend(work_of(paths, &state.name)?);
    }
    all.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    Ok(all)
}

/// Every ticket of one instance.
pub(crate) fn work_of(paths: &FactoryPaths, instance: &str) -> Result<Vec<Work>> {
    let items = queue::load_all_items(paths, instance)?;
    let runs = runs::list(paths, instance);
    Ok(tickets::list_tickets(paths, instance)?
        .iter()
        .map(|ticket| place(paths, instance, ticket, &items, &runs))
        .collect())
}

/// The JSON files of a directory, by file name without the extension.
fn records(dir: &Path) -> Vec<(String, Value)> {
    let mut found: Vec<(String, Value)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_string();
            (path.extension()? == "json")
                .then(|| crate::util::read_json::<Value>(&path).ok())
                .flatten()
                .map(|value| (name, value))
        })
        .collect();
    found.sort_by(|left, right| left.0.cmp(&right.0));
    found
}

/// One ticket in full: its text, history, runs, the pushed status, the files
/// on its branch, the gate's records, the verdicts, and its open questions.
pub fn ticket_detail(paths: &FactoryPaths, state: &InstanceState, ticket: &Ticket) -> Value {
    let instance = state.name.as_str();
    let items = queue::load_all_items(paths, instance).unwrap_or_default();
    let runs = runs::list(paths, instance);
    let repo = Path::new(&ticket.repo);
    let artifact_dir = sdlc::ticket_config(ticket)
        .map(|config| config.artifact_dir)
        .unwrap_or_else(|_| "docs/sdlc".to_string());
    // What the dispatcher last fetched: the page never waits for a remote.
    let pushed = crate::branch::read_ticket_status(repo, &artifact_dir, &ticket.id, false);
    let status = pushed
        .raw
        .as_deref()
        .and_then(|raw| serde_json::from_str::<sdlc::Status>(raw).ok());
    let head = crate::branch::ticket_head(repo, &ticket.id);
    let own = format!("{}/{}/", artifact_dir.trim_matches('/'), ticket.id);
    let files: Vec<String> = head
        .as_deref()
        .and_then(|head| {
            crate::branch::git_output(
                repo,
                &["ls-tree", "-r", "-z", "--name-only", head, "--", &own],
            )
        })
        .map(|bytes| {
            String::from_utf8_lossy(&bytes)
                .split('\0')
                .filter_map(|path| path.strip_prefix(&own))
                .filter(|name| crate::hub::valid_artifact_name(name))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let read_only = |path: std::path::PathBuf| fs::read_to_string(path).unwrap_or_default();
    let questions: Vec<Value> = items
        .iter()
        .filter(|item| {
            item.ticket.as_deref() == Some(ticket.id.as_str())
                && item.status.is_open()
                && item.destination.starts_with("human@")
        })
        .map(|item| json!({"id": item.id, "created_at": item.created_at}))
        .collect();
    let dir = paths.instance_dir(instance);
    let of = |kind: &str| {
        records(&dir.join(kind).join(&ticket.id))
            .into_iter()
            .collect::<serde_json::Map<_, _>>()
    };
    let gates: Vec<Value> = of("gates")
        .into_iter()
        .filter(|(name, _)| name != "job")
        .map(|(_, record)| record)
        .collect();
    json!({
        "work": place(paths, instance, ticket, &items, &runs),
        "text": read_only(tickets::ticket_md_path(paths, instance, &ticket.id)),
        "history": ticket.history,
        "runs": runs_of(&runs, &ticket.id).collect::<Vec<_>>(),
        "status": status,
        "head": head,
        "files": files,
        "gates": gates,
        "verdicts": of("verdicts"),
        "questions": questions,
        "answers": ticket.answers_recorded,
    })
}

/// What an agent's terminal shows now, colours included. The session comes
/// from the factory's own records, so no other tmux session can be named.
pub fn terminal(paths: &FactoryPaths, state: &InstanceState, address: &str) -> Option<Value> {
    let seat = state.seats.iter().find(|seat| seat.address == address)?;
    let run = runs::list(paths, &state.name)
        .into_iter()
        .rev()
        .find(|run| run.seat == address && run.is_open());
    let session = run
        .as_ref()
        .and_then(|run| run.session.clone())
        .unwrap_or_else(|| seat.session.clone());
    let text = is_safe_name(&session)
        .then(|| supervise::tmux_screen(&session).ok())
        .flatten();
    Some(json!({
        "seat": address,
        "session": session,
        "run": run,
        "live": text.is_some(),
        "text": text.unwrap_or_default(),
    }))
}
