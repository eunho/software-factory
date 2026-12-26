//! What a person can do from the dashboard. Each action calls the function
//! behind the matching command, as the operator.
//!
//! An action needs the page key, which `factory open` hands to the browser.
//! It keeps out other web sites and other accounts on the machine. It does
//! not keep out an agent that runs as the same user and reads the key file.

use crate::hub::{HttpResponse, HubContext};
use crate::projects::{self, AddProject};
use crate::state::{load_instance, FactoryPaths};
use crate::{runner, sdlc, supervise, tickets};
use anyhow::{bail, Context, Result};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The largest action body: a long ticket fits.
pub const MAX_BODY: usize = 256 * 1024;

/// Set by an action so the dispatcher's next pass starts at once.
pub static WAKE: AtomicBool = AtomicBool::new(false);

fn key_path(paths: &FactoryPaths) -> PathBuf {
    paths.state_dir().join("page.key")
}

/// Write a file only its owner can read, complete or not at all.
fn write_private(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let draft = crate::util::temp_sibling(path);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(&draft)?.write_all(text.as_bytes())?;
    fs::rename(&draft, path).with_context(|| format!("write {}", path.display()))
}

/// The page key, made on first use.
pub fn page_key(paths: &FactoryPaths) -> Result<String> {
    let path = key_path(paths);
    if let Ok(key) = fs::read_to_string(&path) {
        if key.trim().len() >= 32 {
            return Ok(key.trim().to_string());
        }
    }
    let mut bytes = [0u8; 32];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .context("read random bytes for the page key")?;
    let key: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    write_private(&path, &key)?;
    Ok(key)
}

/// A private file that sends the browser to the page with its key. The key
/// is in the part of the address that is never sent to a server, and not on
/// a command line, where other accounts could read it.
pub fn doorway(paths: &FactoryPaths, url: &str) -> Result<PathBuf> {
    let path = paths.state_dir().join("open.html");
    let key = page_key(paths)?;
    write_private(
        &path,
        &format!(
            "<!doctype html><meta charset=\"utf-8\"><title>Software Factory</title><script>location.replace(\"{url}#key={key}\")</script>"
        ),
    )?;
    Ok(path)
}

/// The request facts an action is judged by.
#[derive(Debug, Default)]
pub struct Caller<'a> {
    pub key: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub host: Option<&'a str>,
    pub content_type: Option<&'a str>,
}

fn refused(caller: &Caller<'_>, context: &HubContext) -> Option<(u16, &'static str)> {
    if context.require_token {
        // Its page is not on this machine, and nothing encrypts the key.
        return Some((
            403,
            "actions work only on a hub that listens on this machine",
        ));
    }
    if !caller.content_type.is_some_and(|kind| {
        kind.trim()
            .to_ascii_lowercase()
            .starts_with("application/json")
    }) {
        return Some((400, "send JSON"));
    }
    if let Some(origin) = caller.origin {
        let own = caller.host.map(|host| format!("http://{host}"));
        if own.as_deref() != Some(origin) {
            return Some((403, "this page may not act here"));
        }
    }
    let key = page_key(&context.paths).unwrap_or_default();
    let given = caller.key.unwrap_or("").trim();
    if key.is_empty() || !crate::hub::constant_time_eq(given.as_bytes(), key.as_bytes()) {
        return Some((403, "locked"));
    }
    None
}

pub fn is_action(path: &str) -> bool {
    path.starts_with("/api/do/")
}

pub fn respond(path: &str, caller: &Caller<'_>, body: &[u8], context: &HubContext) -> HttpResponse {
    if let Some((status, why)) = refused(caller, context) {
        return HttpResponse::json(status, &json!({"error": why}));
    }
    perform(path.trim_start_matches("/api/do/"), body, &context.paths)
}

/// The answer to a body over `MAX_BODY`.
pub fn too_long() -> HttpResponse {
    HttpResponse::json(413, &json!({"error": "too long"}))
}

/// Do action `name` as the person. The caller has already shown to be one.
pub fn perform(name: &str, body: &[u8], paths: &FactoryPaths) -> HttpResponse {
    match act(name, body, paths) {
        Ok(Some(value)) => {
            WAKE.store(true, Ordering::Relaxed);
            HttpResponse::json(200, &value)
        }
        Ok(None) => HttpResponse::json(404, &json!({"error": "not found"})),
        Err(error) => HttpResponse::json(400, &json!({"error": format!("{error:#}")})),
    }
}

