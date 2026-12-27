//! What a person can do from the dashboard. Each action calls the function
//! behind the matching command, as the operator.
//!
//! An action needs the page key, which `factory open` hands to the browser.
//! It keeps out other web sites and other accounts on the machine. It does
//! not keep out an agent that runs as the same user and reads the key file.
//! One request needs no key: `unlock`, which opens the page with its key for
//! the person at this computer and tells the asker nothing.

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
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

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

/// The pages of `app.js` that have an address of their own.
const PLACES: [&str; 9] = [
    "home", "needs", "work", "projects", "add", "new", "agents", "machines", "settings",
];

/// Whether `place` is an address of the page, such as `#/needs`. It is
/// written into a script beside the key, so nothing else is let through.
fn is_place(place: &str) -> bool {
    place.len() <= 512
        && place.strip_prefix("#/").is_some_and(|rest| {
            PLACES.contains(&rest.split('/').next().unwrap_or(""))
                && rest
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-%@/".contains(&byte))
        })
}

/// A private file that sends the browser to the page with its key, at `place`
/// when that is one. The key is in the part of the address that is never sent
/// to a server, and not on a command line, where other accounts could read it.
///
/// `address` is where the hub's own socket listens, never a name: another
/// account can listen where a name leads. Beyond loopback the file has no key:
/// the hub refuses every action there, and nothing encrypts the key.
pub fn doorway(paths: &FactoryPaths, address: SocketAddr, place: Option<&str>) -> Result<PathBuf> {
    let path = paths.state_dir().join("open.html");
    // Without the scope of an IPv6 address, which no URL can have.
    let url = format!("http://{}/", SocketAddr::new(address.ip(), address.port()));
    let place = place.filter(|place| is_place(place));
    let fragment = if address.ip().is_loopback() {
        let place = place
            .map(|place| format!("&place={}", &place[1..]))
            .unwrap_or_default();
        format!("#key={}{place}", page_key(paths)?)
    } else {
        place.unwrap_or_default().to_string()
    };
    write_private(
        &path,
        &format!(
            "<!doctype html><meta charset=\"utf-8\"><title>Software Factory</title><script>location.replace(\"{url}{fragment}\")</script>"
        ),
    )?;
    Ok(path)
}

/// The system command that opens a file in the default browser.
pub const OPENER: &str = if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

/// After an opening that worked, `unlock` opens nothing for this long.
const OPEN_AGAIN: Duration = Duration::from_secs(30);

/// An opener that still runs after this long counts as opened: `xdg-open` can
/// stay until the browser closes.
const OPENER_WAIT: Duration = Duration::from_secs(4);

/// How `unlock` opens the page, and its last opening: one for the whole hub.
#[derive(Debug)]
pub struct Opener {
    program: PathBuf,
    /// When it ended and whether it worked. Held during an opening.
    last: Mutex<Option<(Instant, bool)>>,
}

impl Opener {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            last: Mutex::new(None),
        }
    }

    /// Open `door`, and tell whether that worked.
    fn open(&self, door: &Path) -> bool {
        let mut command = Command::new(&self.program);
        command
            .arg(door)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        let Ok(mut child) = command.spawn() else {
            return false;
        };
        let due = Instant::now() + OPENER_WAIT;
        while Instant::now() < due {
            match child.try_wait() {
                Ok(Some(status)) => return status.success(),
                Ok(None) => std::thread::sleep(Duration::from_millis(25)),
                Err(_) => return false,
            }
        }
        std::thread::spawn(move || child.wait());
        true
    }
}

/// The request facts an action is judged by.
#[derive(Debug, Default)]
pub struct Caller<'a> {
    pub key: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub host: Option<&'a str>,
    pub content_type: Option<&'a str>,
}

/// The guards of the port, which every action has.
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
    None
}

fn has_key(caller: &Caller<'_>, context: &HubContext) -> bool {
    let key = page_key(&context.paths).unwrap_or_default();
    let given = caller.key.unwrap_or("").trim();
    !key.is_empty() && crate::hub::constant_time_eq(given.as_bytes(), key.as_bytes())
}

