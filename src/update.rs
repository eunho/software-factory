//! The factory brings itself up to date from its own repository: when one of
//! the projects is the factory's source, what was merged there is built,
//! tried, and put in place of the running program.
//!
//! A process of its own does it, since the hub is replaced on the way:
//! build, try the new program on an empty home, start nothing new and wait
//! until no agent works, switch, and see the new hub finish a dispatcher
//! tick. If it does not, the old program is put back and that commit is not
//! tried again by itself.

use crate::hub::TickHealth;
use crate::state::{self, emit_event, FactoryPaths, InstanceState, NewEvent};
use crate::util::{now_iso, output_within, read_json, temp_sibling, write_json, FileLock};
use crate::{branch, gate, queue, runs, sdlc, service, tickets};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How often the source repository is looked at.
pub const EVERY: Duration = Duration::from_secs(120);
/// Set when a person asks, so they need not wait for `EVERY`.
pub static WAKE: AtomicBool = AtomicBool::new(false);
const BUILD_LIMIT: Duration = Duration::from_secs(30 * 60);
/// Longer than one run may take.
const IDLE_LIMIT: Duration = Duration::from_secs(2 * 60 * 60);
/// For a new hub to answer: a first start installs the bundled skills, which
/// takes long on a busy machine. One that ends is not waited for.
const HEALTH_LIMIT: Duration = Duration::from_secs(120);

/// `update.json`: what a person chose.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Choice {
    /// The project the factory updates itself from, by itself.
    project: Option<String>,
}

/// `state/update.json`: how the last update went.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// The commit the installed program was built from, when known.
    pub installed: Option<String>,
    /// The last commit looked at: done, failed, or nothing to build.
    pub tried: Option<String>,
    /// `building`, `waiting`, `switching`, `done`, or `failed`.
    pub stage: String,
    pub at: Option<String>,
    pub error: Option<String>,
}

fn choice_path(paths: &FactoryPaths) -> PathBuf {
    paths.home.join("update.json")
}

fn progress_path(paths: &FactoryPaths) -> PathBuf {
    paths.state_dir().join("update.json")
}

fn choice(paths: &FactoryPaths) -> Result<Choice> {
    let path = choice_path(paths);
    if !path.try_exists()? {
        return Ok(Choice::default());
    }
    read_json(&path)
}

fn progress(paths: &FactoryPaths) -> Progress {
    read_json(&progress_path(paths)).unwrap_or_default()
}

fn lock(paths: &FactoryPaths, name: &str, wait: Duration) -> Result<FileLock> {
    FileLock::acquire(&paths.state_dir().join(name), wait, "the factory's update")
}

/// Whether an update waits to switch: nothing new starts meanwhile. The
/// lock ends with the updating process, so a crash cannot hold work back.
pub fn holding(paths: &FactoryPaths) -> bool {
    let hold = paths.state_dir().join("update-hold.lock");
    hold.exists() && lock(paths, "update-hold.lock", Duration::ZERO).is_err()
}

fn running(paths: &FactoryPaths) -> bool {
    paths.state_dir().join("update.lock").exists()
        && lock(paths, "update.lock", Duration::ZERO).is_err()
}

/// The base branch and its last fetched commit, when the project's
/// repository is this program's source.
fn source(state: &InstanceState) -> Option<(String, String)> {
    let repo = Path::new(&state.cwd);
    let base = sdlc::trusted_base(repo).ok()?;
    let head = branch::base_head(repo, &base)?;
    is_source(repo, &head).ok()?.then_some((base, head))
}

/// Whether `commit` of `repo` is this program's source. An error when the
/// repository could not be read, which is no "no".
pub(crate) fn is_source(repo: &Path, commit: &str) -> Result<bool> {
    let manifest =
        branch::text_at(repo, commit, "Cargo.toml").map_err(|error| anyhow::anyhow!(error))?;
    let own = format!("name = \"{}\"", env!("CARGO_PKG_NAME"));
    Ok(manifest.is_some_and(|manifest| {
        manifest
            .lines()
            .take_while(|line| line.trim() != "[dependencies]")
            .any(|line| line.trim() == own)
    }))
}

