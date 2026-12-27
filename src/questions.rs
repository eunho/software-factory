//! Questions to a person: why one is asked, and what its card shows.
//!
//! A question is an open queue item for `human@<instance>`. What the item may
//! not carry is in a file of its own, `instances/<i>/questions/<item>.json`:
//! `/api/queue`, `factory queue list`, and `factory queue show` print the
//! whole item, and no agent's text may get there. The file is written under
//! the queue lock before the queue names a person, so an item that comes back
//! to a person never shows what belonged to it before.
//!
//! The reason is kept as facts (`Why`) and made into a sentence when it is
//! read. The sentence holds only words of the factory, names of steps and
//! seats, and counts. What an agent wrote, and the router's exact finding,
//! which may quote it, are apart from it and shown as text.

use crate::queue::{self, QueueItem};
use crate::sdlc::{self, Status, PHASES};
use crate::state::{self, FactoryPaths, InstanceState};
use crate::tickets::{self, Ticket};
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Why a person is asked: facts, without any agent's text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Why {
    /// A step is blocked and wrote questions.
    Asks {
        step: String,
    },
    /// A step is blocked and wrote none.
    Silent {
        step: String,
    },
    /// A step ended with `next: human`.
    LeavesNext {
        step: String,
    },
    TriesUsedUp {
        step: String,
        tries: u32,
    },
    /// The step's agent did not start, this many times in a row.
    NotStarted {
        step: String,
        starts: u32,
    },
    /// Nothing is queued, and nothing new came for so long.
    Stalled {
        minutes: i64,
    },
    /// Blocked on something that is no ticket, or on what is already over.
    CannotFollow,
    WaitForEachOther,
    /// Work taken back from agents that stopped responding.
    TakenBack {
        step: String,
        times: u32,
    },
    /// The step's changes reach outside its lane.
    OutsideLane {
        step: String,
    },
    /// The branch held other changes before triage ended.
    ChangedEarly,
    /// The pass of a judge does not count.
    Judgment {
        step: String,
    },
    /// The pushed result cannot be followed.
    Unfollowable {
        step: String,
    },
    HistoryReplaced,
    /// The factory's own checks cannot run.
    ChecksCannotRun,
    /// Neither the merge nor the split is proven.
    Unproven,
    /// Ship is due with blocker or major findings open.
    OpenFindings {
        count: usize,
    },
    /// The ticket itself is set to wait for a person.
    TicketWaits,
    /// A seat filed the question.
    Filed {
        seat: String,
    },
    /// A seat handed its work over.
    HandedOver {
        seat: String,
    },
    /// Anything else, a question from before this record included.
    #[default]
    #[serde(other)]
    Other,
}

/// `phase` as a step to name. A status is written by an agent, so anything
/// that is not a step of the cycle has no name.
pub fn step(phase: &str) -> String {
    let phase = phase.trim().to_ascii_lowercase();
    if phase == "triage" || PHASES.contains(&phase.as_str()) {
        phase
    } else {
        String::new()
    }
}

impl Why {
    /// Whether the exact finding of the factory is shown below the reason.
    fn shows_finding(&self) -> bool {
        matches!(
            self,
            Self::OutsideLane { .. }
                | Self::ChangedEarly
                | Self::Judgment { .. }
                | Self::Unfollowable { .. }
                | Self::HistoryReplaced
                | Self::ChecksCannotRun
                | Self::Unproven
                | Self::Other
        )
    }