#[derive(Deserialize)]
struct Source {
    source: String,
}

#[derive(Deserialize)]
struct ProjectMove {
    project: String,
    to: String,
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
struct NewTicket {
    project: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct Answer {
    project: String,
    ticket: String,
    question: String,
    text: String,
}

#[derive(Deserialize)]
struct TicketMove {
    project: String,
    ticket: String,
    to: String,
}

#[derive(Deserialize)]
struct IssuesMove {
    project: String,
    on: bool,
}

#[derive(Deserialize)]
struct UpdateMove {
    project: String,
    to: String,
}

#[derive(Deserialize)]
struct MachineMove {
    /// Empty: this computer, which no safe name can be.
    name: String,
    to: String,
    #[serde(default)]
    destination: String,
}

#[derive(Deserialize)]
struct TeamChange {
    /// None: every project.
    project: Option<String>,
    roles: std::collections::BTreeMap<String, Option<crate::team::RoleSetting>>,
}

fn parse<T: DeserializeOwned>(body: &[u8]) -> Result<T> {
    serde_json::from_slice(body).context("the request is not complete")
}

fn act(name: &str, body: &[u8], paths: &FactoryPaths) -> Result<Option<Value>> {
    let value = match name {
        "inspect" => {
            let Source { source } = parse(body)?;
            json!(projects::inspect(paths, &source)?)
        }
        "add-project" => {
            let wanted: AddProject = parse(body)?;
            let report = projects::add(paths, &wanted)?;
            json!({"project": report.instance, "status": report.status, "errors": report.errors})
        }
        "project" => {
            let ProjectMove { project, to, force } = parse(body)?;
            known(paths, &project)?;
            match to.as_str() {
                "pause" => projects::set_paused(paths, &project, true)?,
                "resume" => projects::set_paused(paths, &project, false)?,
                "stop" => supervise::down(paths, Some(&project), force).map(|_| ())?,
                "start" => projects::start(paths, &project).map(|_| ())?,
                _ => bail!("unknown project action"),
            }
            json!({"project": project})
        }
        "add-ticket" => {
            let NewTicket {
                project,
                title,
                text,
            } = parse(body)?;
            known(paths, &project)?;
            if title.trim().is_empty() && text.trim().is_empty() {
                bail!("write what you want done");
            }
            let (ticket, item) =
                tickets::ticket_add_with(paths, &project, Some(&title), &text, None, None)?;
            if let Some(item) = &item {
                let _ = supervise::nudge_item(paths, &project, &item.destination, &item.id);
            }
            json!({"ticket": ticket.reference(), "warning": sdlc::policy_problem(&ticket)})
        }
        "answer" => {
            let Answer {
                project,
                ticket,
                question,
                text,
            } = parse(body)?;
            known(paths, &project)?;
            let author = std::env::var("USER").unwrap_or_else(|_| "operator".to_string());
            // `question` makes sure the answer is to what was on the screen.
            sdlc::answer_question(
                paths,
                &project,
                &ticket,
                &text,
                Some(&author),
                false,
                Some(&question),
            )?;
            json!({"ticket": ticket})
        }
        "ticket" => {
            let TicketMove {
                project,
                ticket,
                to,
            } = parse(body)?;
            known(paths, &project)?;
            let now = tickets::load_ticket(paths, &project, &ticket)?.state;
            // The page may be behind: each move has the state it is for.
            match (to.as_str(), now.as_str()) {
                ("approve", tickets::PROPOSED) | ("reopen", "wontfix") => {
                    tickets::set_ticket_state(paths, &project, &ticket, "needs-triage", None)?;
                }
                ("decline", tickets::PROPOSED) => {
                    tickets::set_ticket_state(paths, &project, &ticket, "wontfix", None)?;
                }
                ("cancel", now) if !matches!(now, "done" | "wontfix") => {
                    runner::cancel(paths, &project, &ticket)?;
                }
                ("approve" | "reopen" | "decline" | "cancel", now) => {
                    bail!("the ticket is now {now}; look again")
                }
                _ => bail!("unknown ticket action"),
            }
            json!({"ticket": ticket})
        }
        "issues" => {
            let IssuesMove { project, on } = parse(body)?;
            known(paths, &project)?;
            crate::issues::choose(paths, &project, on)?;
            json!({"project": project, "on": on})
        }
        "update" => {
            let UpdateMove { project, to } = parse(body)?;
            known(paths, &project)?;
            match to.as_str() {
                "on" => crate::update::choose(paths, &project, true)?,
                "off" => crate::update::choose(paths, &project, false)?,
                "now" => crate::update::start(paths, &project)?,
                _ => bail!("unknown update action"),
            }
            json!({"project": project})
        }
        "agents" => {
            let TeamChange { project, roles } = parse(body)?;
            if let Some(project) = &project {
                known(paths, project)?;
            }
            json!({"waiting": crate::team::change(paths, project.as_deref(), roles)?})
        }
        "machine" => {
            let MachineMove {
                name,
                to,
                destination,
            } = parse(body)?;
            // The hub's next round starts at once. Without a hub, as through
            // `api --do`, a running one covers it in its next round.
            let soon = || crate::machines::WAKE.store(true, Ordering::Relaxed);
            match to.as_str() {
                "add" => {
                    crate::machines::add(paths, &name, &destination)?;
                    soon();
                }
                "remove" => crate::machines::remove(paths, &name)?,
                "check" => {
                    if !name.is_empty() {
                        crate::machines::known(paths, &name)?;
                    }
                    soon();
                }
                _ => bail!("unknown machine action"),
            }
            json!({"name": name})
        }
        _ => return Ok(None),
    };
    Ok(Some(value))
}

/// A project named by a page is looked up, never used as a path unchecked.
fn known(paths: &FactoryPaths, project: &str) -> Result<()> {
    if !crate::util::is_safe_name(project) {
        bail!("unknown project");
    }
    load_instance(paths, project).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(tag: &str) -> HubContext {
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-actions-{tag}-{}-{}",
            std::process::id(),
            crate::util::now_iso().replace(':', "-")
        ));
        HubContext {
            paths: FactoryPaths::with_home(home),
            host: "127.0.0.1".to_string(),
            port: 4790,
            token: None,
            require_token: false,
        }
    }

