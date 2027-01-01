use crate::actions;
use crate::checks;
use crate::hub::{self, HubOptions};
use crate::machines;
use crate::queue::{self, NewQueueItem};
use crate::runs;
use crate::sdlc;
use crate::service;
use crate::skills;
use crate::specs;
use crate::state::{self, FactoryPaths};
use crate::supervise;
use crate::tickets;
use crate::util::truncate_chars;
use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::json;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(
    name = "factory",
    version,
    about = "SDLC Software Factory: a persistent coding-agent team for your repository",
    subcommand_required = true,
    arg_required_else_help = true
)]
pub struct Cli {
    #[arg(long, global = true, help = "Print JSON output where supported")]
    pub json: bool,
    #[arg(long, global = true, help = "Factory instance name")]
    pub instance: Option<String>,
    #[arg(
        long,
        global = true,
        help = "The run you hold (from `queue claim`); a seat closes, blocks, hands off, and renews only with it"
    )]
    pub run: Option<String>,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Check tools, install bundled skills, and prepare the factory home
    Setup {
        #[arg(long)]
        dry_run: bool,
    },
    /// Inspect health, skills, specs, tools, and config
    Doctor {
        #[arg(long)]
        strict: bool,
    },
    /// List, show, or install bundled skills
    Skills {
        #[command(subcommand)]
        command: SkillsCommand,
    },
    /// Read the bundled context library (skills)
    Context {
        #[command(subcommand)]
        command: ContextCommand,
    },
    /// List, show, preview, or validate factory specs
    Specs {
        #[command(subcommand)]
        command: SpecsCommand,
    },
    /// List, show, or validate agent specs
    Agents {
        #[command(subcommand)]
        command: AgentsCommand,
    },
    /// Start a factory team in a repository
    Up {
        /// Factory spec name or path (default: sdlc-factory)
        spec: Option<String>,
        /// Repository directory for the seats
        #[arg(long)]
        cwd: Option<PathBuf>,
        /// Instance name (default: spec name)
        #[arg(long)]
        name: Option<String>,
        /// Print the plan without writing files or starting tmux
        #[arg(long)]
        dry_run: bool,
        /// Do not start the background dispatcher (`factory daemon start`)
        #[arg(long)]
        no_daemon: bool,
    },
    /// Stop a factory instance, keeping queue and tickets
    Down {
        name: Option<String>,
        /// Stop even when claimed queue items exist and release their custody
        #[arg(long)]
        force: bool,
    },
    /// List factory instances and seats
    Ps {
        /// Show one row per seat with session liveness
        #[arg(long)]
        nodes: bool,
    },
    /// Type a message into a live seat terminal
    Send {
        address: String,
        #[arg(required = true)]
        message: Vec<String>,
    },
    /// Report the calling seat, instance, and queue depth
    Whoami {
        #[arg(long)]
        seat: Option<String>,
    },
    /// Durable work queue: create, list, show, claim, complete, block, handoff
    Queue {
        #[command(subcommand)]
        command: QueueCommand,
    },
    /// Local tickets: list, show, state, category
    Ticket {
        #[command(subcommand)]
        command: TicketCommand,
    },
    /// File an idea as a local ticket and queue triage
    Add {
        idea: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        repo: Option<PathBuf>,
        /// File a child of this ticket (define splits a ticket this way)
        #[arg(long)]
        parent: Option<String>,
    },
    /// Queue the next due SDLC phase for a ticket
    Advance {
        ticket: String,
        /// Queue even when the status has not changed since the last advance
        #[arg(long)]
        force: bool,
    },
    /// Show the next due phase without changing anything
    Route { ticket: String },
    /// Record an answer verbatim and resume the blocked phase
    Answer {
        ticket: String,
        #[arg(long)]
        author: Option<String>,
        /// Mark the answer as the factory's answer for the operator
        #[arg(long)]
        factory: bool,
        /// The question (queue item) this answers; refused when it is no
        /// longer open. A seat has to name it
        #[arg(long)]
        question: Option<String>,
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// Run the deterministic gate (typecheck, lint, test) in a repository
    Gate {
        ticket: Option<String>,
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Gate the pushed ticket branch and say whether it is proven, and whether
    /// its merge needs a person (merges nothing)
    ShipCheck { ticket: String },
    /// Merge a proven ticket: check it again, run the merge command, and
    /// record what the base says. Exit 0: merged; 3: a person is needed and
    /// the command was not run; 1: not merged, with what to do next
    Merge {
        ticket: String,
        /// The merge command, after `--`; it has 60 seconds and no input
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Write docs/sdlc/config.json from detected repo commands (never commits)
    Init { path: Option<PathBuf> },
    /// Open the dashboard in a browser, with its buttons unlocked
    Open {
        /// Print the private file to open instead of opening it
        #[arg(long)]
        print: bool,
    },
    /// Name other machines and check them over SSH
    Machine {
        #[command(subcommand)]
        command: MachineCommand,
    },
    /// Run the read-only hub and the ticket dispatcher loop
    Serve {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        /// Run one dispatch tick, print the result, and exit
        #[arg(long)]
        once: bool,
    },
    /// Build and switch to what was merged in the factory's own repository
    Update {
        /// The project to update from (default: the one that is the factory's source)
        #[arg(long)]
        project: Option<String>,
    },
    /// Background hub lifecycle
    Daemon {
        #[command(subcommand)]
        command: DaemonCommand,
    },
    /// Print recent event lines
    Events {
        #[arg(short = 'n', long = "lines", default_value_t = 30)]
        lines: usize,
        #[arg(long)]
        follow: bool,
    },
    /// Print a terminal summary of instances, queues, and attention items
    Status,
    /// Read and act as the page does, with or without a hub: `api <PATH>` or `api --do <ACTION>`
    Api {
        /// A read path with its query, such as /api/board
        #[arg(required_unless_present = "action", conflicts_with = "action")]
        path: Option<String>,
        /// Do a page action, with its JSON body on standard input (for a person)
        #[arg(long = "do", value_name = "ACTION")]
        action: Option<String>,
    },
    /// Git's filter for a ticket's notes: standard input without this computer's name and folders
    #[command(hide = true)]
    Scrub,
    /// Show a working seat is alive: renew the lease of the runs it holds
    Heartbeat {
        /// Queue item (default: every item the calling seat has claimed)
        item: Option<String>,
        /// Seat address (default: $FACTORY_SEAT)
        #[arg(long)]
        seat: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum SkillsCommand {
    List,
    Show {
        name: String,
    },
    Install {
        /// Overwrite managed or conflicting skill directories
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum ContextCommand {
    List,
    Get { reference: String },
}

#[derive(Subcommand, Debug)]
pub enum SpecsCommand {
    List,
    Show { name: String },
    Preview { name: String },
    Validate { path: PathBuf },
}

#[derive(Subcommand, Debug)]
pub enum AgentsCommand {
    List,
    Show { name: String },
    Validate { path: PathBuf },
}

#[derive(Subcommand, Debug)]
pub enum QueueCommand {
    Create {
        #[arg(long)]
        destination: String,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        body: Option<String>,
        #[arg(long)]
        body_file: Option<PathBuf>,
        #[arg(long)]
        ticket: Option<String>,
        #[arg(long)]
        phase: Option<String>,
        #[arg(long = "context")]
        context: Vec<String>,
    },
    List {
        #[arg(long)]
        destination: Option<String>,
        #[arg(long)]
        status: Option<String>,
    },
    Show {
        id: String,
    },
    Claim {
        id: String,
        #[arg(long)]
        by: Option<String>,
    },
    Complete {
        id: String,
        #[arg(long)]
        outcome: Option<String>,
        #[arg(long)]
        actor: Option<String>,
    },
    Fail {
        id: String,
        #[arg(long)]
        outcome: Option<String>,
        #[arg(long)]
        actor: Option<String>,
    },
    Block {
        id: String,
        #[arg(long)]
        reason: Option<String>,
        #[arg(long)]
        on: Option<String>,
        #[arg(long)]
        actor: Option<String>,
    },
    Handoff {
        id: String,
        #[arg(long)]
        to: String,
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        actor: Option<String>,
    },
    /// Leave an open question to the person, with a note (for the lead seat)
    Leave {
        /// The question: an open item for a person
        id: String,
        /// What is open, and what you think of it
        #[arg(
            long,
            required_unless_present = "note_file",
            conflicts_with = "note_file"
        )]
        note: Option<String>,
        /// Read the note from a file
        #[arg(long)]
        note_file: Option<PathBuf>,
        /// The answer you recommend, as the person would send it
        #[arg(long, conflicts_with = "recommend_file")]
        recommend: Option<String>,
        /// Read the recommended answer from a file
        #[arg(long)]
        recommend_file: Option<PathBuf>,
    },
    Transitions {
        id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum TicketCommand {
    List,
    Show {
        ticket: String,
    },
    State {
        ticket: String,
        state: String,
        #[arg(long)]
        note: Option<String>,
    },
    Category {
        ticket: String,
        category: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum MachineCommand {
    /// Name a machine by its `ssh` destination (for a person)
    Add {
        #[arg(allow_hyphen_values = true)]
        name: String,
        // Taken whatever it starts with, so the factory's own rule refuses it.
        #[arg(allow_hyphen_values = true)]
        destination: String,
    },
    /// List the machines
    List,
    /// Forget a machine (for a person)
    Remove {
        // As in `add`: a leading dash is an unknown name, not a usage error.
        #[arg(allow_hyphen_values = true)]
        name: String,
    },
    /// Connect over `ssh` and report what is installed and signed in
    Check {
        #[arg(allow_hyphen_values = true)]
        name: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum DaemonCommand {
    Start,
    Stop,
    Status,
}

fn auto_install_enabled(command: &Commands) -> bool {
    if let Ok(value) = std::env::var("FACTORY_SKILLS_AUTO") {
        if matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "no" | "off"
        ) {
            return false;
        }
    }
    // Doctor and dry runs only read; a heartbeat runs often and needs nothing.
    !matches!(
        command,
        Commands::Skills { .. }
            | Commands::Context { .. }
            | Commands::Specs { .. }
            | Commands::Agents { .. }
            | Commands::Doctor { .. }
            | Commands::Setup { dry_run: true }
            | Commands::Up { dry_run: true, .. }
            | Commands::Heartbeat { .. }
            | Commands::Scrub
            | Commands::Machine { .. }
            | Commands::Update { .. }
            | Commands::Daemon {
                command: DaemonCommand::Stop | DaemonCommand::Status
            }
    )
}

fn auto_install(paths: &FactoryPaths) {
    match skills::ensure_installed(paths, false) {
        Ok(report) if !report.already_current => {
            eprintln!(
                "skills: installed {} bundled skills for Claude Code and Codex",
                report.installed.len()
            );
            if !report.skipped.is_empty() {
                eprintln!(
                    "skills: skipped existing unmanaged skills: {}",
                    report.skipped.join(", ")
                );
            }
        }
        Ok(_) => {}
        Err(error) => eprintln!("warning: could not install bundled skills: {error}"),
    }
}

fn output_json<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn resolve_instance(paths: &FactoryPaths, explicit: Option<&str>) -> Result<String> {
    state::resolve_instance(paths, explicit)
}

fn print_advance(result: &sdlc::AdvanceResult) {
    let mut detail = String::new();
    if let Some(phase) = &result.phase {
        detail.push_str(&format!(" {phase}"));
    }
    if let Some(seat) = &result.seat {
        detail.push_str(&format!(" -> {seat}"));
    }
    if let Some(item) = &result.queue_item {
        detail.push_str(&format!(" [{item}]"));
    }
    println!(
        "{} {}:{} ({})",
        result.ticket, result.action, detail, result.reason
    );
}

/// The hub's answer on standard output: its JSON or artifact text, and
/// nothing else. A refusal exits 1.
fn print_answer(response: &hub::HttpResponse) -> Result<i32> {
    let mut out = std::io::stdout().lock();
    out.write_all(&response.body)?;
    if response
        .header_value("Content-Type")
        .is_some_and(|kind| kind.starts_with("application/json"))
    {
        out.write_all(b"\n")?;
    }
    out.flush()?;
    Ok(if (200..300).contains(&response.status) {
        0
    } else {
        1
    })
}

fn api_read(paths: &FactoryPaths, target: &str) -> Result<i32> {
    // The pages and the health check are the hub's, not reads.
    if !target.starts_with("/api/") {
        let body = serde_json::json!({"error": "not found"});
        return print_answer(&hub::HttpResponse::json(404, &body));
    }
    let config = paths.load_config()?;
    let context = hub::HubContext {
        paths: paths.clone(),
        host: config.daemon.host,
        address: None,
        token: None,
        require_token: false,
        opener: actions::Opener::new(actions::OPENER),
    };
    hub::act_as_the_person();
    // Nothing relative is meant to be read from wherever the caller is; leave
    // that folder. The factory home is absolute.
    std::env::set_current_dir("/")?;
    print_answer(&hub::respond("GET", target, None, &context))
}

fn print_cases(cases: &[crate::merging::Case]) {
    println!("a person is needed before the merge:");
    for case in cases {
        if case.kind == crate::merging::Kind::StandIn {
            println!("- {}:", case.kind.words());
            for line in &case.about {
                println!("  - {line}");
            }
        } else {
            println!("- {}", case.line());
        }
    }
}

/// `POST /api/do/<action>` for the person at the keyboard: no page key, and
/// the same size limit, checks, and refusals.
fn api_do(paths: &FactoryPaths, action: &str, run: Option<&str>) -> Result<i32> {
    if tickets::by_an_agent() || run.is_some_and(|run| !run.trim().is_empty()) {
        let body =
            serde_json::json!({"error": "actions are for a person; a seat uses the commands"});
        return print_answer(&hub::HttpResponse::json(403, &body));
    }
    let mut body = Vec::new();
    std::io::stdin()
        .lock()
        .take(actions::MAX_BODY as u64 + 1)
        .read_to_end(&mut body)?;
    if body.len() > actions::MAX_BODY {
        return print_answer(&actions::too_long());
    }
    hub::act_as_the_person();
    print_answer(&actions::perform(action, &body, paths))
}

pub fn run(cli: Cli) -> Result<i32> {
    let Cli {
        json,
        instance,
        run,
        command,
    } = cli;
    // Ahead of the rest: it answers as the hub does, and installs nothing.
    if let Commands::Api { path, action } = &command {
        let paths = FactoryPaths::discover()?;
        return match action {
            Some(action) => api_do(&paths, action, run.as_deref()),
            None => api_read(&paths, path.as_deref().unwrap_or_default()),
        };
    }
    if let Some(run) = run.filter(|run| !run.trim().is_empty()) {
        // `--run` presents the claim's run the way a per-run session's
        // environment does; it cannot name a different run than that.
        match std::env::var("FACTORY_RUN") {
            Ok(own) if !own.trim().is_empty() && own != run => {
                bail!("this process is run '{own}'; it cannot present run '{run}'")
            }
            _ => std::env::set_var("FACTORY_RUN", run.trim()),
        }
    }
    let paths = FactoryPaths::discover()?;
    if auto_install_enabled(&command) {
        auto_install(&paths);
    }
    match command {
        Commands::Api { .. } => unreachable!("answered above"),
        Commands::Setup { dry_run } => {
            let report = checks::setup(&paths, dry_run)?;
            if json {
                output_json(&report)?;
            } else {
                print!("{}", checks::print_report(&report));
            }
            Ok(if report.ok { 0 } else { 1 })
        }
        Commands::Doctor { strict } => {
            let report = checks::doctor(&paths, strict)?;
            if json {
                output_json(&report)?;
            } else {
                print!("{}", checks::print_report(&report));
            }
            Ok(if report.ok { 0 } else { 1 })
        }
        Commands::Skills { command } => match command {
            SkillsCommand::List => {
                let list = skills::bundled_skills()?;
                if json {
                    let items: Vec<_> = list
                        .iter()
                        .map(|skill| {
                            json!({
                                "name": skill.name,
                                "description": skill.description,
                                "files": skill.files.len(),
                                "path": format!("skills/{}/SKILL.md", skill.dir),
                            })
                        })
                        .collect();
                    output_json(&items)?;
                } else {
                    for skill in &list {
                        println!(
                            "{:<30} {}",
                            skill.name,
                            truncate_chars(skill.description.lines().next().unwrap_or(""), 86)
                        );
                    }
                }
                Ok(0)
            }
            SkillsCommand::Show { name } => {
                let skill = skills::find_skill(&name)?;
                if json {
                    output_json(&json!({
                        "name": skill.name,
                        "description": skill.description,
                        "path": format!("skills/{}/SKILL.md", skill.dir),
                        "files": skill.files.iter().map(|(path, _)| path).collect::<Vec<_>>(),
                        "content": skill.skill_md().unwrap_or(""),
                    }))?;
                } else {
                    print!("{}", skill.skill_md().unwrap_or(""));
                }
                Ok(0)
            }
            SkillsCommand::Install { force } => {
                let report = skills::ensure_installed(&paths, force)?;
                if json {
                    output_json(&report)?;
                } else if report.already_current {
                    println!(
                        "bundled skills are current (version {}, {} skills)",
                        report.version, report.total
                    );
                } else {
                    println!(
                        "installed {} bundled skills (version {}) into:",
                        report.installed.len(),
                        report.version
                    );
                    for target in &report.targets {
                        println!("  {target}");
                    }
                    if !report.skipped.is_empty() {
                        println!(
                            "skipped existing unmanaged skills: {}",
                            report.skipped.join(", ")
                        );
                    }
                }
                Ok(0)
            }
        },
        Commands::Context { command } => match command {
            ContextCommand::List => {
                let list = skills::bundled_skills()?;
                if json {
                    let items: Vec<_> = list
                        .iter()
                        .map(|skill| {
                            json!({
                                "ref": format!("skills/{}", skill.dir),
                                "name": skill.name,
                                "description": skill.description,
                            })
                        })
                        .collect();
                    output_json(&items)?;
                } else {
                    for skill in &list {
                        println!("skills/{:<28} {}", skill.dir, skill.name);
                    }
                }
                Ok(0)
            }
            ContextCommand::Get { reference } => {
                let skill = skills::find_skill(&reference)?;
                if json {
                    output_json(&json!({
                        "ref": format!("skills/{}", skill.dir),
                        "name": skill.name,
                        "description": skill.description,
                        "content": skill.skill_md().unwrap_or(""),
                    }))?;
                } else {
                    print!("{}", skill.skill_md().unwrap_or(""));
                }
                Ok(0)
            }
        },
        Commands::Specs { command } => match command {
            SpecsCommand::List => {
                let list = specs::list_factory_specs(&paths)?;
                if json {
                    output_json(&list)?;
                } else {
                    for item in &list {
                        println!(
                            "{:<18} {:<8} {:<5} {}",
                            item.name,
                            item.source,
                            item.seats
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| "-".to_string()),
                            truncate_chars(&item.description, 72)
                        );
                    }
                }
                Ok(0)
            }
            SpecsCommand::Show { name } => {
                let factory = specs::load_factory_spec(Some(&name), &paths)?;
                if json {
                    output_json(&json!({
                        "name": factory.spec.name,
                        "summary": factory.spec.summary,
                        "source": factory.origin.manifest_name(),
                        "reference": factory.reference,
                        "spec": factory.spec,
                    }))?;
                } else {
                    print!("{}", factory.manifest);
                }
                Ok(0)
            }
            SpecsCommand::Preview { name } => {
                let factory = specs::load_factory_spec(Some(&name), &paths)?;
                let errors = specs::validate_factory(&factory, &paths);
                if json {
                    let seats = specs::resolve_all_seats(&factory, &paths).unwrap_or_default();
                    output_json(&json!({
                        "name": factory.spec.name,
                        "summary": factory.spec.summary,
                        "source": factory.origin.manifest_name(),
                        "reference": factory.reference,
                        "seats": seats.iter().map(|seat| json!({
                            "address": seat.local_address(),
                            "pod": seat.pod,
                            "member": seat.member.id,
                            "runtime": seat.runtime,
                            "model": seat.member.model,
                            "policy": seat.member.policy.as_deref().unwrap_or("default"),
                            "skills": seat.skills,
                        })).collect::<Vec<_>>(),
                        "errors": errors,
                    }))?;
                } else {
                    print!("{}", specs::preview_factory(&factory, &paths)?);
                }
                Ok(if errors.is_empty() { 0 } else { 1 })
            }
            SpecsCommand::Validate { path } => {
                let factory = specs::load_factory_spec(Some(&path.display().to_string()), &paths)?;
                let errors = specs::validate_factory(&factory, &paths);
                if json {
                    output_json(
                        &json!({"ok": errors.is_empty(), "name": factory.spec.name, "errors": errors}),
                    )?;
                } else if errors.is_empty() {
                    println!("ok: {} ({})", factory.spec.name, factory.reference);
                } else {
                    for error in &errors {
                        println!("error: {error}");
                    }
                }
                Ok(if errors.is_empty() { 0 } else { 1 })
            }
        },
        Commands::Agents { command } => match command {
            AgentsCommand::List => {
                let list = specs::list_agent_specs(&paths)?;
                if json {
                    output_json(&list)?;
                } else {
                    for item in &list {
                        println!(
                            "{:<24} {:<8} {}",
                            item.name,
                            item.source,
                            truncate_chars(&item.description, 76)
                        );
                    }
                }
                Ok(0)
            }
            AgentsCommand::Show { name } => {
                let agent = specs::load_agent_by_name(&name, &paths)?;
                if json {
                    output_json(&json!({
                        "name": agent.spec.name,
                        "description": agent.spec.description,
                        "runtime": agent.spec.defaults.runtime,
                        "reference": agent.reference,
                        "profiles": agent.spec.profiles.keys().collect::<Vec<_>>(),
                        "spec": agent.spec,
                    }))?;
                } else {
                    print!("{}", agent.manifest);
                }
                Ok(0)
            }
            AgentsCommand::Validate { path } => {
                let agent = specs::load_agent_file(&path)?;
                let errors = specs::validate_loaded_agent_file(&agent);
                if json {
                    output_json(
                        &json!({"ok": errors.is_empty(), "name": agent.spec.name, "errors": errors}),
                    )?;
                } else if errors.is_empty() {
                    println!("ok: {} ({})", agent.spec.name, agent.reference);
                } else {
                    for error in &errors {
                        println!("error: {error}");
                    }
                }
                Ok(if errors.is_empty() { 0 } else { 1 })
            }
        },
        Commands::Up {
            spec,
            cwd,
            name,
            dry_run,
            no_daemon,
        } => {
            let report = supervise::up(
                &paths,
                supervise::UpOptions {
                    spec,
                    cwd,
                    name: name.or(instance),
                    dry_run,
                    no_daemon,
                    agents_from_cwd: false,
                },
            )?;
            if json {
                output_json(&report)?;
            } else {
                println!(
                    "factory: {} ({}){}",
                    report.instance,
                    report.status,
                    if report.dry_run { " [dry-run]" } else { "" }
                );
                println!("cwd: {}", report.cwd);
                println!("dispatcher: {}", report.dispatcher);
                for seat in &report.seats {
                    println!(
                        "  {:<32} {:<12} policy={:<11} yolo={:<5} {:<8} {}",
                        seat.address,
                        seat.runtime,
                        seat.policy,
                        if seat.yolo { "yes" } else { "no" },
                        seat.status,
                        seat.session
                    );
                    if report.dry_run {
                        println!("    command: {}", seat.command);
                        println!("    startup: {}", seat.startup_path);
                    }
                    if let Some(error) = &seat.error {
                        eprintln!("    error: {error}");
                    }
                }
                for error in &report.errors {
                    eprintln!("seat: {error}");
                }
                if report.dry_run {
                    println!("dry run: nothing was written and no session was started");
                }
            }
            Ok(if report.dry_run || report.status == "running" {
                0
            } else {
                1
            })
        }
        Commands::Down { name, force } => {
            let report = supervise::down(&paths, name.or(instance).as_deref(), force)?;
            if json {
                output_json(&report)?;
            } else {
                println!(
                    "factory: {} {} ({} sessions stopped, {} missing)",
                    report.instance,
                    report.status,
                    report.sessions_stopped.len(),
                    report.sessions_missing.len()
                );
                if !report.released_claims.is_empty() {
                    println!("released claims: {}", report.released_claims.join(", "));
                }
            }
            Ok(0)
        }
        Commands::Ps { nodes } => {
            let report = supervise::ps(&paths, instance.as_deref())?;
            if json {
                output_json(&report)?;
            } else {
                print!("{}", supervise::format_ps(&report, nodes));
            }
            Ok(0)
        }
        Commands::Send { address, message } => {
            let text = message.join(" ");
            let report = supervise::send(&paths, &address, &text)?;
            if json {
                output_json(&report)?;
            } else {
                println!("sent to {} ({})", report.seat, report.session);
            }
            Ok(0)
        }
        Commands::Whoami { seat } => {
            let report = supervise::whoami(&paths, seat.as_deref())?;
            if json {
                output_json(&report)?;
            } else {
                println!("seat: {}", report.seat);
                println!("instance: {}", report.instance);
                println!("cwd: {}", report.cwd);
                println!("live: {}", if report.live { "yes" } else { "no" });
                println!(
                    "queue: {} queued, {} claimed, {} blocked",
                    report.queued, report.claimed, report.blocked
                );
                println!("skills: {}", report.skills.join(", "));
            }
            Ok(0)
        }
        Commands::Queue { command } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            run_queue(&paths, &inst, command, json)
        }
        Commands::Ticket { command } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            run_ticket(&paths, &inst, command, json)
        }
        Commands::Add {
            idea,
            title,
            repo,
            parent,
        } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            let (ticket, item) = tickets::ticket_add_with(
                &paths,
                &inst,
                title.as_deref(),
                &idea,
                repo.as_deref(),
                parent.as_deref(),
            )?;
            if let Some(item) = &item {
                let _ = supervise::nudge_item(&paths, &inst, &item.destination, &item.id);
            }
            // Say it now, not after the first build.
            let warning = sdlc::policy_problem(&ticket);
            if let Some(warning) = &warning {
                eprintln!("warning: the factory gate cannot pass this ticket yet: {warning}");
            }
            if json {
                output_json(&json!({"ticket": ticket, "queue_item": item, "warning": warning}))?;
            } else {
                let reference = ticket.reference();
                match &item {
                    Some(item) => println!("filed {reference} -> {inst} for triage ({})", item.id),
                    None => println!(
                        "proposed {reference} -> {inst}; it starts once a person approves it (`factory ticket state {reference} needs-triage`){}",
                        if ticket.parent.is_some() {
                            ", or once the factory accepts a split that names it in split_into"
                        } else {
                            ""
                        }
                    ),
                }
                println!("state: {}", ticket.state);
            }
            Ok(0)
        }
        Commands::Advance { ticket, force } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            let result = sdlc::advance_ticket(&paths, &inst, &ticket, force)?;
            if json {
                output_json(&result)?;
            } else {
                print_advance(&result);
            }
            Ok(0)
        }
        Commands::Route { ticket } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            let (ticket_obj, route, mut status) = sdlc::route_for_ticket(&paths, &inst, &ticket)?;
            if json {
                // Ids of criteria and reasons are for the page, not for a route.
                if let Some(status) = &mut status {
                    status.extra.remove(crate::outside::LIST);
                    status.extra.remove(crate::outside::RECORD);
                }
                output_json(&json!({
                    "ticket": ticket_obj.reference(),
                    "ticket_state": ticket_obj.state,
                    "route": route.label(),
                    "phase": route.phase(),
                    "seat_role": route.seat_role(),
                    "reason": route.reason,
                    "status": status,
                }))?;
            } else {
                println!(
                    "{}: {} -> seat role '{}' (ticket state: {})",
                    ticket_obj.reference(),
                    route.label(),
                    route.seat_role(),
                    ticket_obj.state
                );
            }
            Ok(0)
        }
        Commands::Answer {
            ticket,
            author,
            factory,
            question,
            text,
        } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            let answer_text = text.join(" ");
            let default_author = std::env::var("USER").unwrap_or_else(|_| "operator".to_string());
            let (answer_path, result) = sdlc::answer_question(
                &paths,
                &inst,
                &ticket,
                &answer_text,
                Some(author.as_deref().unwrap_or(&default_author)),
                factory,
                question.as_deref(),
            )?;
            if json {
                output_json(&json!({
                    "answer_file": answer_path.display().to_string(),
                    "advance": result,
                }))?;
            } else {
                println!("answer recorded: {}", answer_path.display());
                print_advance(&result);
            }
            Ok(0)
        }
        Commands::Gate { ticket, dir } => {
            // The tree being worked on: `--dir`, else the current directory
            // (a seat runs this in its ticket worktree, not the checkout).
            let repo = match dir {
                Some(dir) => dir,
                None => std::env::current_dir()?,
            };
            let result = sdlc::run_gate(&paths, &repo, ticket.as_deref())?;
            if json {
                output_json(&result)?;
            } else {
                if result.checks.is_empty() {
                    println!("gate: no commands configured in docs/sdlc/config.json");
                }
                for check in &result.checks {
                    println!(
                        "gate {:<10} {:<5} exit={} {}",
                        check.name,
                        if check.passed { "pass" } else { "fail" },
                        check
                            .exit_code
                            .map(|code| code.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                        check.command
                    );
                    if let Some(evidence) = &check.evidence {
                        println!("  evidence: {evidence}");
                    }
                }
                println!(
                    "gate: {}",
                    if result.passed {
                        "pass"
                    } else {
                        "fail (status routes to build)"
                    }
                );
            }
            Ok(if result.passed { 0 } else { 1 })
        }
        Commands::ShipCheck { ticket } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            let checked = sdlc::ship_check(&paths, &inst, &ticket)?;
            let commit = &checked.clearance.oid;
            if json {
                let mut value = serde_json::to_value(&checked.clearance)?;
                value["merged"] = json!(checked.merged);
                value["person"] = json!(!checked.cases.is_empty());
                value["cases"] = json!(checked.cases);
                value["stand_ins"] = json!(checked.stand_ins);
                output_json(&value)?;
            } else if checked.merged {
                println!(
                    "{commit} is already merged: do not merge again; push the final status.json"
                );
            } else {
                println!("{commit} is proven");
                if checked.cases.is_empty() {
                    println!(
                        "no person is needed: `factory merge {ticket} -- <command>` merges it"
                    );
                } else {
                    print_cases(&checked.cases);
                }
            }
            if !json && !checked.stand_ins.is_empty() {
                println!("for the pull request, not tried for real:");
                for line in &checked.stand_ins {
                    println!("- {line}");
                }
            }
            Ok(0)
        }
        Commands::Merge { ticket, command } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            use crate::merging::Ended;
            let (code, answer) = match crate::merging::merge(&paths, &inst, &ticket, &command, json)
            {
                Ok(Ended::Merged { commit, merged }) => {
                    if !json {
                        println!("{commit} is merged as {merged}: push the final status.json with this merged_sha");
                    }
                    (
                        0,
                        json!({"result": "merged", "commit": commit, "merged_sha": merged}),
                    )
                }
                Ok(Ended::NeedsPerson { commit, cases }) => {
                    if !json {
                        println!("{commit} was not merged");
                        print_cases(&cases);
                        println!("push status blocked and next human without questions of your own, and stop: the factory asks");
                    }
                    (
                        3,
                        json!({"result": "person-needed", "commit": commit, "cases": cases}),
                    )
                }
                Err(error) if json => (
                    1,
                    json!({"result": "not-merged", "error": format!("{error:#}")}),
                ),
                Err(error) => return Err(error),
            };
            if json {
                output_json(&answer)?;
            }
            Ok(code)
        }
        Commands::Init { path } => {
            let repo = path.unwrap_or(std::env::current_dir()?);
            let result = sdlc::init_project(&repo)?;
            if json {
                output_json(&result)?;
            } else {
                println!(
                    "{} {}",
                    result.path,
                    if result.created {
                        "created"
                    } else {
                        "already exists"
                    }
                );
                for note in &result.notes {
                    println!("- {note}");
                }
                println!("- commit and push this file to the base branch: the factory gate reads it there, not from the checkout");
                if !result.config.commands.is_empty() {
                    println!("commands:");
                    for (name, command) in &result.config.commands {
                        println!("  {name}: {command}");
                    }
                }
            }
            Ok(0)
        }
        Commands::Open { print } => {
            if ["FACTORY_SEAT", "FACTORY_RUN"]
                .iter()
                .any(|name| std::env::var(name).is_ok_and(|value| !value.trim().is_empty()))
            {
                bail!("the dashboard is for a person; a seat uses the commands");
            }
            let status = service::daemon_start(&paths)?;
            let door = crate::actions::doorway(&paths, &status.url, None)?;
            if print {
                println!("{}", door.display());
                return Ok(0);
            }
            let opened = std::process::Command::new(actions::OPENER)
                .arg(&door)
                .status()
                .is_ok_and(|status| status.success());
            if !opened {
                println!("open this file in your browser: {}", door.display());
            }
            println!("dashboard: {}", status.url);
            Ok(0)
        }
        Commands::Serve { host, port, once } => {
            match hub::serve(&paths, HubOptions { host, port, once })? {
                Some(report) => {
                    if json {
                        output_json(&report)?;
                    } else {
                        println!(
                            "tick: {} instances, {} tickets, {} advanced, {} errors",
                            report.instances,
                            report.tickets,
                            report.queued.len(),
                            report.errors.len()
                        );
                        for error in &report.errors {
                            eprintln!("tick error: {error}");
                        }
                    }
                    Ok(0)
                }
                None => Ok(0),
            }
        }
        Commands::Daemon { command } => match command {
            DaemonCommand::Start => {
                let status = service::daemon_start(&paths)?;
                if json {
                    output_json(&status)?;
                } else {
                    println!(
                        "hub started: {} (pid {})",
                        status.url,
                        status
                            .pid
                            .map(|pid| pid.to_string())
                            .unwrap_or_else(|| "?".to_string())
                    );
                    println!("log: {}", status.log);
                }
                Ok(0)
            }
            DaemonCommand::Stop => {
                let status = service::daemon_stop(&paths)?;
                if json {
                    output_json(&status)?;
                } else if status.running {
                    println!("hub is still running (pid {:?})", status.pid);
                } else {
                    println!("hub stopped");
                }
                Ok(if status.running { 1 } else { 0 })
            }
            DaemonCommand::Status => {
                let status = service::daemon_status(&paths)?;
                if json {
                    output_json(&status)?;
                } else {
                    println!("running: {}", if status.running { "yes" } else { "no" });
                    if let Some(pid) = status.pid {
                        println!("pid: {pid}");
                    }
                    println!("url: {}", status.url);
                    println!("reachable: {}", if status.reachable { "yes" } else { "no" });
                    println!("log: {}", status.log);
                }
                Ok(if status.running { 0 } else { 1 })
            }
        },
        Commands::Events { lines, follow } => run_events(&paths, lines, follow, json),
        Commands::Machine { command } => match command {
            MachineCommand::Add { name, destination } => {
                machines::add(&paths, &name, &destination)?;
                if json {
                    output_json(&json!({"added": name, "destination": destination}))?;
                } else {
                    println!("added {name} ({destination})");
                }
                Ok(0)
            }
            MachineCommand::List => {
                let list = machines::list(&paths)?;
                if json {
                    output_json(&json!({"machines": list}))?;
                } else {
                    print!("{}", machines::render_list(&list));
                }
                Ok(0)
            }
            MachineCommand::Remove { name } => {
                machines::remove(&paths, &name)?;
                if json {
                    output_json(&json!({"removed": name}))?;
                } else {
                    println!("removed {name}");
                }
                Ok(0)
            }
            MachineCommand::Check { name } => {
                let report = machines::check(&paths, name.as_deref())?;
                if json {
                    output_json(&report)?;
                } else {
                    if let Some(note) = &report.note {
                        eprintln!("note: {note}");
                    }
                    print!("{}", machines::render_check(&report));
                }
                Ok(if report.ok { 0 } else { 1 })
            }
        },
        Commands::Update { project } => {
            println!("{}", crate::update::run(&paths, project.as_deref())?);
            Ok(0)
        }
        Commands::Scrub => {
            use std::io::{Read as _, Write as _};
            let mut bytes = Vec::new();
            std::io::stdin().read_to_end(&mut bytes)?;
            std::io::stdout().write_all(&crate::private::Private::here().scrub(bytes))?;
            Ok(0)
        }
        Commands::Heartbeat { item, seat } => {
            let inst = resolve_instance(&paths, instance.as_deref())?;
            let renewed = runs::heartbeat_held(&paths, &inst, item.as_deref(), seat.as_deref())?;
            if json {
                output_json(&json!({"instance": inst, "runs": renewed}))?;
            } else if renewed.is_empty() {
                println!("no claimed items to renew");
            } else {
                for run in &renewed {
                    println!("alive: {} ({})", run.id, run.item);
                }
            }
            Ok(0)
        }
        Commands::Status => {
            let board = hub::build_board(&paths)?;
            if json {
                output_json(&board)?;
            } else {
                println!(
                    "{} {} on {} (YOLO default: on)",
                    board.product, board.version, board.machine
                );
                if board.instances.is_empty() {
                    println!("no factory instances; run `factory up`");
                }
                for inst in &board.instances {
                    println!(
                        "{}: {} in {} | queue {} queued, {} claimed, {} blocked, {} done | tickets {} total, {} done",
                        inst.name,
                        inst.status,
                        inst.cwd,
                        inst.queue.queued,
                        inst.queue.claimed,
                        inst.queue.blocked,
                        inst.queue.done,
                        inst.tickets.total,
                        inst.tickets.done
                    );
                }
                if !board.attention.is_empty() {
                    println!("needs a person:");
                    for item in &board.attention {
                        println!(
                            "  {} {} {} {}",
                            item.id,
                            item.ticket.as_deref().unwrap_or("-"),
                            item.destination,
                            item.summary
                        );
                    }
                }
                if !board.proposals.is_empty() {
                    println!("waiting for approval (`needs-triage` approves, `wontfix` declines):");
                    for proposal in &board.proposals {
                        println!(
                            "  {0} in {2}: factory --instance {1} ticket state {0} needs-triage",
                            proposal.ticket, proposal.instance, proposal.repo
                        );
                    }
                }
            }
            Ok(0)
        }
    }
}

fn run_queue(
    paths: &FactoryPaths,
    instance: &str,
    command: QueueCommand,
    json: bool,
) -> Result<i32> {
    match command {
        QueueCommand::Create {
            destination,
            summary,
            body,
            body_file,
            ticket,
            phase,
            context,
        } => {
            let summary = summary
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| anyhow!("queue create needs --summary"))?;
            // Queue summaries are public on the board: free text can carry
            // issue text, so it goes to the body, which only the claimant
            // reads, and the summary is a reference and a phase.
            let ticket = ticket
                .map(|reference| {
                    // A title in place of a reference would reach the board
                    // as one: a reference is letters, a dash, and a number.
                    let id = tickets::canonical_ticket_id(&reference);
                    let valid = id.split_once('-').is_some_and(|(kind, number)| {
                        (1..=10).contains(&kind.len())
                            && kind.bytes().all(|byte| byte.is_ascii_alphabetic())
                            && !number.is_empty()
                            && number.bytes().all(|byte| byte.is_ascii_digit())
                    });
                    if !valid {
                        bail!("--ticket takes a reference such as T-12");
                    }
                    Ok(id)
                })
                .transpose()?;
            let work = phase.as_deref().unwrap_or("work");
            let label = match ticket.as_deref() {
                Some(id) => format!("{} {work}", id.to_ascii_uppercase()),
                None => format!("{work} for {destination}"),
            };
            let body = Some(match body {
                Some(body) => format!("{summary}\n\n{body}"),
                None => summary,
            });
            let summary = label;
            let asked = crate::questions::filed(
                paths,
                instance,
                &destination,
                body.as_deref(),
                body_file.as_deref(),
            );
            let item = queue::create_item(
                paths,
                instance,
                NewQueueItem {
                    destination,
                    summary,
                    body,
                    body_file: body_file.map(|path| path.display().to_string()),
                    source: Some("cli".to_string()),
                    ticket,
                    phase,
                    context,
                    dedup_key: None,
                    answers_delivered: None,
                    basis: None,
                    head: None,
                    merge: None,
                    asked,
                },
            )?;
            let _ = supervise::nudge_item(paths, instance, &item.destination, &item.id);
            if json {
                output_json(&item)?;
            } else {
                println!(
                    "created {} -> {} ({})",
                    item.id, item.destination, item.status
                );
            }
            Ok(0)
        }
        QueueCommand::List {
            destination,
            status,
        } => {
            let items =
                queue::list_items(paths, instance, destination.as_deref(), status.as_deref())?;
            if json {
                output_json(&items)?;
            } else if items.is_empty() {
                println!("no queue items");
            } else {
                for item in &items {
                    println!(
                        "{}\t{:<8}\t{:<30}\t{:<8}\t{}",
                        item.id,
                        item.status.to_string(),
                        item.destination,
                        item.phase.as_deref().unwrap_or("-"),
                        item.summary
                    );
                }
            }
            Ok(0)
        }
        QueueCommand::Show { id } => {
            let item = queue::get_item(paths, instance, &id)?;
            if json {
                output_json(&item)?;
            } else {
                println!("id: {}", item.id);
                println!("status: {}", item.status);
                println!("destination: {}", item.destination);
                println!("summary: {}", item.summary);
                if let Some(ticket) = &item.ticket {
                    println!("ticket: {ticket}");
                }
                if let Some(phase) = &item.phase {
                    println!("phase: {phase}");
                }
                if let Some(claimed) = &item.claimed_by {
                    println!("claimed_by: {claimed}");
                }
                if let Some(reason) = &item.blocked_reason {
                    println!("blocked_reason: {reason}");
                }
                if let Some(on) = &item.blocked_on {
                    println!("blocked_on: {on}");
                }
                if let Some(outcome) = &item.outcome {
                    println!("outcome: {outcome}");
                }
                if let Some(file) = &item.body_file {
                    println!("body_file: {file}");
                }
                if let Some(body) = &item.body {
                    println!("body:\n{body}");
                }
                for context in &item.context {
                    println!("context: {context}");
                }
                println!("history:");
                for event in &item.history {
                    println!(
                        "  {} {} {} -> {} {}",
                        event.at,
                        event.actor,
                        event.from,
                        event.to,
                        event.note.as_deref().unwrap_or("")
                    );
                }
            }
            Ok(0)
        }
        QueueCommand::Claim { id, by } => {
            let item = queue::claim_item(paths, instance, &id, by.as_deref())?;
            if json {
                output_json(&item)?;
            } else {
                println!(
                    "claimed {} by {} as run {}",
                    item.id,
                    item.claimed_by.as_deref().unwrap_or("?"),
                    item.run.as_deref().unwrap_or("?")
                );
                if let Some(run) = item.run.as_deref() {
                    println!(
                        "pass --run {run} to heartbeat, complete, block, or hand off this item"
                    );
                }
                // The item may have been read before this claim.
                if crate::checkout::has_note(&item) {
                    println!("packet: {}", item.body_file.as_deref().unwrap_or("?"));
                }
            }
            Ok(0)
        }
        QueueCommand::Complete { id, outcome, actor } => {
            let item =
                queue::complete_item(paths, instance, &id, outcome.as_deref(), actor.as_deref())?;
            if json {
                output_json(&item)?;
            } else {
                println!("completed {}", item.id);
            }
            Ok(0)
        }
        QueueCommand::Fail { id, outcome, actor } => {
            let item =
                queue::fail_item(paths, instance, &id, outcome.as_deref(), actor.as_deref())?;
            if json {
                output_json(&item)?;
            } else {
                println!("failed {}", item.id);
            }
            Ok(0)
        }
        QueueCommand::Block {
            id,
            reason,
            on,
            actor,
        } => {
            let item = queue::block_item(
                paths,
                instance,
                &id,
                reason.as_deref(),
                on.as_deref(),
                actor.as_deref(),
            )?;
            if json {
                output_json(&item)?;
            } else {
                println!("blocked {}", item.id);
            }
            Ok(0)
        }
        QueueCommand::Handoff {
            id,
            to,
            note,
            actor,
        } => {
            let item =
                queue::handoff_item(paths, instance, &id, &to, note.as_deref(), actor.as_deref())?;
            if json {
                output_json(&item)?;
            } else {
                println!("handed off {} -> {}", item.id, item.destination);
            }
            Ok(0)
        }
        QueueCommand::Leave {
            id,
            note,
            note_file,
            recommend,
            recommend_file,
        } => {
            let text = |given: Option<String>, file: Option<PathBuf>| match file {
                Some(file) => std::fs::read_to_string(&file)
                    .with_context(|| format!("read {}", file.display()))
                    .map(Some),
                None => Ok(given),
            };
            let note = text(note, note_file)?.unwrap_or_default();
            let recommend = text(recommend, recommend_file)?;
            let item = crate::questions::leave(paths, instance, &id, &note, recommend.as_deref())?;
            // The reference only: the texts are for the card.
            if json {
                output_json(&json!({"id": item.id, "ticket": item.ticket}))?;
            } else {
                println!("left {} to a person", item.id);
            }
            Ok(0)
        }
        QueueCommand::Transitions { id } => {
            let item = queue::get_item(paths, instance, &id)?;
            if json {
                output_json(&item.history)?;
            } else {
                for event in &item.history {
                    println!(
                        "{} {} {} -> {} {}",
                        event.at,
                        event.actor,
                        event.from,
                        event.to,
                        event.note.as_deref().unwrap_or("")
                    );
                }
            }
            Ok(0)
        }
    }
}