    /// The reason, in one plain sentence.
    fn sentence(&self, has_ticket: bool) -> String {
        // Checked again here: the record is only a file.
        let the = |name: &str| match step(name) {
            known if known.is_empty() => "A step".to_string(),
            known => format!("The {known} step"),
        };
        let times = |count: u32| match count {
            1 => "once".to_string(),
            count => format!("{count} times"),
        };
        let seat_name = |address: &str| {
            let name = address.split('@').next().unwrap_or_default();
            if is_safe_name(name) {
                format!("The {name} seat")
            } else {
                "A seat".to_string()
            }
        };
        match self {
            Self::Asks { step } => format!("{} is blocked and waits for your answer.", the(step)),
            Self::Silent { step } => {
                format!("{} is blocked, but it wrote no question.", the(step))
            }
            Self::LeavesNext { step } => {
                format!("{} leaves it to you what comes next.", the(step))
            }
            Self::TriesUsedUp { step, tries } => {
                format!("{} has used up its tries: it had {tries}.", the(step))
            }
            Self::NotStarted { step, starts } => format!(
                "{} cannot start: its agent failed to start {}.",
                the(step),
                match starts {
                    1 => "once".to_string(),
                    starts => format!("{starts} times in a row"),
                }
            ),
            Self::Stalled { minutes } => format!(
                "Nothing is queued for this ticket, and nothing new has come for {minutes} minutes."
            ),
            Self::CannotFollow => {
                "The work is blocked and waits for something the factory cannot follow.".to_string()
            }
            Self::WaitForEachOther => {
                "The work is blocked by tickets that wait for each other.".to_string()
            }
            Self::TakenBack { step: name, times: count } => format!(
                "The agents on {} stopped responding, and the work was taken back {}.",
                match step(name) {
                    known if known.is_empty() => "this work".to_string(),
                    known => format!("the {known} step"),
                },
                times(*count)
            ),
            Self::OutsideLane { step } => {
                format!("{} changed files that it may not change.", the(step))
            }
            Self::ChangedEarly => "The branch changes files that the triage step may not change; your answer accepts the branch as it is.".to_string(),
            Self::Judgment { step } => format!("{} passed, but its result does not count.", the(step)),
            Self::Unfollowable { step } => {
                format!("{} pushed a result that the factory cannot follow.", the(step))
            }
            Self::HistoryReplaced => "The history of the ticket's branch was replaced.".to_string(),
            Self::ChecksCannotRun => "The factory's own checks cannot run.".to_string(),
            Self::Unproven => "The factory cannot prove that the ticket is finished.".to_string(),
            Self::OpenFindings { count } => format!(
                "The ship step is due, but {} still open.",
                if *count == 1 {
                    "1 blocker or major finding is".to_string()
                } else {
                    format!("{count} blocker or major findings are")
                }
            ),
            Self::TicketWaits => "The ticket is set to wait for a person.".to_string(),
            Self::Filed { seat } => format!("{} filed this question for you.", seat_name(seat)),
            Self::HandedOver { seat } => {
                format!("{} handed this work over to you.", seat_name(seat))
            }
            Self::Other => format!(
                "The factory needs your decision on this {}.",
                if has_ticket { "ticket" } else { "work" }
            ),
        }
    }
}

/// What a new question is asked for (`queue::NewQueueItem::asked`).
#[derive(Debug, Clone, Default)]
pub struct Asked {
    pub why: Why,
    /// The router's exact reason. Kept only where the card shows it.
    pub finding: Option<String>,
    /// What was written with it: the body, or the note of a handoff.
    pub body: Option<String>,
    /// The text of the body file, as it was then.
    pub file: Option<String>,
}

/// The longest text a card shows, and the longest note the lead may leave.
pub const MAX_TEXT: usize = 8000;

/// Text as it was written, up to `MAX_TEXT` characters.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Text {
    text: String,
    /// It went on.
    #[serde(default)]
    cut: bool,
}

impl Text {
    fn new(text: String) -> Option<Self> {
        let kept = crate::util::truncate_chars(&text, MAX_TEXT);
        (!text.trim().is_empty()).then_some(Self {
            cut: kept.len() < text.len(),
            text: kept,
        })
    }
}

/// What `factory queue create` asks a person: who files it, and the text.
/// `None` when the item is not for a person. The file is read here, once, so
/// nothing that is put in its place later is ever shown.
pub fn filed(
    paths: &FactoryPaths,
    instance: &str,
    destination: &str,
    body: Option<&str>,
    file: Option<&Path>,
) -> Option<Asked> {
    let state = state::load_instance(paths, instance).ok()?;
    if !matches!(
        state::resolve_destination(&state, destination),
        Ok(state::ResolvedDestination::Human)
    ) {
        return None;
    }
    Some(Asked {
        why: match queue::calling_seat(&state) {
            Ok(Some(seat)) => Why::Filed { seat },
            _ => Why::Other,
        },
        finding: None,
        body: body.map(str::to_string),
        file: file.and_then(read_start),
    })
}

