use crate::queue::{self, QueueCounts};
use crate::sdlc::{self, AdvanceResult};
use crate::state::{self, load_instance, read_events, FactoryPaths};
use crate::supervise;
use crate::tickets;
use crate::util::{hostname, now_iso};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct HubOptions {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub once: bool,
}

#[derive(Debug)]
pub struct HubContext {
    pub paths: FactoryPaths,
    pub host: String,
    /// Where the hub listens. None: it answers without a connection.
    pub address: Option<SocketAddr>,
    pub token: Option<String>,
    pub require_token: bool,
    pub opener: crate::actions::Opener,
}

#[derive(Debug, Clone, Serialize)]
pub struct TicketBoard {
    pub id: String,
    pub state: String,
    pub category: Option<String>,
    pub queue_item: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TicketsSummary {
    pub total: usize,
    pub done: usize,
    pub blocked: usize,
    pub open: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstanceBoard {
    pub name: String,
    pub spec: String,
    pub cwd: String,
    pub status: String,
    pub paused: bool,
    pub updated_at: String,
    pub seats: Vec<supervise::SeatPs>,
    pub queue: QueueCounts,
    pub tickets: TicketsSummary,
    pub ticket_list: Vec<TicketBoard>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AttentionItem {
    pub id: String,
    pub ticket: Option<String>,
    pub destination: String,
    pub summary: String,
    pub phase: Option<String>,
    pub created_at: String,
}

/// A ticket an agent filed that waits for a person's yes or no.
#[derive(Debug, Clone, Serialize)]
pub struct Proposal {
    pub ticket: String,
    pub instance: String,
    pub repo: String,
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Board {
    pub generated_at: String,
    pub machine: String,
    pub product: String,
    pub version: String,
    pub yolo_default: bool,
    pub columns: Vec<&'static str>,
    pub instances: Vec<InstanceBoard>,
    pub attention: Vec<AttentionItem>,
    pub proposals: Vec<Proposal>,
    /// The harnesses that are paused at a usage limit now.
    pub pauses: Vec<crate::limits::Held>,
    pub events: Vec<state::EventRecord>,
    /// The dispatcher's last tick, so a stopped dispatcher is visible.
    pub dispatcher: Option<TickHealth>,
}

pub fn build_board(paths: &FactoryPaths) -> Result<Board> {
    let ps_report = supervise::ps(paths, None)?;
    let mut instances = Vec::new();
    let mut attention = Vec::new();
    let mut proposals = Vec::new();
    for inst in ps_report.instances {
        let items = queue::load_all_items(paths, &inst.name)?;
        for item in &items {
            if item.destination.starts_with("human@") && item.status.is_open() {
                attention.push(AttentionItem {
                    id: item.id.clone(),
                    ticket: item.ticket.clone(),
                    destination: item.destination.clone(),
                    summary: item.summary.clone(),
                    phase: item.phase.clone(),
                    created_at: item.created_at.clone(),
                });
            }
        }
        let ticket_list_raw = tickets::list_tickets(paths, &inst.name)?;
        proposals.extend(
            ticket_list_raw
                .iter()
                .filter(|ticket| ticket.state == tickets::PROPOSED)
                .map(|ticket| Proposal {
                    ticket: ticket.reference(),
                    instance: inst.name.clone(),
                    repo: ticket.repo.clone(),
                    parent: ticket.parent.as_deref().map(str::to_ascii_uppercase),
                }),
        );
        let done = ticket_list_raw
            .iter()
            .filter(|ticket| ticket.state == "done" || ticket.state == "wontfix")
            .count();
        let blocked = ticket_list_raw
            .iter()
            .filter(|ticket| {
                matches!(
                    ticket.state.as_str(),
                    "ready-for-human" | "blocked" | "needs-info" | tickets::PROPOSED
                )
            })
            .count();
        let ticket_list: Vec<TicketBoard> = ticket_list_raw
            .iter()
            .map(|ticket| TicketBoard {
                id: ticket.reference(),
                state: ticket.state.clone(),
                category: ticket.category.clone(),
                queue_item: ticket.queue_item.clone(),
            })
            .collect();
        instances.push(InstanceBoard {
            name: inst.name,
            spec: inst.spec,
            cwd: inst.cwd,
            status: inst.status,
            paused: inst.paused,
            updated_at: inst.updated_at,
            seats: inst.seats,
            queue: inst.queue,
            tickets: TicketsSummary {
                total: ticket_list_raw.len(),
                done,
                blocked,
                open: ticket_list_raw.len().saturating_sub(done),
            },
            ticket_list,
        });
    }
    Ok(Board {
        generated_at: now_iso(),
        machine: hostname(),
        product: crate::PRODUCT_NAME.to_string(),
        version: crate::VERSION.to_string(),
        yolo_default: true,
        columns: vec![
            "queue", "triage", "define", "plan", "build", "verify", "review", "ship", "human",
            "done",
        ],
        instances,
        attention,
        proposals,
        pauses: crate::limits::held(paths),
        events: read_events(paths, 30)?,
        dispatcher: read_tick_health(paths),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct TickReport {
    pub instances: usize,
    pub tickets: usize,
    pub queued: Vec<AdvanceResult>,
    /// Gate jobs started (or, with `sync_gates`, run) this tick.
    pub gates: Vec<String>,
    /// Items the watchdog took back or sent to a person.
    pub taken_back: Vec<String>,
    pub escalated: Vec<String>,
    /// Items whose run stopped at a usage limit, queued again.
    pub limited: Vec<String>,
    /// Items whose run's session ended with another error, queued again.
    pub failed: Vec<String>,
    /// Per-run sessions started this tick.
    pub runs_started: Vec<String>,
    pub errors: Vec<String>,
}

/// The dispatcher's own health, written after every tick to
/// `state/tick.json` and shown by `factory ps` and the board.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct TickHealth {
    pub last_tick: String,
    #[serde(default)]
    pub last_success: Option<String>,
    pub duration_ms: u128,
    pub pid: u32,
    pub tickets: usize,
    pub advanced: usize,
    #[serde(default)]
    pub errors: Vec<String>,
}

pub fn tick_health_path(paths: &FactoryPaths) -> PathBuf {
    paths.state_dir().join("tick.json")
}

pub fn read_tick_health(paths: &FactoryPaths) -> Option<TickHealth> {
    crate::util::read_json(&tick_health_path(paths)).ok()
}

pub fn tick_all(paths: &FactoryPaths) -> Result<TickReport> {
    tick_with(paths, false)
}

/// One dispatcher pass: fetch each repository once, advance every open
/// ticket, start gate jobs, and sweep stalled runs. With `sync_gates` the
/// gate runs before returning (`factory serve --once`); otherwise on its
/// own thread, so a long test suite does not hold up dispatch.
pub fn tick_with(paths: &FactoryPaths, sync_gates: bool) -> Result<TickReport> {
    let started = Instant::now();
    let (instances, errors) = state::list_instances_lenient(paths);
    let mut report = TickReport {
        instances: instances.len(),
        tickets: 0,
        queued: Vec::new(),
        gates: Vec::new(),
        taken_back: Vec::new(),
        escalated: Vec::new(),
        limited: Vec::new(),
        failed: Vec::new(),
        runs_started: Vec::new(),
        errors,
    };
    report.errors.extend(crate::limits::problem(paths));
    let mut watchers = Vec::new();
    // Per repository: fetched this tick (true) or unreadable (false).
    let mut fetched: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
    for instance in &instances {
        // A stopped or stopping instance routes nothing and runs no gate.
        if matches!(instance.status.as_str(), "stopping" | "stopped") {
            continue;
        }
        let tickets = match tickets::list_tickets(paths, &instance.name) {
            Ok(tickets) => tickets,
            Err(error) => {
                // One unreadable instance must not stop dispatch for the rest.
                report.errors.push(format!("{}: {error}", instance.name));
                continue;
            }
        };
        for ticket in tickets {
            report.tickets += 1;
            // Nor is anything fetched for a proposal nobody approved.
            if matches!(
                ticket.state.as_str(),
                "done" | "wontfix" | tickets::PROPOSED
            ) {
                continue;
            }
            // One fetch per repository per tick, not one per ticket.
            let readable = *fetched.entry(ticket.repo.clone()).or_insert_with(|| {
                let repo = Path::new(&ticket.repo);
                crate::branch::fetch_all(repo) || !crate::branch::has_origin(repo)
            });
            if !readable {
                // An unreadable remote is not "nothing new": route nothing
                // for this repository until it can be read.
                report.errors.push(format!(
                    "{}: could not fetch {}; {} not routed",
                    instance.name,
                    ticket.repo,
                    ticket.reference()
                ));
                continue;
            }
            match sdlc::advance_ticket_with(
                paths,
                &instance.name,
                &ticket.reference(),
                false,
                false,
            ) {
                Ok(result) => {
                    if result.action == "gate-pending" {
                        if crate::update::holding(paths) {
                            continue;
                        }
                        if let Some(head) = result.queue_item.as_deref() {
                            let job = format!("{}@{}", result.ticket, &head[..head.len().min(12)]);
                            // Earlier tries that could not run count against
                            // this tick, so a failing gate is visible.
                            let failed =
                                crate::gate::job_errors(paths, &instance.name, &ticket.id, head);
                            if failed > 0 {
                                report.errors.push(format!(
                                    "{job}: gate could not run ({failed}/{} tries)",
                                    crate::gate::MAX_JOB_ERRORS
                                ));
                            }
                            if sync_gates {
                                match crate::gate::run_job(paths, &instance.name, &ticket.id, head)
                                {
                                    Ok(_) => {
                                        report.gates.push(job);
                                        if let Ok(next) = sdlc::advance_ticket(
                                            paths,
                                            &instance.name,
                                            &ticket.reference(),
                                            false,
                                        ) {
                                            report.queued.push(next);
                                        }
                                    }
                                    Err(error) => report.errors.push(format!("{job}: {error}")),
                                }
                            } else if crate::gate::spawn_job(
                                paths,
                                &instance.name,
                                &ticket.id,
                                head,
                            ) {
                                report.gates.push(job);
                            }
                        }
                    } else if result.action == "queued"
                        || result.action == "human"
                        || result.action == "done"
                    {
                        report.queued.push(result);
                    }
                }
                Err(error) => report
                    .errors
                    .push(format!("{}: {error}", ticket.reference())),
            }
        }
        if let Err(error) = queue::archive_closed(paths, &instance.name, 7) {
            report
                .errors
                .push(format!("{} archive: {error}", instance.name));
        }
        // Sweep before launching, so an item taken back from a dead run
        // starts again on this same tick.
        match crate::watchdog::sweep(paths, instance) {
            Ok(sweep) => {
                report.taken_back.extend(sweep.taken_back);
                report.escalated.extend(sweep.escalated);
                report.limited.extend(sweep.limited);
                report.failed.extend(sweep.failed);
                report.errors.extend(sweep.errors);
            }
            Err(error) => report
                .errors
                .push(format!("{} watchdog: {error}", instance.name)),
        }
        let launches = crate::runner::dispatch(paths, instance);
        report.runs_started.extend(launches.started);
        report.errors.extend(launches.errors);
        watchers.extend(launches.watchers);
    }
    if sync_gates {
        // This process ends with the tick: see each new session past its
        // first-run dialogs first.
        for watcher in watchers {
            let _ = watcher.join();
        }
    }
    let now = now_iso();
    let previous = read_tick_health(paths);
    let health = TickHealth {
        last_tick: now.clone(),
        last_success: if report.errors.is_empty() {
            Some(now)
        } else {
            previous.and_then(|health| health.last_success)
        },
        duration_ms: started.elapsed().as_millis(),
        pid: std::process::id(),
        tickets: report.tickets,
        advanced: report.queued.len(),
        errors: report.errors.clone(),
    };
    let _ = crate::util::write_json(&tick_health_path(paths), &health);
    Ok(report)
}

fn is_loopback_host(host: &str) -> bool {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<IpAddr>()
        .map(|address| address.is_loopback())
        .unwrap_or(false)
}

/// Without a token, the hub trusts that only this machine can reach it. A web
/// page can break that with DNS rebinding: its own name resolves to 127.0.0.1
/// and the browser sends that name as `Host`. Browsers always send `Host`, so a
/// tokenless hub answers only loopback names, and requires the header
/// (HTTP/1.1 makes it mandatory). With a token, the token decides.
fn host_header_allowed(host_header: Option<&str>, context: &HubContext) -> bool {
    if context.require_token {
        return true;
    }
    let Some(value) = host_header else {
        return false;
    };
    let value = value.trim();
    let name = if let Some(rest) = value.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        value.rsplit_once(':').map_or(value, |(name, _)| name)
    };
    is_loopback_host(name)
        || name.eq_ignore_ascii_case(&context.host)
        || name.to_ascii_lowercase().ends_with(".localhost")
}

pub(crate) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

pub fn serve(paths: &FactoryPaths, options: HubOptions) -> Result<Option<TickReport>> {
    let config = paths.load_config()?;
    let host = options.host.unwrap_or(config.daemon.host.clone());
    let port = options.port.unwrap_or(config.daemon.port);
    let token = config
        .daemon
        .token
        .clone()
        .filter(|value| !value.trim().is_empty());
    let require_token = !is_loopback_host(&host);
    if require_token && token.is_none() {
        bail!(
            "hub host '{host}' is not loopback; set daemon.token in {} before binding beyond loopback",
            paths.config_file().display()
        );
    }
    if options.once {
        let issues = crate::issues::sync_all(paths);
        let mut report = tick_with(paths, true)?;
        report.errors.extend(issues);
        return Ok(Some(report));
    }
    if let Err(error) = crate::skills::ensure_installed(paths, false) {
        eprintln!("warning: could not install bundled skills: {error}");
    }
    // The hub acts for the person at the page, also when a seat started it.
    act_as_the_person();
    let listener = TcpListener::bind((host.as_str(), port))
        .with_context(|| format!("bind hub on {host}:{port}"))?;
    // `localhost` can be two addresses, and port 0 is any free one.
    let address = listener
        .local_addr()
        .context("read the address of the hub")?;
    let port = address.port();
    let context = Arc::new(HubContext {
        paths: paths.clone(),
        host: host.clone(),
        address: Some(address),
        token,
        require_token,
        opener: crate::actions::Opener::new(crate::actions::OPENER),
    });
    println!("hub: http://{host}:{port}/");
    {
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
    }
    let poll = Duration::from_secs(config.daemon.poll_seconds.max(1));
    // The dispatcher fetches ticket branches, which can take seconds. It runs on
    // its own thread so the board keeps answering while a tick is in progress.
    {
        let paths = paths.clone();
        thread::spawn(move || loop {
            // An action wakes it early.
            let due = Instant::now() + poll;
            while Instant::now() < due
                && !crate::actions::WAKE.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                thread::sleep(Duration::from_millis(250).min(poll));
            }
            match tick_all(&paths) {
                Ok(report) => {
                    for error in &report.errors {
                        eprintln!("hub tick error: {error}");
                    }
                }
                Err(error) => eprintln!("hub tick error: {error}"),
            }
        });
    }
    // GitHub answers in its own time, so it has its own thread too.
    {
        let paths = paths.clone();
        thread::spawn(move || loop {
            for error in crate::issues::sync_all(&paths) {
                eprintln!("hub issues error: {error}");
            }
            let due = Instant::now() + crate::issues::EVERY;
            while Instant::now() < due
                && !crate::issues::WAKE.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                thread::sleep(Duration::from_millis(250));
            }
        });
    }
    // A machine can take long to answer, or never: its own thread again, so
    // one round never overlaps the next and no request waits for one.
    {
        let paths = paths.clone();
        thread::spawn(move || loop {
            crate::machines::round(&paths);
            let due = Instant::now() + crate::machines::EVERY;
            while Instant::now() < due
                && !crate::machines::WAKE.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                thread::sleep(Duration::from_millis(250));
            }
        });
    }
    // The factory's own repository, when it is a project that updates this.
    {
        let paths = paths.clone();
        thread::spawn(move || loop {
            if let Err(error) = crate::update::look(&paths) {
                eprintln!("hub update error: {error:#}");
            }
            let due = Instant::now() + crate::update::EVERY;
            while Instant::now() < due
                && !crate::update::WAKE.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                thread::sleep(Duration::from_millis(250));
            }
        });
    }
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let context = Arc::clone(&context);
                thread::spawn(move || handle_connection(stream, context));
            }
            Err(error) => eprintln!("hub accept error: {error}"),
        }
    }
    Ok(None)
}