fn run_ticket(
    paths: &FactoryPaths,
    instance: &str,
    command: TicketCommand,
    json: bool,
) -> Result<i32> {
    match command {
        TicketCommand::List => {
            let list = tickets::list_tickets(paths, instance)?;
            if json {
                output_json(&list)?;
            } else if list.is_empty() {
                println!("no tickets");
            } else {
                for ticket in &list {
                    println!(
                        "{}\t{:<16}\t{}\t{}",
                        ticket.reference(),
                        ticket.state,
                        ticket.queue_item.as_deref().unwrap_or("-"),
                        ticket.repo
                    );
                }
            }
            Ok(0)
        }
        TicketCommand::Show { ticket } => {
            let ticket_obj = tickets::load_ticket(paths, instance, &ticket)?;
            let md_path = paths
                .tickets_dir(instance)
                .join(format!("{}.md", ticket_obj.id));
            if json {
                output_json(&json!({
                    "ticket": ticket_obj,
                    "ticket_file": md_path.display().to_string(),
                }))?;
            } else {
                println!("ticket: {}", ticket_obj.reference());
                println!("state: {}", ticket_obj.state);
                if let Some(category) = &ticket_obj.category {
                    println!("category: {category}");
                }
                println!("repo: {}", ticket_obj.repo);
                println!("title: {}", ticket_obj.title);
                if let Some(item) = &ticket_obj.queue_item {
                    println!("queue_item: {item}");
                }
                println!("ticket_file: {}", md_path.display());
            }
            Ok(0)
        }
        TicketCommand::State {
            ticket,
            state,
            note,
        } => {
            let ticket_obj =
                tickets::set_ticket_state(paths, instance, &ticket, &state, note.as_deref())?;
            if json {
                output_json(&ticket_obj)?;
            } else {
                println!("{} -> {}", ticket_obj.reference(), ticket_obj.state);
            }
            Ok(0)
        }
        TicketCommand::Category { ticket, category } => {
            let ticket_obj = tickets::set_ticket_category(paths, instance, &ticket, &category)?;
            if json {
                output_json(&ticket_obj)?;
            } else {
                println!(
                    "{} category {}",
                    ticket_obj.reference(),
                    ticket_obj.category.as_deref().unwrap_or("?")
                );
            }
            Ok(0)
        }
    }
}