/// The start of a regular file, a little more than a card shows.
fn read_start(path: &Path) -> Option<String> {
    use std::io::Read as _;
    // Asked first: opening a pipe would wait for a writer.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        // No character is longer than four bytes.
        .take(4 * (MAX_TEXT as u64 + 1))
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The file of one question.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Record {
    item: String,
    /// When the item reached the person: not `created_at` for work that was
    /// handed over.
    asked_at: String,
    #[serde(default)]
    why: Why,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    finding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<Text>,
}

fn record_path(paths: &FactoryPaths, instance: &str, id: &str) -> Result<PathBuf> {
    if !is_safe_name(id) {
        bail!("invalid queue item id '{id}'");
    }
    Ok(paths
        .instance_dir(instance)
        .join("questions")
        .join(format!("{id}.json")))
}

/// Start the file of an item that now waits for a person. The caller holds
/// the queue lock and has not saved the queue yet.
pub(crate) fn begin(paths: &FactoryPaths, instance: &str, id: &str, asked: Asked) -> Result<()> {
    let finding = asked.finding.filter(|_| asked.why.shows_finding());
    write_json(
        &record_path(paths, instance, id)?,
        &Record {
            item: id.to_string(),
            asked_at: now_iso(),
            why: asked.why,
            finding,
            body: asked.body.and_then(Text::new),
            file: asked.file.and_then(Text::new),
        },
    )
}

/// The file of `item`. A question from before there were any, or one whose
/// file cannot be read, has the general reason.
fn load(paths: &FactoryPaths, instance: &str, item: &QueueItem) -> Record {
    record_path(paths, instance, &item.id)
        .and_then(|path| read_json::<Record>(&path))
        .ok()
        .filter(|record| record.item == item.id)
        .unwrap_or_else(|| Record {
            item: item.id.clone(),
            asked_at: item.created_at.clone(),
            ..Record::default()
        })
}

/// What the card of one question shows. `status` is the ticket's pushed one.
fn card(instance: &str, item: &QueueItem, record: &Record, status: Option<&Status>) -> Value {
    let routed = item.source.as_deref() == Some(sdlc::ROUTER_SOURCE)
        && !matches!(record.why, Why::HandedOver { .. });
    let about = status.filter(|_| routed);
    // Only the question this very status caused is the step's own.
    let asking = status
        .filter(|status| item.basis.is_some() && sdlc::question_of(status) == item.basis && routed);
    let rank = |severity: &str| match severity.trim().to_ascii_lowercase().as_str() {
        "blocker" => 0,
        "major" => 1,
        _ => 2,
    };
    let mut findings = about.map(Status::open_findings).unwrap_or_default();
    findings.sort_by_key(|finding| rank(&finding.severity));
    json!({
        "id": item.id,
        "instance": instance,
        "ticket": item.ticket.as_deref().map(str::to_ascii_uppercase),
        "summary": item.summary,
        "phase": item.phase,
        "created_at": item.created_at,
        "reason": record.why.sentence(item.ticket.is_some()),
        "finding": record.finding,
        "body": record.body,
        "file": record.file,
        "status_summary": about.and_then(|status| status.summary.as_deref()),
        "findings": findings
            .iter()
            .map(|finding| json!({
                "id": finding.id,
                "severity": finding.severity,
                "title": finding.title,
            }))
            .collect::<Vec<_>>(),
        // The step that asks, when it has a name.
        "step": asking.map(|status| step(&status.phase)).filter(|step| !step.is_empty()),
        "questions": asking.map(|status| status.questions.as_slice()).unwrap_or_default(),
    })
}

/// The status the ticket's branch had when the dispatcher last fetched it:
/// nobody who looks at a question waits for a remote.
pub(crate) fn pushed_status(ticket: &Ticket) -> Option<Status> {
    let artifact_dir = sdlc::ticket_config(ticket)
        .map(|config| config.artifact_dir)
        .unwrap_or_else(|_| "docs/sdlc".to_string());
    crate::branch::read_ticket_status(Path::new(&ticket.repo), &artifact_dir, &ticket.id, false)
        .raw
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
}

fn is_question(item: &QueueItem) -> bool {
    item.status.is_open() && item.destination.starts_with("human@")
}

/// The open questions of one ticket, whose pushed status the caller has read.
pub(crate) fn of_ticket(
    paths: &FactoryPaths,
    state: &InstanceState,
    items: &[QueueItem],
    ticket: &str,
    status: Option<&Status>,
) -> Vec<Value> {
    let instance = state.name.as_str();
    items
        .iter()
        .filter(|item| is_question(item) && item.ticket.as_deref() == Some(ticket))
        .map(|item| card(instance, item, &load(paths, instance, item), status))
        .collect()
}

/// Every open question of every instance, for `GET /api/questions`.
pub fn open(paths: &FactoryPaths) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    for state in state::list_instances(paths)? {
        let instance = state.name.as_str();
        // One read per ticket, however many questions it has.
        let mut read: BTreeMap<String, Option<Status>> = BTreeMap::new();
        for item in queue::load_all_items(paths, instance)?
            .iter()
            .filter(|item| is_question(item))
        {
            let status = item.ticket.as_ref().and_then(|ticket| {
                read.entry(ticket.clone())
                    .or_insert_with(|| {
                        tickets::load_ticket(paths, instance, ticket)
                            .ok()
                            .and_then(|ticket| pushed_status(&ticket))
                    })
                    .as_ref()
            });
            all.push(card(instance, item, &load(paths, instance, item), status));
        }
    }
    Ok(all)
}