    #[test]
    fn an_action_needs_the_key_and_the_page_itself() {
        let mut ctx = context("key");
        let key = page_key(&ctx.paths).unwrap();
        assert_eq!(key.len(), 64);
        assert_eq!(page_key(&ctx.paths).unwrap(), key);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            doorway(&ctx.paths, "http://127.0.0.1:4790/").unwrap();
            for file in ["page.key", "open.html"] {
                let path = ctx.paths.state_dir().join(file);
                let mode = fs::metadata(path).unwrap().permissions().mode();
                assert_eq!(mode & 0o077, 0, "{file}");
            }
        }
        let own = || Caller {
            key: Some(&key),
            origin: Some("http://127.0.0.1:4790"),
            host: Some("127.0.0.1:4790"),
            content_type: Some("application/json"),
        };
        let try_it = |caller: Caller<'_>, ctx: &HubContext| {
            respond("/api/do/nothing", &caller, b"{}", ctx).status
        };
        // Let in, and then there is no such action.
        assert_eq!(try_it(own(), &ctx), 404);
        for (caller, status) in [
            (Caller { key: None, ..own() }, 403),
            (
                Caller {
                    key: Some("wrong"),
                    ..own()
                },
                403,
            ),
            (
                Caller {
                    key: Some(""),
                    ..own()
                },
                403,
            ),
            (
                Caller {
                    origin: Some("http://evil.example"),
                    ..own()
                },
                403,
            ),
            (
                Caller {
                    origin: Some("null"),
                    ..own()
                },
                403,
            ),
            // A plain form post, which a browser sends across sites unasked.
            (
                Caller {
                    content_type: Some("text/plain"),
                    ..own()
                },
                400,
            ),
            (
                Caller {
                    content_type: None,
                    ..own()
                },
                400,
            ),
        ] {
            assert_eq!(try_it(caller, &ctx), status);
        }
        ctx.require_token = true;
        assert_eq!(try_it(own(), &ctx), 403);
    }

    #[test]
    fn a_project_name_is_never_a_path() {
        let ctx = context("path");
        for project in ["../x", "", "a/b", "nobody"] {
            let body = json!({"project": project, "to": "pause"}).to_string();
            assert!(act("project", body.as_bytes(), &ctx.paths).is_err());
        }
    }
}
