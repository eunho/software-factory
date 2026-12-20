use crate::queue::{self, NewQueueItem, QueueItem};
use crate::state::{emit_event, load_instance, seat_for_role, FactoryPaths, NewEvent};
use crate::util::{
    is_safe_name, normalize_ticket_id, now_iso, read_json, truncate_chars, write_json, write_text,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketEvent {
    pub at: String,
    pub actor: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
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
    #[serde(default)]
    pub history: Vec<TicketEvent>,
}

impl Ticket {
    pub fn reference(&self) -> String {
        self.id.to_ascii_uppercase()
    }
}

pub const TICKET_STATES: &[&str] = &[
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

fn ticket_md_path(paths: &FactoryPaths, instance: &str, id: &str) -> PathBuf {
    paths.tickets_dir(instance).join(format!("{id}.md"))
}

pub fn ticket_file_path(paths: &FactoryPaths, instance: &str, ticket: &Ticket) -> PathBuf {
    let extension = if ticket.id.is_empty() { "md" } else { "md" };
    let _ = extension;
    ticket_md_path(paths, instance, &ticket.id)
}

pub fn load_ticket(paths: &FactoryPaths, instance: &str, reference: &str) -> Result<Ticket> {
    let id = canonical_ticket_id(reference);
    let path = ticket_json_path(paths, instance, &id);
    if !path.exists() {
        bail!("ticket '{reference}' not found in instance '{instance}'");
    }
    read_json(&path)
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

fn next_ticket_number(paths: &FactoryPaths, instance: &str) -> Result<u64> {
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
    let instance_state = load_instance(paths, instance)?;
    let triage = seat_for_role(&instance_state, "triage").context(
        "instance has no triage seat; use a factory with a seat whose member id or role is 'triage'",
    )?;
    let repo = match repo_override {
        Some(path) => path.to_path_buf(),
        None => crate::util::git_root(Path::new(&instance_state.cwd))
            .unwrap_or_else(|| PathBuf::from(&instance_state.cwd)),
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

    let mut ticket = Ticket {
        id: id.clone(),
        title: derived_title,
        state: "needs-triage".to_string(),
        category: None,
        repo: repo.display().to_string(),
        created_at: now.clone(),
        updated_at: now.clone(),
        queue_item: None,
        queued_phase: None,
        last_route_key: None,
        answer_pending: false,
        history: vec![TicketEvent {
            at: now.clone(),
            actor: "factory".to_string(),
            state: "needs-triage".to_string(),
            note: None,
        }],
    };
    save_ticket(paths, instance, &ticket)?;

    let md_path = ticket_md_path(paths, instance, &id);
    let item = queue::create_item(
        paths,
        instance,
        NewQueueItem {
            destination: triage.address.clone(),
            summary: format!("Triage {reference}"),
            body: None,
            body_file: Some(md_path.display().to_string()),
            source: Some("local".to_string()),
            ticket: Some(id.clone()),
            phase: Some("triage".to_string()),
            context: vec![md_path.display().to_string()],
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
    Ok((ticket, item))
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
    let mut ticket = load_ticket(paths, instance, reference)?;
    let now = now_iso();
    ticket.state = normalized_state.clone();
    ticket.last_route_key = None;
    ticket.updated_at = now.clone();
    ticket.history.push(TicketEvent {
        at: now,
        actor: std::env::var("FACTORY_SEAT").unwrap_or_else(|_| "operator".to_string()),
        state: normalized_state.clone(),
        note: note.map(str::to_string),
    });
    save_ticket(paths, instance, &ticket)?;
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
    let mut ticket = load_ticket(paths, instance, ticket_ref)?;
    if text.trim().is_empty() {
        bail!("answer text must not be empty");
    }
    let repo = PathBuf::from(&ticket.repo);
    let artifact_dir = crate::sdlc::read_config(&repo)
        .map(|config| config.artifact_dir)
        .unwrap_or_else(|_| "docs/sdlc".to_string());
    let answer_path = repo.join(&artifact_dir).join(&ticket.id).join("answers.md");
    let now = now_iso();
    let actor = if factory_answer {
        format!(
            "The factory, for the operator ({})",
            author.unwrap_or("factory")
        )
    } else {
        author.unwrap_or("operator").to_string()
    };
    let mut existing = fs::read_to_string(&answer_path).unwrap_or_default();
    if !existing.is_empty() && !existing.ends_with('\n') {
        existing.push('\n');
    }
    existing.push_str(&format!("\n## {actor} at {now}\n\n"));
    if factory_answer {
        existing.push_str("<!-- factory:answered -->\n\n");
    } else {
        existing.push_str("<!-- factory:human-answer -->\n\n");
    }
    existing.push_str(text.trim());
    existing.push('\n');
    write_text(&answer_path, &existing)?;

    ticket.answer_pending = true;
    ticket.last_route_key = None;
    let current_state = ticket.state.clone();
    let next_state = if current_state == "blocked" || current_state == "ready-for-human" {
        "in-progress".to_string()
    } else {
        current_state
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
        });
    }
    save_ticket(paths, instance, &ticket)?;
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
                policy: None,
                cwd: ".".to_string(),
                session: format!("factory-{name}-intake-triage"),
                startup_path: "startup.md".to_string(),
                skills: vec![],
                status: "running".to_string(),
            }],
        };
        write_json(&paths.instance_file(&name), &state).unwrap();
        (paths, name, repo)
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
    fn answer_is_appended_verbatim_and_marks_pending() {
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
        let text = fs::read_to_string(answer_path).unwrap();
        assert!(text.contains("## eunho at"));
        assert!(text.contains("q1: keep it"));
        assert!(text.contains("factory:human-answer"));
        let ticket = load_ticket(&paths, &instance, "T-1").unwrap();
        assert!(ticket.answer_pending);
    }
}
