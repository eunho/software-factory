use crate::queue::{self, NewQueueItem, QueueItem};
use crate::state::{emit_event, load_instance, seat_for_role, FactoryPaths, NewEvent};
use crate::util::{
    is_safe_name, normalize_ticket_id, now_iso, read_json, truncate_chars, write_json, write_text,
    FileLock,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketEvent {
    pub at: String,
    pub actor: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The answers there were when a seat or a person set this state: a
    /// later one did not count in that decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub id: String,
    pub title: String,
    pub state: String,
    #[serde(default)]
    pub category: Option<String>,
    pub repo: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued_phase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_route_key: Option<String>,
    #[serde(default)]
    pub answer_pending: bool,
    /// Answers recorded for this ticket (files under `<id>.answers/`).
    /// `status.json` acknowledges them with `answers_consumed`.
    #[serde(default)]
    pub answers_recorded: u32,
    /// The ticket this one was split from (`factory add --parent`). Define
    /// may close a parent only by naming children that point back to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The base branch, pinned at intake (a child takes its parent's). The
    /// policy that judges the ticket is read from this branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_branch: Option<String>,
    /// Answers already handed to triage (a reporter's replies): the next
    /// triage packet lists the ones after this.
    #[serde(default)]
    pub answers_triaged: u32,
    /// A decision to hold the ticket for a person (the watchdog's "stalled",
    /// or no harness that may judge the code), kept until what it was made on changes: a new status, head, or answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<Hold>,
    /// Questions an answer settled whose items are still to be closed (a
    /// crash may come between the two).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closing: Vec<String>,
    /// The digest of a status that does not route (`sdlc::standing`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub void_status: Option<String>,
    /// The latest answer that settled what the ticket waited for, when a
    /// later one was about something else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers_released: Option<u32>,
    /// The branch head a person accepted as it is, edits outside triage's
    /// lane included (the `head` of the question they answered).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_head: Option<String>,
    /// The GitHub issue it was filed from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<IssueLink>,
    #[serde(default)]
    pub history: Vec<TicketEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IssueLink {
    pub number: u64,
    pub url: String,
    /// When the label it was filed for was put on: a later one asks again.
    pub labelled_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hold {
    /// Digest of the status text, branch head, and answer count it was made on.
    pub generation: String,
    pub reason: String,
    /// The reason as facts, for the person's card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<crate::questions::Why>,
}

impl Ticket {
    pub fn reference(&self) -> String {
        self.id.to_ascii_uppercase()
    }

    /// An agent filed it: it started only once a person approved it.
    pub fn is_proposal(&self) -> bool {
        self.history
            .first()
            .is_some_and(|event| event.state == PROPOSED)
    }

    /// How often it was cancelled or declined. What was decided before the
    /// last time does not count for a ticket that was reopened.
    pub fn declines(&self) -> usize {
        self.history
            .iter()
            .filter(|event| event.state == "wontfix")
            .count()
    }

    /// The answers that let blocked work go on.
    pub fn answers_released(&self) -> u32 {
        self.answers_released.unwrap_or(self.answers_recorded)
    }
}

pub const TICKET_STATES: &[&str] = &[
    PROPOSED,
    "needs-triage",
    "needs-info",
    "ready-for-agent",
    "in-progress",
    "ready-for-human",
    "blocked",
    "done",
    "wontfix",
];

pub fn canonical_ticket_id(input: &str) -> String {
    let trimmed = input.trim();
    if let Some(number) = trimmed.strip_prefix('#') {
        if number.chars().all(|ch| ch.is_ascii_digit()) && !number.is_empty() {
            return format!("t-{number}");
        }
    }
    let normalized = normalize_ticket_id(trimmed);
    if normalized.chars().all(|ch| ch.is_ascii_digit()) && !normalized.is_empty() {
        return format!("t-{normalized}");
    }
    normalized
}

fn ticket_json_path(paths: &FactoryPaths, instance: &str, id: &str) -> PathBuf {
    paths.tickets_dir(instance).join(format!("{id}.json"))
}

/// The answer inbox: one file per recorded answer, `<id>.answers/<n>.md`,
/// under the instance's ticket directory. The factory never writes answers
/// into a repository checkout; a phase reads them from here and records what
/// it used on the ticket branch.
pub fn answers_dir(paths: &FactoryPaths, instance: &str, id: &str) -> PathBuf {
    paths.tickets_dir(instance).join(format!("{id}.answers"))
}

pub fn answer_path_for(paths: &FactoryPaths, instance: &str, id: &str, number: u32) -> PathBuf {
    answers_dir(paths, instance, id).join(format!("{number:03}.md"))
}

/// Answers `consumed + 1 ..= recorded`, the ones a phase has not acknowledged.
pub fn unconsumed_answers(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &Ticket,
    consumed: u32,
) -> Vec<PathBuf> {
    (consumed + 1..=ticket.answers_recorded)
        .map(|number| answer_path_for(paths, instance, &ticket.id, number))
        .collect()
}

pub(crate) fn ticket_md_path(paths: &FactoryPaths, instance: &str, id: &str) -> PathBuf {
    paths.tickets_dir(instance).join(format!("{id}.md"))
}

pub fn ticket_file_path(paths: &FactoryPaths, instance: &str, ticket: &Ticket) -> PathBuf {
    ticket_md_path(paths, instance, &ticket.id)
}

/// The lock for one ticket's record. Every read-modify-write of a ticket, and
/// the router's check-then-queue in `sdlc::advance_ticket`, holds it, so the
/// hub tick, a seat's `factory advance`, and ticket edits cannot interleave.
/// It is held across git reads of the ticket branch (several calls of up to
/// 20 s each), so a waiter allows up to two minutes.
pub fn lock_ticket(paths: &FactoryPaths, instance: &str, reference: &str) -> Result<FileLock> {
    let id = canonical_ticket_id(reference);
    FileLock::acquire(
        &paths
            .tickets_dir(instance)
            .join(format!(".{id}.advance.lock")),
        Duration::from_secs(120),
        &format!("ticket {id}"),
    )
}

pub fn load_ticket(paths: &FactoryPaths, instance: &str, reference: &str) -> Result<Ticket> {
    let id = canonical_ticket_id(reference);
    let path = ticket_json_path(paths, instance, &id);
    if !path.exists() {
        bail!("ticket '{reference}' not found in instance '{instance}'");
    }
    read_json(&path)
}

/// Whether `reference` names no ticket of this factory, such as an issue
/// elsewhere. Only a record that is certainly not there says so: one that
/// cannot be read is an error for whoever needs it.
pub(crate) fn is_external(paths: &FactoryPaths, instance: &str, reference: &str) -> bool {
    let path = ticket_json_path(paths, instance, &canonical_ticket_id(reference));
    matches!(path.try_exists(), Ok(false))
}

pub fn save_ticket(paths: &FactoryPaths, instance: &str, ticket: &Ticket) -> Result<()> {
    let mut copy = ticket.clone();
    copy.updated_at = now_iso();
    write_json(&ticket_json_path(paths, instance, &ticket.id), &copy)
}

pub fn list_tickets(paths: &FactoryPaths, instance: &str) -> Result<Vec<Ticket>> {
    let dir = paths.tickets_dir(instance);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut tickets = Vec::new();
    for entry in fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if !stem.starts_with("t-") {
            continue;
        }
        tickets.push(read_json::<Ticket>(&path)?);
    }
    tickets.sort_by(|left, right| {
        let left_num = left
            .id
            .strip_prefix("t-")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        let right_num = right
            .id
            .strip_prefix("t-")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        left_num.cmp(&right_num)
    });
    Ok(tickets)
}

/// Reserve the next ticket number. The counter is the reservation, so reading
/// and bumping it under a lock keeps two concurrent `factory add` calls from
/// taking the same id and overwriting each other's ticket.
fn next_ticket_number(paths: &FactoryPaths, instance: &str) -> Result<u64> {
    let _lock = FileLock::acquire(
        &paths.tickets_dir(instance).join(".next.lock"),
        Duration::from_secs(5),
        &format!("ticket counter for instance '{instance}'"),
    )?;
    let existing = list_tickets(paths, instance)?;
    let max_existing = existing
        .iter()
        .filter_map(|ticket| ticket.id.strip_prefix("t-"))
        .filter_map(|number| number.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    let counter_path = paths.tickets_dir(instance).join(".next");
    let counter = fs::read_to_string(&counter_path)
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        .unwrap_or(1);
    let next = max_existing.max(counter.saturating_sub(1)) + 1;
    write_text(&counter_path, &format!("{}\n", next + 1))?;
    Ok(next)
}

pub fn ticket_add(
    paths: &FactoryPaths,
    instance: &str,
    title: Option<&str>,
    body: &str,
    repo_override: Option<&Path>,
) -> Result<(Ticket, QueueItem)> {
    let (ticket, item) = ticket_add_with(paths, instance, title, body, repo_override, None)?;
    let item = item.context("the ticket waits for approval")?;
    Ok((ticket, item))
}

/// The state of a ticket an agent filed: nothing works on it until a person
/// approves it (`needs-triage`) or declines it (`wontfix`), or finished
/// tickets could breed new ones without end. The children an approved ticket
/// is split into start when the router accepts the split (`release_children`).
pub const PROPOSED: &str = "proposed";

/// Whether this process acts for an agent: a seat, or a claim's run.
pub(crate) fn by_an_agent() -> bool {
    ["FACTORY_SEAT", "FACTORY_RUN"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| !value.trim().is_empty()))
}

/// The seat this process acts for: its own, or the one whose run it presents.
fn calling_agent(paths: &FactoryPaths, instance: &str) -> Result<Option<String>> {
    let set = |name: &str| {
        std::env::var(name)
            .ok()
            .filter(|value| !value.trim().is_empty())
    };
    match (set("FACTORY_SEAT"), set("FACTORY_RUN")) {
        (Some(seat), _) => Ok(Some(seat)),
        (None, Some(run)) => Ok(Some(crate::runs::load(paths, instance, run.trim())?.seat)),
        (None, None) => Ok(None),
    }
}

/// Why no work may start on a ticket: a person has not approved it, or
/// declined it. A reference that is no local ticket is not ours to judge.
pub fn not_approved(paths: &FactoryPaths, instance: &str, reference: &str) -> Option<String> {
    let ticket = load_ticket(paths, instance, reference).ok()?;
    let reference = ticket.reference();
    match ticket.state.as_str() {
        PROPOSED => Some(format!(
            "{reference} waits for a person's approval (`factory ticket state {reference} needs-triage`, or `wontfix` to decline)"
        )),
        "wontfix" => Some(format!(
            "{reference} was closed as wontfix; `factory ticket state {reference} needs-triage` reopens it"
        )),
        _ => None,
    }
}

const RELEASED: &str = "released by its parent's split";

/// Start the children an accepted split names: they are the parent's own
/// approved work. Not a child in another repository, nor one of a ticket that
/// was itself released this way: those wait for a person. The caller holds
/// the parent's ticket lock.
pub fn release_children(
    paths: &FactoryPaths,
    instance: &str,
    parent: &Ticket,
    named: &[String],
) -> Result<()> {
    if parent
        .history
        .iter()
        .any(|event| event.note.as_deref() == Some(RELEASED))
    {
        return Ok(());
    }
    for id in named {
        let id = canonical_ticket_id(id);
        if id == parent.id {
            continue;
        }
        let _lock = lock_ticket(paths, instance, &id)?;
        let mut child = load_ticket(paths, instance, &id)?;
        if child.state != PROPOSED
            || child.parent.as_deref() != Some(parent.id.as_str())
            || child.repo != parent.repo
        {
            continue;
        }
        let now = now_iso();
        child.state = "needs-triage".to_string();
        child.last_route_key = None;
        child.updated_at = now.clone();
        child.history.push(TicketEvent {
            at: now,
            actor: "factory".to_string(),
            state: child.state.clone(),
            note: Some(RELEASED.to_string()),
            answers: None,
        });
        save_ticket(paths, instance, &child)?;
        emit_event(
            paths,
            NewEvent {
                event: "ticket-state",
                instance: Some(instance),
                ticket: Some(&child.reference()),
                detail: Some(&child.state),
                message: &format!("{} -> {}", child.reference(), child.state),
                ..NewEvent::default()
            },
        )?;
    }
    Ok(())
}

/// File a ticket; with `parent`, a child split from that ticket (it uses
/// the parent's repository unless one is named). No queue item: an agent
/// filed it, so it is `proposed`.
pub fn ticket_add_with(
    paths: &FactoryPaths,
    instance: &str,
    title: Option<&str>,
    body: &str,
    repo_override: Option<&Path>,
    parent: Option<&str>,
) -> Result<(Ticket, Option<QueueItem>)> {
    file_ticket(paths, instance, title, body, repo_override, parent, None)
}

/// File a ticket for a GitHub issue a person labelled. The link is saved
/// with the ticket, so the issue is never filed twice.
pub(crate) fn ticket_add_for_issue(
    paths: &FactoryPaths,
    instance: &str,
    title: &str,
    body: &str,
    issue: IssueLink,
) -> Result<(Ticket, Option<QueueItem>)> {
    file_ticket(paths, instance, Some(title), body, None, None, Some(issue))
}

fn file_ticket(
    paths: &FactoryPaths,
    instance: &str,
    title: Option<&str>,
    body: &str,
    repo_override: Option<&Path>,
    parent: Option<&str>,
    issue: Option<IssueLink>,
) -> Result<(Ticket, Option<QueueItem>)> {
    let instance_state = load_instance(paths, instance)?;
    let triage = seat_for_role(&instance_state, "triage").context(
        "instance has no triage seat; use a factory with a seat whose member id or role is 'triage'",
    )?;
    let parent = match parent {
        Some(reference) => Some(load_ticket(paths, instance, reference).with_context(|| {
            format!("parent ticket '{reference}' not found in instance '{instance}'")
        })?),
        None => None,
    };
    let repo = match (repo_override, &parent) {
        (Some(path), _) => path.to_path_buf(),
        (None, Some(parent)) => PathBuf::from(&parent.repo),
        // An agent's follow-up is about the repository it works in.
        (None, None) => std::env::var("FACTORY_RUN")
            .ok()
            .and_then(|run| crate::runs::load(paths, instance, run.trim()).ok())
            .and_then(|run| load_ticket(paths, instance, &run.ticket?).ok())
            .map_or_else(
                || PathBuf::from(&instance_state.cwd),
                |ticket| PathBuf::from(ticket.repo),
            ),
    };
    // Stored and later used by the dispatcher, which runs from another
    // directory: a relative `--repo` must be resolved now, against the caller,
    // and a subdirectory resolves to its repository's root.
    let repo = repo
        .canonicalize()
        .with_context(|| format!("repository {} does not exist", repo.display()))?;
    let repo = crate::util::git_root(&repo)
        .and_then(|root| root.canonicalize().ok())
        .unwrap_or(repo);
    let base_branch = match &parent {
        Some(parent) if parent.repo == repo.display().to_string() => parent.base_branch.clone(),
        _ => None,
    };
    if let Some(parent) = parent.as_ref().filter(|_| base_branch.is_some()) {
        crate::sdlc::require_base(&repo, &crate::sdlc::ticket_base(parent)?)?;
    }
    let base_branch = match base_branch {
        Some(base) => Some(base),
        None => Some(crate::sdlc::trusted_base(&repo)?),
    };
    let trimmed_body = body.trim();
    let derived_title = title
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            trimmed_body
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(|line| truncate_chars(line.trim_start_matches('#').trim(), 80))
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Untitled ticket".to_string());

    // Another live instance owns that repository: its `t-<n>` branches
    // would collide with this instance's.
    // Held until the ticket is saved, which is what claims the repository.
    let identity = crate::state::repo_identity(&repo);
    // Many `add`s at once take turns; each holds the lock only for file writes.
    let _repository =
        crate::state::lock_repository(paths, &identity, std::time::Duration::from_secs(60))?;
    if let Some(other) = crate::state::instance_owning(paths, &identity, instance)? {
        bail!(
            "repository {} belongs to instance '{}'; file the ticket there (`--instance {}`)",
            repo.display(),
            other.name,
            other.name
        );
    }
    fs::create_dir_all(paths.tickets_dir(instance))?;
    let number = next_ticket_number(paths, instance)?;
    let id = format!("t-{number}");
    let reference = id.to_ascii_uppercase();
    let now = now_iso();

    let mut markdown = String::new();
    markdown.push_str(&format!("# {reference}\n\n"));
    for line in derived_title.lines() {
        markdown.push_str(&format!("> {line}\n"));
    }
    markdown.push_str(">\n");
    for line in trimmed_body.lines() {
        markdown.push_str(&format!("> {line}\n"));
    }
    write_text(&ticket_md_path(paths, instance, &id), &markdown)?;

    let proposed = by_an_agent();
    let state = if proposed { PROPOSED } else { "needs-triage" };
    let mut ticket = Ticket {
        id: id.clone(),
        title: derived_title,
        state: state.to_string(),
        category: None,
        repo: repo.display().to_string(),
        created_at: now.clone(),
        updated_at: now.clone(),
        queue_item: None,
        queued_phase: None,
        last_route_key: None,
        answer_pending: false,
        answers_recorded: 0,
        base_branch,
        answers_triaged: 0,
        hold: None,
        closing: Vec::new(),
        void_status: None,
        answers_released: None,
        accepted_head: None,
        parent: parent.map(|parent| parent.id),
        issue,
        history: vec![TicketEvent {
            at: now.clone(),
            actor: "factory".to_string(),
            state: state.to_string(),
            note: None,
            answers: None,
        }],
    };
    // Publish the ticket and its triage item as one step: a hub tick between
    // the two would see a ticket with no triage item and queue a second one.
    let _lock = lock_ticket(paths, instance, &id)?;
    save_ticket(paths, instance, &ticket)?;
    if proposed {
        emit_event(
            paths,
            NewEvent {
                event: "ticket-created",
                instance: Some(instance),
                ticket: Some(&reference),
                detail: Some(PROPOSED),
                message: &format!("{reference} proposed by an agent; waits for approval"),
                ..NewEvent::default()
            },
        )?;
        return Ok((ticket, None));
    }

    let md_path = ticket_md_path(paths, instance, &id);
    let item = queue::create_item(
        paths,
        instance,
        NewQueueItem {
            destination: triage.address.clone(),
            summary: format!("Triage {reference}"),
            body: None,
            body_file: Some(md_path.display().to_string()),
            source: Some(crate::sdlc::INTAKE_SOURCE.to_string()),
            ticket: Some(id.clone()),
            phase: Some("triage".to_string()),
            context: vec![md_path.display().to_string()],
            dedup_key: None,
            answers_delivered: Some(0),
            basis: None,
            head: None,
            merge: None,
            asked: None,
        },
    )?;
    ticket.queue_item = Some(item.id.clone());
    ticket.queued_phase = Some("triage".to_string());
    save_ticket(paths, instance, &ticket)?;

    emit_event(
        paths,
        NewEvent {
            event: "ticket-created",
            instance: Some(instance),
            seat: Some(&triage.address),
            ticket: Some(&reference),
            queue_item: Some(&item.id),
            detail: Some("triage"),
            message: &format!("{reference} filed for triage ({})", item.id),
        },
    )?;
    Ok((ticket, Some(item)))
}

/// What a seat (a process with `FACTORY_SEAT`) may do to a ticket's state.
///
/// A seat never marks a ticket `done`: closing needs the router's proof
/// (merge evidence, or the split tickets). Triage may close a duplicate or
/// already-done ticket as `wontfix` before any phase ran, with the reason in
/// `--note`; later only a person closes it.
fn seat_may_set_state(
    paths: &FactoryPaths,
    instance: &str,
    seat: &str,
    ticket: &Ticket,
    state: &str,
    note: Option<&str>,
) -> Result<()> {
    if state == PROPOSED {
        bail!("a seat cannot put a ticket back to {PROPOSED}");
    }
    // A seat changes a ticket's state only while it holds a claim on that
    // ticket; going back to triage or closing as wontfix needs the triage
    // claim, before any delivery phase ran.
    let instance_state = load_instance(paths, instance)?;
    let seat = crate::state::resolve_destination(&instance_state, seat)?.address();
    // The seat names the run it holds, so a task left from an older claim
    // cannot act for a newer run of the same seat.
    let Some(own_run) = std::env::var("FACTORY_RUN")
        .ok()
        .filter(|run| !run.trim().is_empty())
    else {
        bail!("a seat changes a ticket's state as the run it holds: pass `--run <run>`");
    };
    let held: Vec<QueueItem> = queue::load_all_items(paths, instance)?
        .into_iter()
        .filter(|item| {
            item.status == queue::QueueStatus::Claimed
                && item.ticket.as_deref() == Some(ticket.id.as_str())
                && item.claimed_by.as_deref() == Some(seat.as_str())
                && item.run.as_deref() == Some(own_run.as_str())
        })
        .collect();
    if held.is_empty() {
        bail!(
            "{seat} holds no claim on {}; a seat changes a ticket's state only while working it",
            ticket.reference()
        );
    }
    let triage_claim = held
        .iter()
        .any(|item| item.phase.as_deref() == Some("triage"));
    if matches!(state, "wontfix" | "needs-triage") && !triage_claim {
        bail!(
            "only the seat holding {}'s triage item may set {state}",
            ticket.reference()
        );
    }
    if state == "wontfix"
        && crate::runs::list(paths, instance).iter().any(|run| {
            run.ticket.as_deref() == Some(ticket.id.as_str())
                && run.phase.as_deref().is_some_and(|phase| phase != "triage")
        })
    {
        bail!(
            "delivery already started on {}; route it to a person instead of closing it",
            ticket.reference()
        );
    }
    match state {
        "done" => bail!(
            "a seat cannot mark a ticket done; the router closes it from status.json with merge evidence"
        ),
        "wontfix" if ticket.state != "needs-triage" => bail!(
            "a seat may close a ticket as wontfix only during triage; route it to a person instead"
        ),
        "wontfix" if note.is_none_or(|note| note.trim().is_empty()) => {
            bail!("closing as wontfix needs the reason in --note")
        }
        _ => Ok(()),
    }
}

pub fn set_ticket_state(
    paths: &FactoryPaths,
    instance: &str,
    reference: &str,
    state: &str,
    note: Option<&str>,
) -> Result<Ticket> {
    let normalized_state = state.trim().to_ascii_lowercase();
    if !TICKET_STATES.contains(&normalized_state.as_str()) {
        bail!(
            "unknown ticket state '{state}' (use one of: {})",
            TICKET_STATES.join(", ")
        );
    }
    let _lock = lock_ticket(paths, instance, reference)?;
    let mut ticket = load_ticket(paths, instance, reference)?;
    if ticket.state == PROPOSED && by_an_agent() {
        bail!(
            "{} waits for a person's approval; an agent cannot change that",
            ticket.reference()
        );
    }
    if ticket.state == "wontfix"
        && by_an_agent()
        && ticket
            .history
            .last()
            .is_some_and(|event| event.actor == "operator")
    {
        bail!(
            "a person declined {}; only a person reopens it",
            ticket.reference()
        );
    }
    // A claim's run speaks for the seat that holds it.
    let caller = calling_agent(paths, instance)?;
    // The queue lock is held until the state is saved: no claim starts on a
    // ticket that is being declined, and a take-back cannot end the claim
    // that allows a seat's change.
    let queue_lock = queue::lock_queue(paths, instance)?;
    if let Some(seat) = &caller {
        seat_may_set_state(paths, instance, seat, &ticket, &normalized_state, note)?;
    }
    let now = now_iso();
    ticket.state = normalized_state.clone();
    ticket.last_route_key = None;
    ticket.updated_at = now.clone();
    ticket.history.push(TicketEvent {
        at: now,
        actor: caller.unwrap_or_else(|| "operator".to_string()),
        state: normalized_state.clone(),
        note: note.map(str::to_string),
        answers: Some(ticket.answers_recorded),
    });
    save_ticket(paths, instance, &ticket)?;
    drop(queue_lock);
    if normalized_state == "wontfix" {
        queue::withdraw_stale_for_ticket(paths, instance, &ticket.id, None, None, "declined")?;
    }
    emit_event(
        paths,
        NewEvent {
            event: "ticket-state",
            instance: Some(instance),
            ticket: Some(&ticket.reference()),
            detail: Some(&normalized_state),
            message: &format!("{} -> {}", ticket.reference(), normalized_state),
            ..NewEvent::default()
        },
    )?;
    Ok(ticket)
}

pub fn set_ticket_category(
    paths: &FactoryPaths,
    instance: &str,
    reference: &str,
    category: &str,
) -> Result<Ticket> {
    let normalized = category.trim().to_ascii_lowercase();
    if normalized != "bug" && normalized != "enhancement" {
        bail!("category must be 'bug' or 'enhancement'");
    }
    let _lock = lock_ticket(paths, instance, reference)?;
    let mut ticket = load_ticket(paths, instance, reference)?;
    ticket.category = Some(normalized.clone());
    ticket.last_route_key = None;
    save_ticket(paths, instance, &ticket)?;
    emit_event(
        paths,
        NewEvent {
            event: "ticket-category",
            instance: Some(instance),
            ticket: Some(&ticket.reference()),
            detail: Some(&normalized),
            message: &format!("{} category {}", ticket.reference(), normalized),
            ..NewEvent::default()
        },
    )?;
    Ok(ticket)
}

pub fn append_answer(
    paths: &FactoryPaths,
    instance: &str,
    ticket_ref: &str,
    text: &str,
    author: Option<&str>,
    factory_answer: bool,
) -> Result<PathBuf> {
    append_answer_to(
        paths,
        instance,
        ticket_ref,
        text,
        author,
        factory_answer,
        None,
    )
}

/// `append_answer`, to one question (a human queue item). An answer given to
/// a question that is no longer the open one is refused: it was thought up
/// for something else. A seat has to say which question it read.
pub fn append_answer_to(
    paths: &FactoryPaths,
    instance: &str,
    ticket_ref: &str,
    text: &str,
    author: Option<&str>,
    factory_answer: bool,
    question: Option<&str>,
) -> Result<PathBuf> {
    if !factory_answer && std::env::var("FACTORY_SEAT").is_ok_and(|seat| !seat.trim().is_empty()) {
        bail!("a seat cannot record a person's answer; answer as the factory with `--factory`");
    }
    if let Some(seat) = std::env::var("FACTORY_SEAT")
        .ok()
        .filter(|seat| !seat.trim().is_empty())
    {
        // Deciding for the operator is the lead's; any other seat would
        // answer its own question.
        let state = load_instance(paths, instance)?;
        let caller = crate::state::resolve_destination(&state, &seat)?.address();
        if seat_for_role(&state, "lead").map_or(true, |lead| lead.address != caller) {
            bail!("only the lead seat answers for the operator; block with the question instead");
        }
    }
    let _lock = lock_ticket(paths, instance, ticket_ref)?;
    let mut ticket = load_ticket(paths, instance, ticket_ref)?;
    if text.trim().is_empty() {
        bail!("answer text must not be empty");
    }
    // Without a question it would answer every open one.
    if factory_answer {
        for id in queue::open_human_items(paths, instance, &ticket.id)? {
            if question.is_none_or(|question| question == id)
                && queue::get_item(paths, instance, &id)?.merge.is_some()
            {
                bail!("question {id} is whether to merge: only a person answers it");
            }
        }
    }
    // An answer is no approval, and nobody would read it.
    if let Some(why) = not_approved(paths, instance, &ticket.id) {
        bail!("{why}");
    }
    let open = queue::open_human_items(paths, instance, &ticket.id)?;
    let seat_call = std::env::var("FACTORY_SEAT").is_ok_and(|seat| !seat.trim().is_empty());
    match question {
        Some(question) if !open.iter().any(|id| id == question) => bail!(
            "question {question} is not open for {} (open: {}); read what is asked now",
            ticket.reference(),
            if open.is_empty() {
                "none".to_string()
            } else {
                open.join(", ")
            }
        ),
        None if seat_call && open.is_empty() => bail!(
            "no question is open for {}; read what is asked now",
            ticket.reference()
        ),
        None if seat_call => bail!(
            "say which question this answers: `--question {}`",
            open.join("` or `--question ")
        ),
        _ => {}
    }
    write_answer(
        paths,
        instance,
        &mut ticket,
        text,
        author,
        factory_answer,
        question,
    )
}

/// Record an answer that was allowed. The caller holds the ticket lock.
pub(crate) fn write_answer(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &mut Ticket,
    text: &str,
    author: Option<&str>,
    factory_answer: bool,
    question: Option<&str>,
) -> Result<PathBuf> {
    // An answer file written before a crash that kept the count from being
    // saved is still an answer: count it, and never write over it.
    let on_disk = answers_on_disk(paths, instance, &ticket.id)?;
    let number = ticket.answers_recorded.max(on_disk) + 1;
    let answer_path = answer_path_for(paths, instance, &ticket.id, number);
    let now = now_iso();
    let actor = if factory_answer {
        format!(
            "The factory, for the operator ({})",
            author.unwrap_or("factory")
        )
    } else {
        author.unwrap_or("operator").to_string()
    };
    // One line: what follows it says who answered.
    let actor = actor.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut existing = format!("## Answer {number}: {actor} at {now}\n\n");
    if factory_answer {
        existing.push_str("<!-- factory:answered -->\n\n");
    } else {
        existing.push_str("<!-- factory:human-answer -->\n\n");
    }
    // Kept with the answer, so a crash cannot make it answer another one.
    if let Some(question) = question {
        existing.insert_str(0, &format!("{QUESTION_MARK}{question} -->\n"));
    }
    existing.push_str(text.trim());
    existing.push('\n');
    {
        use std::io::Write as _;
        fs::create_dir_all(answers_dir(paths, instance, &ticket.id))?;
        // Complete under its final name, or not there at all.
        let draft = answer_path.with_extension("draft");
        let mut file = fs::File::create(&draft)?;
        file.write_all(existing.as_bytes())?;
        file.sync_all()?;
        fs::hard_link(&draft, &answer_path)
            .with_context(|| format!("write answer {}", answer_path.display()))?;
        let _ = fs::remove_file(&draft);
    }
    settle_answer(paths, instance, ticket, number, factory_answer, question)?;
    emit_event(
        paths,
        NewEvent {
            event: "answer-recorded",
            instance: Some(instance),
            ticket: Some(&ticket.reference()),
            detail: Some(if factory_answer { "factory" } else { "human" }),
            message: &format!(
                "{} answer recorded by {}",
                ticket.reference(),
                if factory_answer {
                    "factory"
                } else {
                    "a person"
                }
            ),
            ..NewEvent::default()
        },
    )?;
    Ok(answer_path)
}

/// The newest complete answer file of a ticket; 0 when it has none.
fn answers_on_disk(paths: &FactoryPaths, instance: &str, id: &str) -> Result<u32> {
    let unreadable = || format!("the saved answers of {id} cannot be read");
    let entries = match fs::read_dir(answers_dir(paths, instance, id)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        entries => entries.with_context(unreadable)?,
    };
    let mut newest = 0;
    for entry in entries {
        let name = entry.with_context(unreadable)?.file_name();
        let number = name.to_str().and_then(|name| name.strip_suffix(".md"));
        newest = newest.max(number.and_then(|it| it.parse().ok()).unwrap_or(0));
    }
    Ok(newest)
}

/// Count an answer whose file was written before a crash that kept the
/// ticket from being saved. The caller holds the ticket lock.
pub fn reconcile_answers(paths: &FactoryPaths, instance: &str, ticket: &mut Ticket) -> Result<()> {
    let number = answers_on_disk(paths, instance, &ticket.id)?;
    if number <= ticket.answers_recorded {
        // Finish closing what the last answer settled.
        if !ticket.closing.is_empty() {
            close_settled(paths, instance, ticket, "answered", "factory")?;
        }
        return Ok(());
    }
    let text = fs::read_to_string(answer_path_for(paths, instance, &ticket.id, number))?;
    let factory_answer = text.contains("<!-- factory:answered -->");
    let question = text
        .lines()
        .next()
        .and_then(|line| line.strip_prefix(QUESTION_MARK))
        .and_then(|rest| rest.strip_suffix(" -->"));
    settle_answer(paths, instance, ticket, number, factory_answer, question)
}

/// The number of the latest answer a person gave; 0 when none did. Only the
/// mark before the text counts: the text may quote one.
pub(crate) fn last_answer_by_a_person(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &Ticket,
) -> Result<u32> {
    for number in (1..=ticket.answers_recorded).rev() {
        let path = answer_path_for(paths, instance, &ticket.id, number);
        let text = fs::read_to_string(&path).with_context(|| format!("read answer {number}"))?;
        let mark = text
            .lines()
            .skip_while(|line| !line.starts_with("## Answer "))
            .skip(1)
            .find(|line| !line.is_empty());
        if mark == Some("<!-- factory:human-answer -->") {
            return Ok(number);
        }
    }
    Ok(0)
}

const QUESTION_MARK: &str = "<!-- factory:question ";

/// Make answer `number` count: the ticket moves on, and the question it
/// answers is closed (every open one when it names none). One step under the ticket lock, so no question asked
/// later is closed by it.
fn settle_answer(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &mut Ticket,
    number: u32,
    factory_answer: bool,
    question: Option<&str>,
) -> Result<()> {
    // An answer to another question, while the router's own is open, is only
    // context: the blocked work still waits for its answer.
    let brief = queue::open_brief(paths, instance, &ticket.id)?;
    let context = question.is_some_and(|question| brief.is_some_and(|brief| brief.id != question));
    let released = ticket.answers_released();
    ticket.answers_released = context.then_some(released);
    ticket.answers_recorded = number;
    ticket.closing = match question {
        Some(question) => vec![question.to_string()],
        None => queue::open_human_items(paths, instance, &ticket.id)?,
    };
    // A question about the branch as it is names the head it was about.
    for id in &ticket.closing {
        if let Some(asked) = queue::get_item(paths, instance, id)?.head {
            ticket.accepted_head = Some(asked);
        }
    }
    let (outcome, actor) = if factory_answer {
        ("answered by factory", "factory")
    } else {
        ("answered by person", "operator")
    };
    if context {
        save_ticket(paths, instance, ticket)?;
        return close_settled(paths, instance, ticket, outcome, actor);
    }
    ticket.answer_pending = true;
    ticket.last_route_key = None;
    let current_state = ticket.state.clone();
    // The factory held the ticket while it was still being triaged (its
    // triage never ran to an end): the answer resumes triage, not define.
    let held_in_triage = ticket.hold.is_some()
        && ticket
            .history
            .iter()
            .rev()
            .find(|event| event.state != "ready-for-human")
            .is_none_or(|event| event.state == "needs-triage");
    let next_state = match current_state.as_str() {
        "ready-for-human" if held_in_triage => "needs-triage".to_string(),
        "blocked" | "ready-for-human" => "in-progress".to_string(),
        // Triage asked the reporter; the reply goes back to triage, or the
        // router would keep waiting on the reporter forever.
        "needs-info" => "needs-triage".to_string(),
        _ => current_state,
    };
    if ticket.state != next_state {
        ticket.state = next_state.clone();
        let event_time = now_iso();
        ticket.history.push(TicketEvent {
            at: event_time,
            actor: if factory_answer {
                "factory".to_string()
            } else {
                "operator".to_string()
            },
            state: next_state,
            note: Some("answer recorded".to_string()),
            answers: None,
        });
    }
    save_ticket(paths, instance, ticket)?;
    close_settled(paths, instance, ticket, outcome, actor)
}

fn close_settled(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &mut Ticket,
    outcome: &str,
    actor: &str,
) -> Result<()> {
    queue::close_human_items(paths, instance, &ticket.closing, outcome, actor)?;
    ticket.closing.clear();
    save_ticket(paths, instance, ticket)
}

pub fn exists(paths: &FactoryPaths, instance: &str, reference: &str) -> bool {
    let id = canonical_ticket_id(reference);
    is_safe_name(&id) && ticket_json_path(paths, instance, &id).exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{InstanceState, SeatState};
    use crate::util::write_json;

    fn fixture(tag: &str) -> (FactoryPaths, String, PathBuf) {
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-tickets-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_iso().replace(':', "-")
        ));
        let repo = home.join("repo");
        fs::create_dir_all(&repo).unwrap();
        let paths = FactoryPaths::with_home(home.join("home"));
        let name = "demo".to_string();
        fs::create_dir_all(paths.instance_dir(&name)).unwrap();
        let state = InstanceState {
            name: name.clone(),
            spec_name: "sdlc-factory".to_string(),
            spec_ref: "builtin:sdlc-factory".to_string(),
            cwd: repo.display().to_string(),
            host: "test-host".to_string(),
            created_at: now_iso(),
            updated_at: now_iso(),
            status: "running".to_string(),
            culture_path: None,
            paused: false,
            seats: vec![SeatState {
                address: format!("intake-triage@{name}"),
                pod: "intake".to_string(),
                member: "triage".to_string(),
                role: "triage".to_string(),
                runtime: "claude-code".to_string(),
                model: None,
                effort: None,
                policy: None,
                cwd: ".".to_string(),
                session: format!("factory-{name}-intake-triage"),
                startup_path: "startup.md".to_string(),
                skills: vec![],
                status: "running".to_string(),
                run_template: None,
                launch: None,
                started_for: None,
                agent: None,
            }],
        };
        write_json(&paths.instance_file(&name), &state).unwrap();
        (paths, name, repo)
    }

    #[test]
    fn concurrent_adds_get_distinct_ids() {
        let (paths, instance, repo) = fixture("race");
        let handles: Vec<_> = (0..8)
            .map(|index| {
                let paths = paths.clone();
                let instance = instance.clone();
                let repo = repo.clone();
                std::thread::spawn(move || {
                    ticket_add(
                        &paths,
                        &instance,
                        None,
                        &format!("Body {index}"),
                        Some(&repo),
                    )
                    .unwrap()
                    .0
                    .id
                })
            })
            .collect();
        let mut ids: Vec<String> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 8);
        assert_eq!(list_tickets(&paths, &instance).unwrap().len(), 8);
    }

    #[test]
    fn add_files_ticket_as_file_and_queues_triage_without_text() {
        let (paths, instance, repo) = fixture("add");
        let body = "Export orders as CSV.\n\nSECRET ISSUE DETAIL";
        let (ticket, item) = ticket_add(&paths, &instance, None, body, Some(&repo)).unwrap();
        assert_eq!(ticket.id, "t-1");
        assert_eq!(ticket.state, "needs-triage");
        assert_eq!(item.destination, "intake-triage@demo");
        assert_eq!(item.phase.as_deref(), Some("triage"));
        assert!(!item.summary.contains("Export"));
        let md = fs::read_to_string(paths.tickets_dir(&instance).join("t-1.md")).unwrap();
        assert!(md.contains("SECRET ISSUE DETAIL"));
        let events =
            serde_json::to_string(&crate::state::read_events(&paths, 10).unwrap()).unwrap();
        assert!(!events.contains("SECRET ISSUE DETAIL"));
        assert!(!events.contains("Export orders"));
    }

    #[test]
    fn ticket_state_and_reference_forms() {
        let (paths, instance, repo) = fixture("state");
        let (ticket, _) =
            ticket_add(&paths, &instance, Some("A title"), "body", Some(&repo)).unwrap();
        assert_eq!(canonical_ticket_id("T-1"), "t-1");
        assert_eq!(canonical_ticket_id("#1"), "t-1");
        let updated = set_ticket_state(
            &paths,
            &instance,
            "T-1",
            "ready-for-agent",
            Some("brief written"),
        )
        .unwrap();
        assert_eq!(updated.id, ticket.id);
        assert_eq!(updated.state, "ready-for-agent");
        assert!(set_ticket_state(&paths, &instance, "T-1", "nonsense", None).is_err());
    }

    #[test]
    fn answers_go_to_the_inbox_numbered_and_mark_pending() {
        let (paths, instance, repo) = fixture("answer");
        fs::create_dir_all(repo.join("docs/sdlc/t-1")).unwrap();
        let (_, _) = ticket_add(&paths, &instance, Some("A title"), "body", Some(&repo)).unwrap();
        let answer_path = append_answer(
            &paths,
            &instance,
            "T-1",
            "q1: keep it",
            Some("eunho"),
            false,
        )
        .unwrap();
        assert_eq!(answer_path, answer_path_for(&paths, &instance, "t-1", 1));
        let text = fs::read_to_string(&answer_path).unwrap();
        assert!(text.contains("## Answer 1: eunho at"));
        assert!(text.contains("q1: keep it"));
        assert!(text.contains("factory:human-answer"));
        // Nothing is written into the repository checkout.
        assert!(!repo.join("docs/sdlc/t-1/answers.md").exists());
        let second = append_answer(&paths, &instance, "T-1", "more", None, true).unwrap();
        assert_eq!(second, answer_path_for(&paths, &instance, "t-1", 2));
        let ticket = load_ticket(&paths, &instance, "T-1").unwrap();
        assert!(ticket.answer_pending);
        assert_eq!(ticket.answers_recorded, 2);
        assert_eq!(
            unconsumed_answers(&paths, &instance, &ticket, 1),
            vec![answer_path_for(&paths, &instance, "t-1", 2)]
        );
    }

    #[test]
    fn an_answer_left_by_a_crash_is_counted_and_never_overwritten() {
        let (paths, instance, repo) = fixture("answer-crash");
        let (_, _) = ticket_add(&paths, &instance, Some("A title"), "body", Some(&repo)).unwrap();
        // A crash after writing answer 1 but before saving the count.
        let orphan = answer_path_for(&paths, &instance, "t-1", 1);
        fs::create_dir_all(orphan.parent().unwrap()).unwrap();
        fs::write(&orphan, "first answer\n").unwrap();
        let next = append_answer(&paths, &instance, "T-1", "second", None, false).unwrap();
        assert_eq!(next, answer_path_for(&paths, &instance, "t-1", 2));
        assert_eq!(fs::read_to_string(&orphan).unwrap(), "first answer\n");
        let ticket = load_ticket(&paths, &instance, "T-1").unwrap();
        assert_eq!(ticket.answers_recorded, 2);
    }
}