fn print_event_line(line: &str, json: bool) {
    if json {
        println!("{line}");
        return;
    }
    if let Ok(event) = serde_json::from_str::<state::EventRecord>(line) {
        println!("{} {:<14} {}", event.at, event.event, event.message);
    }
}

fn run_events(paths: &FactoryPaths, lines: usize, follow: bool, json: bool) -> Result<i32> {
    let path = paths.events_file();
    if !follow {
        let events = state::read_events(paths, lines)?;
        if json {
            output_json(&events)?;
        } else {
            for event in &events {
                println!("{} {:<14} {}", event.at, event.event, event.message);
            }
        }
        return Ok(0);
    }
    let mut offset = 0usize;
    if path.exists() {
        let data = fs::read_to_string(&path).unwrap_or_default();
        let all: Vec<&str> = data
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let start = all.len().saturating_sub(lines);
        for line in &all[start..] {
            print_event_line(line, json);
        }
        offset = data.len();
    }
    loop {
        thread::sleep(Duration::from_millis(500));
        let Ok(data) = fs::read_to_string(&path) else {
            continue;
        };
        if data.len() < offset {
            offset = 0;
        }
        if data.len() > offset {
            let new_data = &data[offset..];
            for line in new_data.lines().filter(|line| !line.trim().is_empty()) {
                print_event_line(line, json);
            }
            offset = data.len();
        }
    }
}