/// Merged code runs on this machine as the person, so a person merges it.
fn person_merges(repo: &Path, base: &str) -> Result<()> {
    match gate::policy_at_base(repo, base)? {
        Some((policy, _)) if policy.gates.merge == "human" => Ok(()),
        _ => bail!(
            "the factory updates itself only from a repository where a person approves each merge (`gates.merge` is `human` on {base})"
        ),
    }
}

/// For the projects page; null for any other repository.
pub fn view(paths: &FactoryPaths, state: &InstanceState) -> Value {
    let Some((_, head)) = source(state) else {
        return Value::Null;
    };
    let now = progress(paths);
    let busy = running(paths);
    // A process that ended midway left its stage behind.
    let cut_short = !busy && matches!(now.stage.as_str(), "building" | "waiting" | "switching");
    json!({
        "on": choice(paths).is_ok_and(|choice| choice.project.as_deref() == Some(&state.name)),
        "head": head,
        "current": now.installed.as_deref() == Some(&head),
        "installed": now.installed,
        "stage": if busy { now.stage.as_str() } else if now.error.is_some() || cut_short { "failed" } else { "" },
        "at": now.at,
        "error": if cut_short { Some("the last update was cut short".to_string()) } else { now.error },
    })
}

/// Turn updating by itself on or off for a project.
pub fn choose(paths: &FactoryPaths, project: &str, on: bool) -> Result<()> {
    let state = state::load_instance(paths, project)?;
    if on {
        let (base, _) = source(&state).context("this is not the factory's own repository")?;
        person_merges(Path::new(&state.cwd), &base)?;
    }
    write_json(
        &choice_path(paths),
        &Choice {
            project: on.then(|| project.to_string()),
        },
    )?;
    WAKE.store(on, Ordering::Relaxed);
    Ok(())
}

/// Look for merged changes and start an update for them (the hub's thread).
pub fn look(paths: &FactoryPaths) -> Result<()> {
    let Some(project) = choice(paths)?.project else {
        return Ok(());
    };
    let state = state::load_instance(paths, &project)?;
    let repo = Path::new(&state.cwd);
    let (base, _) = source(&state).context("the update project is not the factory's repository")?;
    if !branch::refresh_base(repo, &base) {
        bail!("could not fetch {base} of {project}");
    }
    let head = branch::base_head(repo, &base).context("read the base branch")?;
    let mut now = progress(paths);
    if now.tried.as_deref() == Some(&head) || running(paths) {
        return Ok(());
    }
    // A ticket's notes alone make no new program.
    let same = now.installed.as_deref().is_some_and(|installed| {
        branch::changed_paths(repo, installed, &head).is_some_and(|changed| {
            changed
                .iter()
                .all(|path| path.starts_with("docs/") || path.starts_with("tests/"))
        })
    });
    if same {
        now.tried = Some(head.clone());
        now.installed = Some(head);
        return write_json(&progress_path(paths), &now);
    }
    start(paths, &project)
}