/// Drop what marks this process as a seat's, a run's, or one instance's.
pub(crate) fn act_as_the_person() {
    for name in [
        "FACTORY_SEAT",
        "FACTORY_RUN",
        "FACTORY_RUN_SESSION",
        "FACTORY_INSTANCE",
    ] {
        std::env::remove_var(name);
    }
}

const MAX_REQUEST_HEAD: usize = 16 * 1024;

/// The parts of a request head the hub uses.
#[derive(Debug, Default, PartialEq, Eq)]
struct RequestHead {
    method: String,
    target: String,
    authorization: Option<String>,
    hosts: Vec<String>,
    origin: Option<String>,
    key: Option<String>,
    content_type: Option<String>,
    content_length: usize,
    /// Where the body starts.
    end: usize,
}

/// Parse a complete request head (through the blank line). `None` when the
/// head is incomplete or has no request line.
fn parse_request_head(bytes: &[u8]) -> Option<RequestHead> {
    let text = String::from_utf8_lossy(bytes);
    let (end, gap) = text
        .find("\r\n\r\n")
        .map(|end| (end, 4))
        .or_else(|| text.find("\n\n").map(|end| (end, 2)))?;
    let mut lines = text[..end].lines();
    let mut request_line = lines.next()?.split_whitespace();
    let mut head = RequestHead {
        method: request_line.next()?.to_string(),
        target: request_line.next().unwrap_or("/").to_string(),
        end: end + gap,
        ..RequestHead::default()
    };
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("authorization") {
                head.authorization = Some(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("host") {
                head.hosts.push(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("origin") {
                head.origin = Some(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("x-factory-key") {
                head.key = Some(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("content-type") {
                head.content_type = Some(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("content-length") {
                // One that cannot be read is too large, never zero.
                head.content_length = value.trim().parse().unwrap_or(usize::MAX);
            }
        }
    }
    Some(head)
}

/// Read more of a request. `None` when the client is done or `deadline` has
/// passed. A pause before it is not the end of a request.
fn read_more(stream: &mut TcpStream, chunk: &mut [u8], deadline: Instant) -> Option<usize> {
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        let _ = stream.set_read_timeout(Some(left.max(Duration::from_millis(1))));
        match stream.read(chunk) {
            Ok(0) => return None,
            Ok(count) => return Some(count),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// Send the answer and close. What the client still sends is read for a
/// moment and dropped: closing with unread bytes resets the connection, and
/// the client then loses the answer.
fn finish(mut stream: TcpStream, answer: &[u8]) {
    let sent = stream.write_all(answer).and_then(|()| stream.flush());
    if sent.is_err() || stream.shutdown(std::net::Shutdown::Write).is_err() {
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut chunk = [0u8; 8192];
    while read_more(&mut stream, &mut chunk, deadline).is_some() {}
}

/// Read until the request head is complete, within a size and time bound. A
/// single read can return part of the head, which would hide later headers
/// such as `Host` from the checks.
/// Returns what was read of the body with it.
fn read_request_head(stream: &mut TcpStream) -> Option<(RequestHead, Vec<u8>)> {
    let with_body = |head: RequestHead, buffer: &[u8]| {
        let body = buffer.get(head.end..).unwrap_or(&[]).to_vec();
        (head, body)
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut buffer = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    loop {
        let count = read_more(stream, &mut chunk, deadline)?;
        buffer.extend_from_slice(&chunk[..count]);
        if let Some(head) = parse_request_head(&buffer) {
            return Some(with_body(head, &buffer));
        }
        if buffer.len() > MAX_REQUEST_HEAD {
            return None;
        }
    }
}

/// The rest of an action's body, or why it cannot be read.
fn read_body(
    stream: &mut TcpStream,
    mut body: Vec<u8>,
    length: usize,
) -> Result<Vec<u8>, HttpResponse> {
    if length > crate::actions::MAX_BODY {
        return Err(crate::actions::too_long());
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut chunk = [0u8; 8192];
    while body.len() < length {
        let Some(count) = read_more(stream, &mut chunk, deadline) else {
            break;
        };
        body.extend_from_slice(&chunk[..count]);
    }
    if body.len() < length {
        return Err(HttpResponse::json(400, &json!({"error": "bad request"})));
    }
    body.truncate(length);
    Ok(body)
}

fn handle_connection(mut stream: TcpStream, context: Arc<HubContext>) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let Some((head, body)) = read_request_head(&mut stream) else {
        let response = HttpResponse::json(400, &json!({"error": "bad request"}));
        finish(stream, &render_http("GET", &base_response("/", response)));
        return;
    };
    let path = head
        .target
        .split_once('?')
        .map_or(head.target.as_str(), |(path, _)| path);
    let response = if head.hosts.len() > 1 {
        base_response(
            path,
            HttpResponse::json(400, &json!({"error": "more than one Host header"})),
        )
    } else if host_header_allowed(head.hosts.first().map(String::as_str), &context) {
        if head.method == "POST" && crate::actions::is_action(path) {
            let caller = crate::actions::Caller {
                key: head.key.as_deref(),
                origin: head.origin.as_deref(),
                host: head.hosts.first().map(String::as_str),
                content_type: head.content_type.as_deref(),
            };
            let response = match read_body(&mut stream, body, head.content_length) {
                Ok(body) => crate::actions::respond(path, &caller, &body, &context),
                Err(response) => response,
            };
            base_response(path, response)
        } else {
            respond(
                &head.method,
                &head.target,
                head.authorization.as_deref(),
                &context,
            )
        }
    } else {
        base_response(
            path,
            HttpResponse::json(403, &json!({"error": "host not allowed"})),
        )
    };
    finish(stream, &render_http(&head.method, &response));
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    fn new(status: u16, content_type: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".to_string(), content_type.to_string())],
            body,
        }
    }

    pub(crate) fn json(status: u16, value: &Value) -> Self {
        let body = serde_json::to_vec_pretty(value).unwrap_or_else(|_| b"{}".to_vec());
        Self::new(status, "application/json; charset=utf-8", body)
    }

    fn text(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        Self::new(status, content_type, body.into())
    }

    fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_string(), value.into()));
        self
    }

    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn render_http(method: &str, response: &HttpResponse) -> Vec<u8> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\n",
        response.status,
        status_text(response.status)
    );
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n", response.body.len()));
    head.push_str("Connection: close\r\n\r\n");
    let mut bytes = head.into_bytes();
    if !method.eq_ignore_ascii_case("HEAD") {
        bytes.extend_from_slice(&response.body);
    }
    bytes
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = &value[index + 1..index + 3];
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    index += 3;
                } else {
                    out.push(bytes[index]);
                    index += 1;
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    if query.is_empty() {
        return Vec::new();
    }
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| match part.split_once('=') {
            Some((key, value)) => (percent_decode(key), percent_decode(value)),
            None => (percent_decode(part), String::new()),
        })
        .collect()
}

fn one_param<'a>(params: &'a [(String, String)], key: &str) -> Result<Option<&'a str>, String> {
    let matches: Vec<&str> = params
        .iter()
        .filter(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
        .collect();
    match matches.len() {
        0 => Ok(None),
        1 => Ok(Some(matches[0])),
        _ => Err(format!("parameter '{key}' must appear exactly once")),
    }
}

fn required_param<'a>(params: &'a [(String, String)], key: &str) -> Result<&'a str, String> {
    one_param(params, key)?.ok_or_else(|| format!("missing parameter '{key}'"))
}

pub(crate) fn valid_artifact_name(name: &str) -> bool {
    let plain = |part: &str| -> bool {
        if part.is_empty() || part.len() > 128 {
            return false;
        }
        let mut chars = part.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !first.is_ascii_alphanumeric() {
            return false;
        }
        if part.contains("..") || part == "." || part == ".." {
            return false;
        }
        chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-')
    };
    if let Some(rest) = name.strip_prefix("evidence/") {
        plain(rest)
    } else {
        plain(name)
    }
}

fn valid_ticket_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

fn base_response(path: &str, response: HttpResponse) -> HttpResponse {
    let mut response = response
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "no-referrer");
    if path.starts_with("/api/") {
        response = response.header("Cache-Control", "no-store");
    }
    if response.status == 401 {
        response = response.header("WWW-Authenticate", "Bearer");
    }
    if response.status == 405 {
        response = response.header("Allow", "GET, HEAD");
    }
    response
}

pub fn respond(
    method: &str,
    target: &str,
    auth_header: Option<&str>,
    context: &HubContext,
) -> HttpResponse {
    let method_upper = method.trim().to_ascii_uppercase();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let params = parse_query(query);

    if context.require_token && path.starts_with("/api/") {
        let expected = context.token.as_deref().unwrap_or("");
        let mut authorized = false;
        if let Some(header) = auth_header {
            let value = header.trim();
            if let Some(token) = value
                .strip_prefix("Bearer ")
                .or_else(|| value.strip_prefix("bearer "))
            {
                authorized = constant_time_eq(token.as_bytes(), expected.as_bytes());
            }
        }
        if !authorized {
            let query_tokens: Vec<&str> = params
                .iter()
                .filter(|(name, _)| name == "token")
                .map(|(_, value)| value.as_str())
                .collect();
            if query_tokens.len() == 1 {
                authorized = constant_time_eq(query_tokens[0].as_bytes(), expected.as_bytes());
            }
        }
        if !authorized {
            return base_response(
                path,
                HttpResponse::json(401, &json!({"error": "unauthorized"})),
            );
        }
    }

    if method_upper != "GET" && method_upper != "HEAD" {
        return base_response(
            path,
            HttpResponse::json(405, &json!({"error": "method not allowed"})),
        );
    }

    let response = match path {
        "/" => asset("text/html; charset=utf-8", DASHBOARD)
            .header(
                "Content-Security-Policy",
                "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
            )
            .header("X-Frame-Options", "DENY"),
        "/app.js" => asset("text/javascript; charset=utf-8", APP_JS),
        "/app.css" => asset("text/css; charset=utf-8", APP_CSS),
        "/healthz" => HttpResponse::json(
            200,
            &json!({
                "ok": true,
                "service": "sdlc-software-factory",
                "product": crate::PRODUCT_NAME,
                "version": crate::VERSION,
                "host": context.host,
                "yolo_default": true,
            }),
        ),
        "/api/board" | "/api/status" => match build_board(&context.paths) {
            Ok(board) => match serde_json::to_value(&board) {
                Ok(value) => HttpResponse::json(200, &value),
                Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
            },
            Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
        },
        "/api/queue" => {
            let instance = match one_param(&params, "instance") {
                Ok(value) => value,
                Err(error) => {
                    return base_response(
                        path,
                        HttpResponse::json(400, &json!({"error": error})),
                    )
                }
            };
            let status_filter = match one_param(&params, "status") {
                Ok(value) => value,
                Err(error) => {
                    return base_response(
                        path,
                        HttpResponse::json(400, &json!({"error": error})),
                    )
                }
            };
            if let Some(name) = instance {
                if let Err(error) = load_instance(&context.paths, name) {
                    return base_response(path, HttpResponse::json(404, &json!({"error": error.to_string()})));
                }
                match queue::list_items(&context.paths, name, None, status_filter) {
                    Ok(items) => match serde_json::to_value(&items) {
                        Ok(value) => HttpResponse::json(200, &json!({"instance": name, "items": value})),
                        Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
                    },
                    Err(error) => HttpResponse::json(400, &json!({"error": error.to_string()})),
                }
            } else {
                match state::list_instances(&context.paths) {
                    Ok(instances) => {
                        let mut all = Vec::new();
                        for inst in instances {
                            let items = match queue::list_items(
                                &context.paths,
                                &inst.name,
                                None,
                                status_filter,
                            ) {
                                Ok(items) => items,
                                Err(error) => {
                                    return base_response(
                                        path,
                                        HttpResponse::json(400, &json!({"error": error.to_string()})),
                                    )
                                }
                            };
                            for mut item in items {
                                let mut value = serde_json::to_value(&item).unwrap_or(Value::Null);
                                if let Some(object) = value.as_object_mut() {
                                    object.insert(
                                        "instance".to_string(),
                                        Value::String(inst.name.clone()),
                                    );
                                }
                                all.push(value);
                                item.history.clear();
                            }
                        }
                        HttpResponse::json(200, &json!({"items": all}))
                    }
                    Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
                }
            }
        }
        "/api/events" => {
            let limit = one_param(&params, "limit")
                .ok()
                .flatten()
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(100)
                .min(500);
            match read_events(&context.paths, limit) {
                Ok(events) => match serde_json::to_value(&events) {
                    Ok(value) => HttpResponse::json(200, &json!({"events": value})),
                    Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
                },
                Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
            }
        }
        "/api/artifact" => artifact_response(context, &params),
        "/api/work" => match crate::dashboard::work(&context.paths) {
            Ok(work) => HttpResponse::json(200, &json!({"work": work})),
            Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
        },
        "/api/merged" => match crate::merging::without_approval(&context.paths) {
            Ok(merged) => HttpResponse::json(200, &json!({"merged": merged})),
            Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
        },
        "/api/projects" => match (
            crate::projects::list(&context.paths),
            crate::specs::list_factory_specs(&context.paths),
        ) {
            (Ok(projects), Ok(teams)) => {
                HttpResponse::json(200, &json!({"projects": projects, "teams": teams}))
            }
            (Err(error), _) | (_, Err(error)) => {
                HttpResponse::json(500, &json!({"error": error.to_string()}))
            }
        },
        "/api/agents" => match crate::team::view(&context.paths) {
            Ok(view) => HttpResponse::json(200, &view),
            Err(error) => HttpResponse::json(500, &json!({"error": format!("{error:#}")})),
        },
        "/api/machines" => HttpResponse::json(200, &json!(crate::machines::view(&context.paths))),
        "/api/questions" => match crate::questions::open(&context.paths) {
            Ok(questions) => HttpResponse::json(200, &json!({"questions": questions})),
            Err(error) => HttpResponse::json(500, &json!({"error": error.to_string()})),
        },
        "/api/ticket" => ticket_response(context, &params),
        "/api/terminal" => terminal_response(context, &params),
        _ => HttpResponse::json(404, &json!({"error": "not found"})),
    };
    base_response(path, response)
}

/// Part of the page itself, checked for a newer version on every load.
fn asset(content_type: &str, text: &str) -> HttpResponse {
    HttpResponse::text(200, content_type, text.as_bytes()).header("Cache-Control", "no-cache")
}

fn ticket_response(context: &HubContext, params: &[(String, String)]) -> HttpResponse {
    let (instance, reference) = match (
        required_param(params, "instance"),
        required_param(params, "ticket"),
    ) {
        (Ok(instance), Ok(reference)) => (instance, reference),
        (Err(error), _) | (_, Err(error)) => {
            return HttpResponse::json(400, &json!({"error": error}))
        }
    };
    let id = tickets::canonical_ticket_id(reference);
    if !valid_ticket_id(&id) {
        return HttpResponse::json(400, &json!({"error": "invalid ticket id"}));
    }
    let Ok(state) = load_instance(&context.paths, instance) else {
        return HttpResponse::json(404, &json!({"error": "instance not found"}));
    };
    match tickets::load_ticket(&context.paths, instance, &id) {
        Ok(ticket) => HttpResponse::json(
            200,
            &crate::dashboard::ticket_detail(&context.paths, &state, &ticket),
        ),
        Err(_) => HttpResponse::json(404, &json!({"error": "ticket not found"})),
    }
}

fn terminal_response(context: &HubContext, params: &[(String, String)]) -> HttpResponse {
    let (instance, seat) = match (
        required_param(params, "instance"),
        required_param(params, "seat"),
    ) {
        (Ok(instance), Ok(seat)) => (instance, seat),
        (Err(error), _) | (_, Err(error)) => {
            return HttpResponse::json(400, &json!({"error": error}))
        }
    };
    let Ok(state) = load_instance(&context.paths, instance) else {
        return HttpResponse::json(404, &json!({"error": "instance not found"}));
    };
    match crate::dashboard::terminal(&context.paths, &state, seat) {
        Some(screen) => HttpResponse::json(200, &screen),
        None => HttpResponse::json(404, &json!({"error": "seat not found"})),
    }
}

fn artifact_response(context: &HubContext, params: &[(String, String)]) -> HttpResponse {
    let instance = match required_param(params, "instance") {
        Ok(value) => value,
        Err(error) => return HttpResponse::json(400, &json!({"error": error})),
    };
    let ticket_ref = match required_param(params, "ticket") {
        Ok(value) => value,
        Err(error) => return HttpResponse::json(400, &json!({"error": error})),
    };
    let name = match required_param(params, "name") {
        Ok(value) => value,
        Err(error) => return HttpResponse::json(400, &json!({"error": error})),
    };
    let state = match load_instance(&context.paths, instance) {
        Ok(state) => state,
        Err(_) => return HttpResponse::json(404, &json!({"error": "instance not found"})),
    };
    let _ = state;
    let ticket_id = tickets::canonical_ticket_id(ticket_ref);
    if !valid_ticket_id(&ticket_id) {
        return HttpResponse::json(400, &json!({"error": "invalid ticket id"}));
    }
    let ticket = match tickets::load_ticket(&context.paths, instance, &ticket_id) {
        Ok(ticket) => ticket,
        Err(_) => return HttpResponse::json(404, &json!({"error": "ticket not found"})),
    };
    if !valid_artifact_name(name) {
        return HttpResponse::json(400, &json!({"error": "invalid artifact name"}));
    }
    let repo = PathBuf::from(&ticket.repo);
    let artifact_dir = sdlc::shown_artifact_dir(&ticket);
    // The pushed ticket branch is the truth, and a blob read from it cannot
    // be swapped for a symlink between the check and the read.
    if let Some(bytes) = branch_artifact(&repo, &artifact_dir, &ticket.id, name) {
        return HttpResponse::text(200, "text/plain; charset=utf-8", bytes)
            .header("Content-Security-Policy", "default-src 'none'; sandbox");
    }
    let base = repo.join(&artifact_dir).join(&ticket.id);
    let path = base.join(name);
    if !artifact_contained(&repo, &base, &path) {
        return HttpResponse::json(404, &json!({"error": "artifact not found"}));
    }
    let Some(bytes) = read_same_file(&path) else {
        return HttpResponse::json(404, &json!({"error": "artifact not found"}));
    };
    HttpResponse::text(200, "text/plain; charset=utf-8", bytes)
        .header("Content-Security-Policy", "default-src 'none'; sandbox")
}

const MAX_ARTIFACT_BYTES: u64 = 2 * 1024 * 1024;

/// An artifact as committed on the ticket branch (`origin/<id>`, else the
/// local branch): a regular blob, first 2 MiB. `None` when the branch or the
/// path is absent.
fn branch_artifact(repo: &Path, artifact_dir: &str, ticket: &str, name: &str) -> Option<Vec<u8>> {
    let head = crate::branch::ticket_head(repo, ticket)?;
    let relative = format!("{}/{ticket}/{name}", artifact_dir.trim_matches('/'));
    let object = format!("{head}:{relative}");
    let listing = crate::branch::git_output(repo, &["ls-tree", &head, "--", &relative])?;
    let listing = String::from_utf8_lossy(&listing);
    // Regular files only (mode 100644/100755), never a symlink or tree.
    if !listing.starts_with("100") {
        return None;
    }
    let size: u64 = crate::branch::git_output(repo, &["cat-file", "-s", &object])
        .and_then(|bytes| String::from_utf8_lossy(&bytes).trim().parse().ok())?;
    if size > MAX_ARTIFACT_BYTES {
        let mut bytes = crate::branch::git_output(repo, &["cat-file", "blob", &object])?;
        bytes.truncate(MAX_ARTIFACT_BYTES as usize);
        return Some(bytes);
    }
    crate::branch::git_output(repo, &["cat-file", "blob", &object])
}

/// Read a checked path through one open handle, and only if that handle is
/// still the file that was checked (same device and inode): a swap between
/// check and read is refused. Reads at most 2 MiB.
fn read_same_file(path: &Path) -> Option<Vec<u8>> {
    let checked = fs::symlink_metadata(path).ok()?;
    let file = fs::File::open(path).ok()?;
    let opened = file.metadata().ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        if checked.dev() != opened.dev() || checked.ino() != opened.ino() {
            return None;
        }
    }
    if !opened.is_file() {
        return None;
    }
    let _ = checked;
    let mut bytes = Vec::new();
    file.take(MAX_ARTIFACT_BYTES).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Serve only a regular file that really lives under the ticket's artifact
/// directory inside the repository. Agents write that directory, so a symlink
/// there (or an `artifact_dir` like `../..` in the repo config) must not turn
/// the hub into a reader for the rest of the disk.
fn artifact_contained(repo: &Path, base: &Path, path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.file_type().is_file() {
        return false;
    }
    match (
        repo.canonicalize(),
        base.canonicalize(),
        path.canonicalize(),
    ) {
        (Ok(repo), Ok(base), Ok(path)) => base.starts_with(&repo) && path.starts_with(&base),
        _ => false,
    }
}

pub const DASHBOARD: &str = include_str!("web/dashboard.html");
const APP_JS: &str = include_str!("web/app.js");
const APP_CSS: &str = include_str!("web/app.css");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{InstanceState, SeatState};
    use crate::util::write_json;
    use std::fs;

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sdlc-factory-hub-{tag}-{}-{}",
            std::process::id(),
            now_iso().replace(':', "-")
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn context(tag: &str, require_token: bool, token: Option<&str>) -> HubContext {
        let paths = FactoryPaths::with_home(temp_home(tag));
        HubContext {
            paths,
            host: "127.0.0.1".to_string(),
            address: None,
            token: token.map(str::to_string),
            require_token,
            opener: crate::actions::Opener::new("/nonexistent/opener"),
        }
    }

    fn header<'a>(response: &'a HttpResponse, name: &str) -> Option<&'a str> {
        response.header_value(name)
    }

    #[test]
    fn health_and_board_work_with_security_headers() {
        let ctx = context("health", false, None);
        let health = respond("GET", "/healthz", None, &ctx);
        assert_eq!(health.status, 200);
        assert!(health.body_text().contains("\"yolo_default\": true"));
        assert_eq!(header(&health, "X-Content-Type-Options"), Some("nosniff"));
        assert_eq!(header(&health, "Referrer-Policy"), Some("no-referrer"));
        assert_eq!(header(&health, "Cache-Control"), None);

        let board = respond("GET", "/api/board", None, &ctx);
        assert_eq!(board.status, 200);
        assert_eq!(header(&board, "Cache-Control"), Some("no-store"));
        let value: Value = serde_json::from_slice(&board.body).unwrap();
        assert_eq!(value["product"], crate::PRODUCT_NAME);
        assert!(value["columns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "human"));

        let page = respond("GET", "/", None, &ctx);
        assert_eq!(page.status, 200);
        assert!(page.body_text().contains("SDLC Software Factory"));
        assert!(header(&page, "Content-Security-Policy").is_some());
        assert_eq!(header(&page, "X-Frame-Options"), Some("DENY"));

        // The page runs its own files only: no inline script can.
        let policy = header(&page, "Content-Security-Policy").unwrap();
        assert!(!policy.contains("unsafe"), "{policy}");
        for (path, kind) in [("/app.js", "text/javascript"), ("/app.css", "text/css")] {
            let file = respond("GET", path, None, &ctx);
            assert_eq!(file.status, 200);
            assert!(header(&file, "Content-Type").unwrap().starts_with(kind));
            assert!(page.body_text().contains(path));
        }

        let post = respond("POST", "/api/board", None, &ctx);
        assert_eq!(post.status, 405);
        assert_eq!(header(&post, "Allow"), Some("GET, HEAD"));

        let missing = respond("GET", "/api/nope", None, &ctx);
        assert_eq!(missing.status, 404);
    }

    #[test]
    fn work_ticket_and_terminal_name_only_what_the_factory_owns() {
        let ctx = context("work", false, None);
        let repo = temp_home("work-repo");
        let at = now_iso();
        write_json(
            &ctx.paths.instance_dir("demo").join("instance.json"),
            &json!({"name": "demo", "spec_name": "s", "spec_ref": "s", "cwd": repo, "host": "h",
                "created_at": at, "updated_at": at, "status": "running", "culture_path": "",
                "seats": [{"address": "delivery-builder@demo", "pod": "delivery", "member": "builder",
                    "role": "builder", "runtime": "claude-code", "cwd": ".",
                    "session": "factory-test-no-such-session", "startup_path": "", "status": "per-run"}]}),
        )
        .unwrap();
        let ticket = |id: &str, state: &str| {
            let dir = ctx.paths.tickets_dir("demo");
            write_json(
                &dir.join(format!("{id}.json")),
                &json!({"id": id, "title": format!("Title of {id}"), "state": state, "repo": repo,
                    "created_at": at, "updated_at": at, "queued_phase": "build"}),
            )
            .unwrap();
            fs::write(dir.join(format!("{id}.md")), "the request").unwrap();
        };
        ticket("t-1", "in-progress");
        ticket("t-2", "proposed");
        ticket("t-3", "ready-for-human");
        write_json(
            &crate::runs::runs_dir(&ctx.paths, "demo").join("q-0001-r1.json"),
            &json!({"id": "q-0001-r1", "item": "q-0001", "ticket": "t-1", "phase": "build",
                "seat": "delivery-builder@demo", "started_at": at, "heartbeat_at": at}),
        )
        .unwrap();

        let read = |path: &str| {
            let response = respond("GET", path, None, &ctx);
            (
                response.status,
                serde_json::from_slice::<Value>(&response.body).unwrap(),
            )
        };
        let (status, body) = read("/api/work");
        assert_eq!(status, 200);
        let find = |id: &str| {
            body["work"]
                .as_array()
                .unwrap()
                .iter()
                .find(|work| work["ticket"] == id)
                .unwrap()
                .clone()
        };
        assert_eq!(find("T-1")["column"], "build");
        assert_eq!(find("T-1")["activity"], "working");
        assert_eq!(find("T-1")["seat"], "delivery-builder@demo");
        assert_eq!(find("T-2")["column"], "proposed");
        assert_eq!(find("T-3")["column"], "human");
        // Titles are for the page: the board stays without them.
        let board = respond("GET", "/api/board", None, &ctx).body_text();
        assert!(!board.contains("Title of"));

        let (status, detail) = read("/api/ticket?instance=demo&ticket=T-1");
        assert_eq!(status, 200);
        assert_eq!(detail["text"], "the request");
        assert_eq!(detail["runs"][0]["id"], "q-0001-r1");
        assert_eq!(read("/api/ticket?instance=demo&ticket=T-9").0, 404);
        assert_eq!(read("/api/ticket?instance=demo&ticket=../../x").0, 404);
        assert_eq!(read("/api/ticket?instance=../demo&ticket=t-1").0, 404);
        assert_eq!(read("/api/ticket?instance=demo").0, 400);

        let (status, screen) = read("/api/terminal?instance=demo&seat=delivery-builder@demo");
        assert_eq!(status, 200);
        assert_eq!(screen["live"], false);
        // A seat is named, never a tmux session.
        for seat in ["factory-test-no-such-session", "main"] {
            let path = format!("/api/terminal?instance=demo&seat={seat}");
            assert_eq!(read(&path).0, 404);
        }

        let locked = context("work-locked", true, Some("secret-token"));
        for path in [
            "/api/work",
            "/api/ticket",
            "/api/terminal",
            "/api/questions",
        ] {
            assert_eq!(respond("GET", path, None, &locked).status, 401, "{path}");
        }
    }

    #[test]
    fn non_loopback_token_is_required_and_constant_checked() {
        let ctx = context("token", true, Some("secret-token"));
        let denied = respond("GET", "/api/board", None, &ctx);
        assert_eq!(denied.status, 401);
        assert_eq!(header(&denied, "WWW-Authenticate"), Some("Bearer"));
        assert_eq!(header(&denied, "Cache-Control"), Some("no-store"));

        let wrong = respond("GET", "/api/board", Some("Bearer nope"), &ctx);
        assert_eq!(wrong.status, 401);
        let header_ok = respond("GET", "/api/board", Some("Bearer secret-token"), &ctx);
        assert_eq!(header_ok.status, 200);
        let query_ok = respond("GET", "/api/board?token=secret-token", None, &ctx);
        assert_eq!(query_ok.status, 200);
        let duplicate = respond(
            "GET",
            "/api/board?token=secret-token&token=secret-token",
            None,
            &ctx,
        );
        assert_eq!(duplicate.status, 401);

        let health = respond("GET", "/healthz", None, &ctx);
        assert_eq!(health.status, 200);
    }

    #[test]
    fn artifact_is_limited_to_known_ticket_and_safe_name() {
        let ctx = context("artifact", false, None);
        let instance = "demo";
        let repo = temp_home("artifact-repo");
        fs::create_dir_all(ctx.paths.instance_dir(instance)).unwrap();
        fs::create_dir_all(repo.join("docs/sdlc/t-1/evidence")).unwrap();
        fs::write(repo.join("docs/sdlc/t-1/evidence/ac1.txt"), "proof output").unwrap();
        fs::write(repo.join("docs/sdlc/t-1/verify.md"), "verify text").unwrap();
        let state = InstanceState {
            name: instance.to_string(),
            spec_name: "sdlc-factory".to_string(),
            spec_ref: "builtin".to_string(),
            cwd: repo.display().to_string(),
            host: "host".to_string(),
            created_at: now_iso(),
            updated_at: now_iso(),
            status: "running".to_string(),
            culture_path: None,
            paused: false,
            seats: vec![SeatState {
                address: "delivery-build@demo".to_string(),
                pod: "delivery".to_string(),
                member: "build".to_string(),
                role: "build".to_string(),
                runtime: "claude-code".to_string(),
                model: None,
                effort: None,
                policy: None,
                cwd: ".".to_string(),
                session: "s".to_string(),
                startup_path: "startup.md".to_string(),
                skills: vec![],
                status: "running".to_string(),
                run_template: None,
                launch: None,
                started_for: None,
                agent: None,
            }],
        };
        write_json(&ctx.paths.instance_file(instance), &state).unwrap();
        let ticket = tickets::Ticket {
            id: "t-1".to_string(),
            title: "Title".to_string(),
            state: "in-progress".to_string(),
            category: None,
            repo: repo.display().to_string(),
            created_at: now_iso(),
            updated_at: now_iso(),
            queue_item: None,
            queued_phase: None,
            last_route_key: None,
            answer_pending: false,
            answers_recorded: 0,
            parent: None,
            base_branch: None,
            answers_triaged: 0,
            closing: Vec::new(),
            void_status: None,
            answers_released: None,
            accepted_head: None,
            hold: None,
            issue: None,
            history: vec![],
        };
        write_json(&ctx.paths.tickets_dir(instance).join("t-1.json"), &ticket).unwrap();

        let ok = respond(
            "GET",
            "/api/artifact?instance=demo&ticket=T-1&name=evidence/ac1.txt",
            None,
            &ctx,
        );
        assert_eq!(ok.status, 200);
        assert_eq!(ok.body_text(), "proof output");
        assert!(header(&ok, "Content-Security-Policy")
            .unwrap()
            .contains("sandbox"));
        assert!(header(&ok, "Content-Type")
            .unwrap()
            .starts_with("text/plain"));

        let root_file = respond(
            "GET",
            "/api/artifact?instance=demo&ticket=t-1&name=verify.md",
            None,
            &ctx,
        );
        assert_eq!(root_file.status, 200);

        #[cfg(unix)]
        {
            let secret = temp_home("artifact-secret").join("id_rsa");
            fs::write(&secret, "private key").unwrap();
            std::os::unix::fs::symlink(&secret, repo.join("docs/sdlc/t-1/leak.txt")).unwrap();
            let leak = respond(
                "GET",
                "/api/artifact?instance=demo&ticket=t-1&name=leak.txt",
                None,
                &ctx,
            );
            assert_eq!(leak.status, 404);
            assert!(!leak.body_text().contains("private key"));
        }

        for bad in [
            "/api/artifact?instance=demo&ticket=t-1&name=../secret",
            "/api/artifact?instance=demo&ticket=t-1&name=evidence/../status.json",
            "/api/artifact?instance=demo&ticket=t-1&name=/etc/passwd",
            "/api/artifact?instance=demo&ticket=t-1&name=sub/file.txt",
        ] {
            let response = respond("GET", bad, None, &ctx);
            assert_eq!(response.status, 400, "expected 400 for {bad}");
        }
        let duplicate = respond(
            "GET",
            "/api/artifact?instance=demo&ticket=t-1&ticket=t-1&name=verify.md",
            None,
            &ctx,
        );
        assert_eq!(duplicate.status, 400);
        let unknown = respond(
            "GET",
            "/api/artifact?instance=demo&ticket=t-99&name=verify.md",
            None,
            &ctx,
        );
        assert_eq!(unknown.status, 404);
    }

    #[test]
    fn tokenless_hub_answers_only_loopback_host_names() {
        let open = context("host", false, None);
        for allowed in [
            Some("127.0.0.1:4790"),
            Some("localhost:4790"),
            Some("LOCALHOST"),
            Some("[::1]:4790"),
            Some("app.localhost:4790"),
        ] {
            assert!(host_header_allowed(allowed, &open), "{allowed:?}");
        }
        for refused in [
            None,
            Some("evil.example:4790"),
            Some("127.0.0.1.evil.example"),
            Some("localhost.evil.example:4790"),
        ] {
            assert!(!host_header_allowed(refused, &open), "{refused:?}");
        }
        let guarded = context("host-token", true, Some("secret-token"));
        assert!(host_header_allowed(Some("factory.internal:4790"), &guarded));
    }

    #[test]
    fn request_heads_are_parsed_only_when_complete() {
        assert_eq!(
            parse_request_head(b"GET /api/board HTTP/1.1\r\nHost: x"),
            None
        );
        let head = parse_request_head(
            b"GET /api/board?x=1 HTTP/1.1\r\nHost: localhost:4790\r\nAuthorization: Bearer t\r\nHost: evil\r\n\r\n",
        )
        .unwrap();
        assert_eq!(head.method, "GET");
        assert_eq!(head.target, "/api/board?x=1");
        assert_eq!(head.authorization.as_deref(), Some("Bearer t"));
        assert_eq!(head.hosts, ["localhost:4790", "evil"]);
    }

    /// Send `parts` to a served connection, each after its pause in
    /// milliseconds, and return the whole answer.
    fn converse(tag: &str, parts: &[(u64, &[u8])]) -> std::io::Result<String> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let ctx = Arc::new(context(tag, false, None));
        let server = thread::spawn(move || handle_connection(stream, ctx));
        for (pause, part) in parts {
            thread::sleep(Duration::from_millis(*pause));
            client.write_all(part)?;
        }
        let mut said = String::new();
        client.read_to_string(&mut said)?;
        drop(client);
        server.join().unwrap();
        Ok(said)
    }

    const ACTION: &[u8] = b"POST /api/do/machine HTTP/1.1\r\nHost: 127.0.0.1:4790\r\n\
        Content-Type: application/json\r\n";

    #[test]
    fn a_request_that_pauses_is_still_answered() {
        // Within the limits of a head and of a body.
        let slow_head = thread::spawn(|| {
            converse(
                "slow-head",
                &[(0, ACTION), (3500, b"Content-Length: 2\r\n\r\n{}")],
            )
        });
        let slow_body = converse(
            "slow-body",
            &[
                (0, ACTION),
                (0, b"Content-Length: 2\r\n\r\n"),
                (3500, b"{}"),
            ],
        );
        for said in [slow_head.join().unwrap(), slow_body] {
            let said = said.unwrap();
            assert!(said.starts_with("HTTP/1.1 403 "), "{said}");
            assert!(said.contains("locked"), "{said}");
        }
    }

    #[test]
    fn an_answer_arrives_when_the_rest_of_the_request_was_not_read() {
        let body = vec![b'x'; crate::actions::MAX_BODY + 1];
        let length = format!("Content-Length: {}\r\n\r\n", body.len());
        // Read late, so that a reset would have thrown the answer away.
        let said = converse(
            "unread",
            &[
                (0, ACTION),
                (0, length.as_bytes()),
                (100, &body[..10]),
                (100, &body[10..]),
                (100, b""),
            ],
        )
        .unwrap();
        assert!(said.starts_with("HTTP/1.1 413 "), "{said}");
        assert!(said.contains("too long"), "{said}");
    }

    #[test]
    fn head_has_headers_but_no_body() {
        let ctx = context("head", false, None);
        let response = respond("HEAD", "/healthz", None, &ctx);
        assert_eq!(response.status, 200);
        let rendered = String::from_utf8_lossy(&render_http("HEAD", &response)).into_owned();
        assert!(rendered.contains("Content-Length:"));
        assert!(!rendered.contains("\"yolo_default\""));
        let get = String::from_utf8_lossy(&render_http("GET", &response)).into_owned();
        assert!(get.contains("\"yolo_default\""));
    }

    #[test]
    fn queue_api_returns_items_without_bodies() {
        let ctx = context("queue", false, None);
        let instance = "demo";
        fs::create_dir_all(ctx.paths.instance_dir(instance)).unwrap();
        let state = InstanceState {
            name: instance.to_string(),
            spec_name: "sdlc-factory".to_string(),
            spec_ref: "builtin".to_string(),
            cwd: ctx.paths.home.display().to_string(),
            host: "host".to_string(),
            created_at: now_iso(),
            updated_at: now_iso(),
            status: "running".to_string(),
            culture_path: None,
            paused: false,
            seats: vec![SeatState {
                address: "delivery-build@demo".to_string(),
                pod: "delivery".to_string(),
                member: "build".to_string(),
                role: "build".to_string(),
                runtime: "claude-code".to_string(),
                model: None,
                effort: None,
                policy: None,
                cwd: ".".to_string(),
                session: "s".to_string(),
                startup_path: "startup.md".to_string(),
                skills: vec![],
                status: "running".to_string(),
                run_template: None,
                launch: None,
                started_for: None,
                agent: None,
            }],
        };
        write_json(&ctx.paths.instance_file(instance), &state).unwrap();
        queue::create_item(
            &ctx.paths,
            instance,
            queue::NewQueueItem {
                destination: "delivery-build".to_string(),
                summary: "T-1 build".to_string(),
                body: Some("packet".to_string()),
                ticket: Some("t-1".to_string()),
                phase: Some("build".to_string()),
                ..queue::NewQueueItem::default()
            },
        )
        .unwrap();
        let response = respond("GET", "/api/queue?instance=demo&status=queued", None, &ctx);
        assert_eq!(response.status, 200);
        let value: Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(value["items"].as_array().unwrap().len(), 1);
        assert_eq!(value["items"][0]["id"], "q-0001");
    }
}