pub fn parse_for_test(args: &[&str]) -> Result<Cli> {
    Cli::try_parse_from(args).map_err(|error| anyhow!(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_core_commands() {
        let cli = parse_for_test(&["factory", "up", "--dry-run"]).unwrap();
        assert!(matches!(cli.command, Commands::Up { dry_run: true, .. }));
        let cli =
            parse_for_test(&["factory", "queue", "list", "--status", "queued", "--json"]).unwrap();
        assert!(cli.json);
        assert!(matches!(cli.command, Commands::Queue { .. }));
        let cli =
            parse_for_test(&["factory", "answer", "T-1", "keep", "CSV", "--factory"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Answer { factory: true, .. }
        ));
        assert!(parse_for_test(&["factory"]).is_err());
    }

    #[test]
    fn auto_install_skips_read_only_commands() {
        let cli = parse_for_test(&["factory", "skills", "list"]).unwrap();
        assert!(!auto_install_enabled(&cli.command));
        let cli = parse_for_test(&["factory", "status"]).unwrap();
        assert!(auto_install_enabled(&cli.command));
        for read_only in [
            &["factory", "doctor"][..],
            &["factory", "up", "--dry-run"],
            &["factory", "setup", "--dry-run"],
        ] {
            let cli = parse_for_test(read_only).unwrap();
            assert!(!auto_install_enabled(&cli.command), "{read_only:?}");
        }
        let cli = parse_for_test(&["factory", "setup"]).unwrap();
        assert!(auto_install_enabled(&cli.command));
        let cli = parse_for_test(&["factory", "up"]).unwrap();
        assert!(auto_install_enabled(&cli.command));
    }
}