/// Start `factory update` on its own; it outlives this hub.
pub fn start(paths: &FactoryPaths, project: &str) -> Result<()> {
    if running(paths) {
        bail!("an update is under way");
    }
    let logs = paths.home.join("logs");
    fs::create_dir_all(&logs)?;
    let log = fs::File::create(logs.join("update.log"))?;
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["update", "--project", project])
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    let mut child = command.spawn().context("start the update")?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Bring the installed program up to the project's base branch, now.
pub fn run(paths: &FactoryPaths, project: Option<&str>) -> Result<String> {
    if tickets::by_an_agent() {
        bail!("only a person or the hub updates the factory");
    }
    // Known before the file under this name changes.
    let program = std::env::current_exe()?.canonicalize()?;
    let _update = lock(paths, "update.lock", Duration::from_secs(1))?;
    let state = match project {
        Some(project) => state::load_instance(paths, project)?,
        None => state::list_instances(paths)?
            .into_iter()
            .find(|state| source(state).is_some())
            .context("no project is the factory's own repository")?,
    };
    let repo = PathBuf::from(&state.cwd);
    let (base, _) = source(&state).context("this is not the factory's own repository")?;
    if !branch::refresh_base(&repo, &base) {
        bail!("could not fetch {base}");
    }
    let head = branch::base_head(&repo, &base).context("read the base branch")?;
    person_merges(&repo, &base)?;
    let mut now = progress(paths);
    if now.installed.as_deref() == Some(&head) && now.error.is_none() {
        return Ok(format!("already up to date ({})", &head[..8]));
    }
    now.tried = Some(head.clone());
    now.error = None;
    let result = replace(paths, &program, &repo, &head, &mut |stage| {
        now.stage = stage.to_string();
        now.at = Some(now_iso());
        println!("{stage}");
        write_json(&progress_path(paths), &now)
    });
    let mut now = progress(paths);
    now.at = Some(now_iso());
    let (event, message) = match &result {
        Ok(()) => {
            now.stage = "done".to_string();
            now.installed = Some(head.clone());
            ("updated", format!("the factory now runs {}", &head[..8]))
        }
        Err(error) => {
            now.stage = "failed".to_string();
            now.error = Some(format!("{error:#}"));
            (
                "update-failed",
                format!("the update to {} failed; the old version stays", &head[..8]),
            )
        }
    };
    write_json(&progress_path(paths), &now)?;
    emit_event(
        paths,
        NewEvent {
            event,
            instance: Some(&state.name),
            message: &message,
            ..NewEvent::default()
        },
    )?;
    result.map(|()| message)
}

fn replace(
    paths: &FactoryPaths,
    program: &Path,
    repo: &Path,
    head: &str,
    stage: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<()> {
    let dir = paths.home.join("update");
    fs::create_dir_all(&dir)?;
    stage("building")?;
    let built = build(&dir, repo, head)?;
    let result = try_out(paths, &dir, &built)
        .context("the new version does not work")
        .and_then(|()| {
            stage("waiting")?;
            let hold = lock(paths, "update-hold.lock", Duration::from_secs(5))?;
            wait_until_idle(paths)?;
            stage("switching")?;
            let result = switch(paths, &dir, program, &built);
            drop(hold);
            result
        });
    let _ = fs::remove_file(&built);
    result
}

/// Build `head` from a worktree of its own; what is kept between builds is
/// only cargo's cache.
fn build(dir: &Path, repo: &Path, head: &str) -> Result<PathBuf> {
    let (tree, target) = (dir.join("source"), dir.join("target"));
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command.arg("-C").arg(repo).args(args);
        output_within(
            command,
            &format!("git {}", args[0]),
            Duration::from_secs(120),
        )
    };
    let place = tree.display().to_string();
    // One left by an update that was cut short.
    let _ = git(&["worktree", "remove", "--force", &place]);
    let _ = fs::remove_dir_all(&tree);
    let _ = git(&["worktree", "prune"]);
    git(&["worktree", "add", "--quiet", "--detach", &place, head])?;
    let cargo = std::env::var("FACTORY_CARGO_BIN").unwrap_or_else(|_| "cargo".to_string());
    let mut command = Command::new(cargo);
    command
        .args([
            "build",
            "--quiet",
            "--release",
            "--locked",
            "--bin",
            "factory",
        ])
        .current_dir(&tree)
        .env("CARGO_TARGET_DIR", &target);
    let result = output_within(command, "cargo build", BUILD_LIMIT);
    let _ = git(&["worktree", "remove", "--force", &place]);
    result?;
    // A copy, so a later build cannot change what was tried.
    let built = dir.join("next");
    fs::copy(
        target.join(format!("release/factory{}", std::env::consts::EXE_SUFFIX)),
        &built,
    )
    .context("cargo made no program")?;
    Ok(built)
}