pub fn is_action(path: &str) -> bool {
    path.starts_with("/api/do/")
}

pub fn respond(path: &str, caller: &Caller<'_>, body: &[u8], context: &HubContext) -> HttpResponse {
    if let Some((status, why)) = refused(caller, context) {
        return HttpResponse::json(status, &json!({"error": why}));
    }
    if path == "/api/do/unlock" {
        return unlock(body, context);
    }
    if !has_key(caller, context) {
        return HttpResponse::json(403, &json!({"error": "locked"}));
    }
    perform(path.trim_start_matches("/api/do/"), body, &context.paths)
}

/// Open the unlocked page in this computer's default browser, as `factory
/// open` does. The answer holds neither the key nor the file that carries it.
fn unlock(body: &[u8], context: &HubContext) -> HttpResponse {
    let arrived = Instant::now();
    let Ok(body) = serde_json::from_slice::<Value>(body) else {
        return HttpResponse::json(400, &json!({"error": "the request is not complete"}));
    };
    let mut last = context
        .opener
        .last
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let worked = match *last {
        Some((ended, true)) if ended.elapsed() < OPEN_AGAIN => {
            return HttpResponse::json(200, &json!({"opened": "before"}));
        }
        // It failed while this request waited for it: trying again for each
        // that waited would keep the last one waiting too long.
        Some((ended, false)) if ended >= arrived => false,
        _ => {
            // Never a name, nor the port the request gives: another account
            // can listen there, and would receive the key.
            let place = body.get("place").and_then(Value::as_str);
            let worked = context.address.is_some_and(|address| {
                doorway(&context.paths, address, place).is_ok_and(|door| context.opener.open(&door))
            });
            *last = Some((Instant::now(), worked));
            worked
        }
    };
    if worked {
        HttpResponse::json(200, &json!({"opened": "now"}))
    } else {
        let why = "No browser could be opened. Run `factory open` in a terminal on the computer the factory runs on.";
        HttpResponse::json(500, &json!({"error": why}))
    }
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
            address: Some(([127, 0, 0, 1], 4790).into()),
            token: None,
            require_token: false,
            // No test opens a window.
            opener: Opener::new("/nonexistent/opener"),
        }
    }

    /// A hub whose opener notes its arguments in `calls`, then does `then`.
    #[cfg(unix)]
    fn unlockable(tag: &str, then: &str) -> HubContext {
        use std::os::unix::fs::PermissionsExt as _;
        let mut ctx = context(tag);
        fs::create_dir_all(&ctx.paths.home).unwrap();
        let program = ctx.paths.home.join("opener");
        let calls = ctx.paths.home.join("calls");
        let text = format!("#!/bin/sh\necho \"$@\" >>'{}'\n{then}\n", calls.display());
        fs::write(&program, text).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        ctx.opener = Opener::new(program);
        ctx
    }

    fn calls(ctx: &HubContext) -> Vec<String> {
        let text = fs::read_to_string(ctx.paths.home.join("calls")).unwrap_or_default();
        text.lines().map(str::to_string).collect()
    }

    fn door(ctx: &HubContext) -> PathBuf {
        ctx.paths.state_dir().join("open.html")
    }

    fn asker() -> Caller<'static> {
        Caller {
            key: None,
            origin: Some("http://127.0.0.1:4790"),
            host: Some("127.0.0.1:4790"),
            content_type: Some("application/json; charset=utf-8"),
        }
    }

    /// The status and the text of the answer to a request to unlock.
    fn ask(ctx: &HubContext, body: &str) -> (u16, String) {
        let response = respond("/api/do/unlock", &asker(), body.as_bytes(), ctx);
        (response.status, response.body_text())
    }

    fn opened(ctx: &HubContext, body: &str) -> String {
        let (status, text) = ask(ctx, body);
        assert_eq!(status, 200, "{text}");
        let said: Value = serde_json::from_str(&text).unwrap();
        said["opened"].as_str().unwrap().to_string()
    }

    /// Let the 30 seconds of the last opening pass.
    fn later(ctx: &HubContext) {
        let mut last = ctx.opener.last.lock().unwrap();
        let (ended, worked) = last.unwrap();
        *last = Some((ended.checked_sub(OPEN_AGAIN).unwrap(), worked));
    }

    #[cfg(unix)]
    #[test]
    fn unlock_needs_no_key_and_gives_nothing_away() {
        use std::os::unix::fs::PermissionsExt as _;
        let ctx = unlockable("unlock", "cat \"$1\"");
        let (status, said) = ask(&ctx, r##"{"place": "#/needs"}"##);
        assert_eq!(status, 200, "{said}");
        assert_eq!(
            serde_json::from_str::<Value>(&said).unwrap(),
            json!({"opened": "now"})
        );
        // The first request makes the key.
        let key = fs::read_to_string(key_path(&ctx.paths)).unwrap();
        assert_eq!(key.len(), 64);
        assert_eq!(calls(&ctx), [door(&ctx).display().to_string()]);
        let page = fs::read_to_string(door(&ctx)).unwrap();
        let address = format!("\"http://127.0.0.1:4790/#key={key}&place=/needs\"");
        assert!(page.contains(&address), "{page}");
        let mode = fs::metadata(door(&ctx)).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }

    #[cfg(unix)]
    #[test]
    fn unlock_has_the_other_guards_of_an_action() {
        let mut ctx = unlockable("unlock-guards", "");
        let refuse = |caller: Caller<'_>, body: &str, status: u16, ctx: &HubContext| {
            let response = respond("/api/do/unlock", &caller, body.as_bytes(), ctx);
            assert_eq!(response.status, status, "{caller:?} {body}");
            assert!(calls(ctx).is_empty(), "{caller:?} {body}");
            assert!(!door(ctx).exists(), "{caller:?} {body}");
        };
        for origin in ["http://evil.example", "null", "http://127.0.0.1:4791", ""] {
            let origin = Some(origin);
            refuse(Caller { origin, ..asker() }, "{}", 403, &ctx);
        }
        let host = Some("localhost:4790");
        refuse(Caller { host, ..asker() }, "{}", 403, &ctx);
        for content_type in [None, Some("text/plain"), Some("")] {
            let caller = Caller {
                content_type,
                ..asker()
            };
            refuse(caller, "{}", 400, &ctx);
        }
        for body in ["", "place=#/needs", "{"] {
            refuse(asker(), body, 400, &ctx);
        }
        ctx.require_token = true;
        refuse(asker(), "{}", 403, &ctx);
        ctx.require_token = false;
        // As for an action, a request without an origin is let in.
        let caller = Caller {
            origin: None,
            ..asker()
        };
        assert_eq!(respond("/api/do/unlock", &caller, b"{}", &ctx).status, 200);
    }

    #[cfg(unix)]
    #[test]
    fn unlock_is_the_only_action_without_the_key() {
        let ctx = unlockable("unlock-only", "");
        for name in [
            "inspect",
            "add-project",
            "project",
            "add-ticket",
            "answer",
            "ticket",
            "issues",
            "update",
            "agents",
            "machine",
            "nothing",
            "",
            "Unlock",
            "unlock/",
            "unlock/ticket",
            "unlocked",
            "/api/do/unlock",
        ] {
            for key in [None, Some(""), Some("wrong")] {
                let caller = Caller { key, ..asker() };
                let response = respond(&format!("/api/do/{name}"), &caller, b"{}", &ctx);
                let said: Value = serde_json::from_slice(&response.body).unwrap();
                assert_eq!(response.status, 403, "{name}");
                assert_eq!(said["error"], "locked", "{name}");
            }
        }
        assert!(calls(&ctx).is_empty());
        // Not an action by itself: `factory api --do` does not have it.
        assert_eq!(perform("unlock", b"{}", &ctx.paths).status, 404);
    }

    #[cfg(unix)]
    #[test]
    fn unlock_goes_only_to_a_known_place() {
        let ctx = unlockable("unlock-place", "");
        let written = |place: Value| {
            assert_eq!(opened(&ctx, &json!({"place": place}).to_string()), "now");
            later(&ctx);
            let page = fs::read_to_string(door(&ctx)).unwrap();
            let (_, rest) = page.split_once("#key=").unwrap();
            let (address, rest) = rest.split_once('"').unwrap();
            assert_eq!(rest, ")</script>");
            address[64..].to_string()
        };
        let long = format!("#/work/{}", "a".repeat(505));
        assert_eq!(long.len(), 512);
        for place in [
            "#/home",
            "#/needs",
            "#/new/shop",
            "#/settings/shop",
            "#/work/shop/T-1/files/evidence/a_b.md",
            "#/agents/shop/build%40shop",
            "#/agents/shop/build@shop",
            &long,
        ] {
            assert_eq!(written(json!(place)), format!("&place={}", &place[1..]));
        }
        for place in [
            json!("#/needs\"+alert(1)+\""),
            json!("#/needs'"),
            json!("#/needs</script>"),
            json!("#/needs\\"),
            json!("#/needs\n"),
            json!("#/needs\u{2028}"),
            json!("#/needs#key=0"),
            json!("#/needs&key=0"),
            json!("#/needs?x"),
            json!("#/needs x"),
            json!("#/n\u{e9}eds"),
            json!("#/"),
            json!("#/nowhere"),
            json!("#/ticket/shop"),
            json!("#/agent"),
            json!("#needs"),
            json!("/needs"),
            json!("//evil.example/#/needs"),
            json!(""),
            json!(format!("{long}a")),
            json!(null),
            json!(7),
            json!(["#/needs"]),
        ] {
            assert_eq!(written(place.clone()), "", "{place}");
        }
        for body in ["{}", "[]", "\"#/needs\""] {
            assert_eq!(opened(&ctx, body), "now");
            later(&ctx);
            assert!(!fs::read_to_string(door(&ctx)).unwrap().contains("&place"));
        }
    }

    #[test]
    fn unlock_knows_every_page_of_the_dashboard() {
        let script = include_str!("web/app.js");
        let (_, pages) = script.split_once("\nconst PAGES = {\n").unwrap();
        let (pages, _) = pages.split_once("\n};").unwrap();
        let mut named: Vec<&str> = pages
            .lines()
            .filter_map(|line| line.strip_prefix("  "))
            .filter(|line| line.starts_with(|first: char| first.is_ascii_alphabetic()))
            .filter_map(|line| Some(line.split_once('(')?.0))
            // Drawn for a ticket and an agent, whose addresses start with
            // `work` and `agents`.
            .filter(|name| !["ticket", "agent"].contains(name))
            .collect();
        let mut places = PLACES.to_vec();
        named.sort_unstable();
        places.sort_unstable();
        assert_eq!(named, places);
    }

    #[cfg(unix)]
    #[test]
    fn unlock_opens_the_address_of_the_hub_itself() {
        let mut ctx = unlockable("unlock-address", "");
        // As with `--host localhost`: the name is not where it listens.
        ctx.host = "localhost".to_string();
        let caller = || Caller {
            origin: Some("http://localhost:4790"),
            host: Some("localhost:4790"),
            ..asker()
        };
        let body = br#"{"host": "localhost", "port": 4790, "url": "http://localhost:4790/"}"#;
        let key = page_key(&ctx.paths).unwrap();
        for own in ["127.0.0.1:4999", "[::1]:4999"] {
            ctx.address = Some(own.parse().unwrap());
            let response = respond("/api/do/unlock", &caller(), body, &ctx);
            assert_eq!(response.status, 200);
            later(&ctx);
            let page = fs::read_to_string(door(&ctx)).unwrap();
            let (_, rest) = page.split_once("location.replace(").unwrap();
            // Without the page in the message: it holds the key.
            let exact = rest == format!("\"http://{own}/#key={key}\")</script>");
            assert!(exact, "not the address {own}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn unlock_opens_one_page_in_thirty_seconds() {
        let ctx = unlockable("unlock-row", "sleep 0.3");
        let answers: Vec<String> = std::thread::scope(|scope| {
            let all: Vec<_> = (0..20)
                .map(|_| scope.spawn(|| opened(&ctx, "{}")))
                .collect();
            all.into_iter().map(|one| one.join().unwrap()).collect()
        });
        assert_eq!(answers.iter().filter(|said| *said == "now").count(), 1);
        assert_eq!(answers.iter().filter(|said| *said == "before").count(), 19);
        assert_eq!(calls(&ctx).len(), 1);
        fs::write(door(&ctx), "as it was").unwrap();
        assert_eq!(opened(&ctx, r##"{"place": "#/needs"}"##), "before");
        assert_eq!(fs::read_to_string(door(&ctx)).unwrap(), "as it was");
        later(&ctx);
        assert_eq!(opened(&ctx, "{}"), "now");
        assert_eq!(calls(&ctx).len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn unlock_says_when_no_browser_opened_and_can_be_tried_again() {
        let ctx = unlockable("unlock-fail", "sleep 1; exit 3");
        let fails = |ctx: &HubContext| {
            let (status, said) = ask(ctx, "{}");
            assert_eq!(status, 500, "{said}");
            assert!(said.contains("factory open"), "{said}");
            let home = ctx.paths.home.display().to_string();
            assert!(
                !said.contains(&home) && !said.contains("open.html"),
                "{said}"
            );
            let key = fs::read_to_string(key_path(&ctx.paths)).unwrap_or("none".to_string());
            assert!(!said.contains(&key), "{said}");
        };
        // Those that wait for one that fails do not each try again.
        std::thread::scope(|scope| {
            for _ in 0..20 {
                scope.spawn(|| fails(&ctx));
            }
        });
        assert_eq!(calls(&ctx).len(), 1);
        fails(&ctx);
        assert_eq!(calls(&ctx).len(), 2);
        // No such program, and no place for the private file.
        fails(&context("unlock-none"));
        let ctx = unlockable("unlock-file", "");
        fs::write(ctx.paths.state_dir(), "not a folder").unwrap();
        fails(&ctx);
        assert!(calls(&ctx).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn unlock_does_not_wait_for_an_opener_that_stays() {
        let ctx = unlockable("unlock-stay", "echo $$ >\"$0.pid\"; exec sleep 60");
        let asked = Instant::now();
        assert_eq!(opened(&ctx, "{}"), "now");
        assert!(asked.elapsed() < Duration::from_secs(10));
        assert_eq!(opened(&ctx, "{}"), "before");
        let pid = fs::read_to_string(ctx.paths.home.join("opener.pid")).unwrap();
        // It still runs; this ends it.
        assert!(Command::new("kill")
            .arg(pid.trim())
            .status()
            .unwrap()
            .success());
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
            doorway(&ctx.paths, ctx.address.unwrap(), None).unwrap();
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
    fn only_a_loopback_address_gets_the_key() {
        let paths = context("doorway").paths;
        let key = page_key(&paths).unwrap();
        for (address, sent) in [
            ("127.0.0.1:4790", true),
            ("127.0.0.2:4790", true),
            ("[::1]:4790", true),
            ("0.0.0.0:4790", false),
            ("[::]:4790", false),
            ("192.0.2.7:4790", false),
        ] {
            for (place, with_key, without) in [
                (None, "", ""),
                (Some("#/needs"), "&place=/needs", "#/needs"),
                (Some("\")</script>"), "", ""),
            ] {
                let door = doorway(&paths, address.parse().unwrap(), place).unwrap();
                let page = fs::read_to_string(door).unwrap();
                let to = if sent {
                    format!("(\"http://{address}/#key={key}{with_key}\")")
                } else {
                    format!("(\"http://{address}/{without}\")")
                };
                assert!(page.contains(&to), "{address} {place:?}");
                assert_eq!(page.contains(&key), sent, "{address}");
            }
        }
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