/// The new program reads the real records, and serves on an empty home.
fn try_out(paths: &FactoryPaths, dir: &Path, built: &Path) -> Result<()> {
    let mut status = Command::new(built);
    status
        .arg("status")
        .env("FACTORY_HOME", &paths.home)
        .env("FACTORY_SKILLS_AUTO", "0");
    output_within(status, "factory status", Duration::from_secs(30))?;

    let home = dir.join("trial");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home)?;
    let port = std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port();
    let mut child = Command::new(built)
        .args(["serve", "--host", "127.0.0.1", "--port", &port.to_string()])
        .env("FACTORY_HOME", &home)
        .env("FACTORY_CLAUDE_SKILLS_DIR", home.join("claude"))
        .env("FACTORY_AGENTS_SKILLS_DIR", home.join("agents"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    let answered = loop {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break true;
        }
        if child.try_wait()?.is_some() || started.elapsed() > HEALTH_LIMIT {
            break false;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&home);
    if !answered {
        bail!("its hub does not start");
    }
    Ok(())
}

/// What is being worked on right now, if anything.
fn at_work(paths: &FactoryPaths) -> Result<Option<String>> {
    for state in state::list_instances(paths)? {
        if let Some(run) = runs::list(paths, &state.name)
            .into_iter()
            .find(runs::Run::is_open)
        {
            return Ok(Some(run.id));
        }
        if let Some(item) = queue::load_all_items(paths, &state.name)?
            .into_iter()
            .find(|item| item.status == queue::QueueStatus::Claimed)
        {
            return Ok(Some(item.id));
        }
        let checks = paths.instance_dir(&state.name).join("gates");
        if fs::read_dir(checks)
            .into_iter()
            .flatten()
            .flatten()
            .any(|ticket| ticket.path().join("job.json").exists())
        {
            return Ok(Some("a check".to_string()));
        }
    }
    Ok(None)
}

fn wait_until_idle(paths: &FactoryPaths) -> Result<()> {
    let started = Instant::now();
    let mut quiet = 0;
    // Quiet three times in a row: the dispatcher may have been starting
    // something as the hold began.
    while quiet < 3 {
        match at_work(paths)? {
            None => quiet += 1,
            Some(what) => {
                quiet = 0;
                if started.elapsed() > IDLE_LIMIT {
                    bail!("{what} was still being worked on after two hours");
                }
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

/// Put `new` in place of `program`: complete, or not at all.
fn put(new: &Path, program: &Path) -> Result<()> {
    let draft = temp_sibling(program);
    fs::copy(new, &draft)
        .and_then(|_| fs::rename(&draft, program))
        .inspect_err(|_| {
            let _ = fs::remove_file(&draft);
        })
        .with_context(|| format!("replace {}", program.display()))
}

fn switch(paths: &FactoryPaths, dir: &Path, program: &Path, built: &Path) -> Result<()> {
    let previous = dir.join("previous");
    fs::copy(program, &previous).context("keep the old version")?;
    let had_hub = service::daemon_status(paths)?.running;
    if had_hub {
        service::daemon_stop(paths)?;
    }
    let started = put(built, program).and_then(|()| {
        if had_hub {
            start_hub(paths, program)?;
        }
        Ok(())
    });
    let Err(error) = started else {
        return Ok(());
    };
    let back = service::daemon_stop(paths)
        .and_then(|_| put(&previous, program))
        .and_then(|()| {
            if had_hub {
                start_hub(paths, program)?;
            }
            Ok(())
        });
    match back {
        Ok(()) => Err(error.context("the old version is back")),
        Err(again) => Err(error.context(format!(
            "the old version could not be put back ({again:#}); it is kept at {}",
            previous.display()
        ))),
    }
}

/// Start the hub from `program` and see its dispatcher finish a tick.
fn start_hub(paths: &FactoryPaths, program: &Path) -> Result<()> {
    let mut command = Command::new(program);
    command
        .args(["daemon", "start"])
        .env("FACTORY_HOME", &paths.home);
    output_within(command, "factory daemon start", Duration::from_secs(60))?;
    let started = Instant::now();
    while started.elapsed() < HEALTH_LIMIT {
        let status = service::daemon_status(paths)?;
        let Some(pid) = status.pid else {
            bail!("the new hub stopped by itself; see {}", status.log);
        };
        let tick: Option<TickHealth> = crate::hub::read_tick_health(paths);
        if status.reachable && tick.is_some_and(|tick| tick.pid == pid) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    bail!("the new hub finished no dispatcher tick in time")
}
