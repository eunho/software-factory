use crate::runs::Run;
use crate::specs::{normalize_runtime, Fallback, ResolvedSeat};
use crate::util::shell_quote;
use crate::yolo::{claude_posture_args, codex_posture_args, yolo_enabled_with, LaunchPolicy};
use anyhow::{bail, Result};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct LaunchPlan {
    pub seat: String,
    pub runtime: String,
    pub policy: String,
    pub yolo: bool,
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub shell_command: String,
    pub startup_prompt: String,
}

pub fn policy_label(policy: LaunchPolicy) -> &'static str {
    match policy {
        LaunchPolicy::Default => "default",
        LaunchPolicy::Locked => "locked",
        LaunchPolicy::FullBypass => "full-bypass",
    }
}

/// Put the directory of the running `factory` first on the seat's PATH. Being
/// on PATH somewhere is not enough: an older `factory` earlier on PATH would
/// win, and seats must call the same CLI that launched them.
fn ensure_factory_binary_on_path(env: &mut Vec<(String, String)>) {
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let Some(directory) = executable.parent() else {
        return;
    };
    let current = std::env::var("PATH").unwrap_or_default();
    let mut entries = current.split(':').filter(|entry| !entry.is_empty());
    if entries
        .next()
        .is_some_and(|first| Path::new(first) == directory)
    {
        return;
    }
    let directory_text = directory.to_string_lossy().into_owned();
    let rest: Vec<&str> = current
        .split(':')
        .filter(|entry| !entry.is_empty() && Path::new(entry) != directory)
        .collect();
    let value = std::iter::once(directory_text.as_str())
        .chain(rest)
        .collect::<Vec<_>>()
        .join(":");
    env.push(("PATH".to_string(), value));
}

/// The prompt a seat's own session starts with. As with `run_prompt`, `limits`
/// finds a Codex session by it.
pub(crate) fn seat_prompt(
    address: &str,
    member: &str,
    instance: &str,
    startup_path: &str,
) -> String {
    format!(
        "You are {address}, the {member} seat of factory {instance}. Read {startup_path} and follow it before any work. Use the `factory` CLI to read your queue, claim work, and hand off. Never wait at a prompt."
    )
}

pub fn build_launch_plan_with_env(
    seat: &ResolvedSeat,
    instance: &str,
    startup_path: &str,
    yolo_env: Option<&str>,
) -> Result<LaunchPlan> {
    let policy = LaunchPolicy::parse(seat.member.policy.as_deref())?;
    let yolo = yolo_enabled_with(yolo_env, policy);
    let runtime = seat.runtime.as_str();
    let address = seat.address(instance);
    let startup_prompt = seat_prompt(&address, &seat.member.id, instance, startup_path);
    let (program, mut args, env) = harness(
        runtime,
        seat.member.model.as_deref(),
        seat.member.effort.as_deref(),
        yolo,
        &address,
        instance,
    )
    .map_err(|error| anyhow::anyhow!("seat '{}': {error}", seat.local_address()))?;
    // Pass the startup prompt as the initial user prompt. Both harnesses accept
    // a positional prompt, so no keystrokes race the interactive TUI startup.
    args.push(startup_prompt.clone());
    let shell_command = build_shell_command(&program, &args, &env);
    Ok(LaunchPlan {
        seat: address,
        runtime: runtime.to_string(),
        policy: policy_label(policy).to_string(),
        yolo,
        program,
        args,
        env,
        shell_command,
        startup_prompt,
    })
}

/// Program, arguments (without the prompt), and environment for one harness
/// session. `FACTORY_CLAUDE_BIN` / `FACTORY_CODEX_BIN` replace the program
/// (tests use fake harnesses).
pub fn harness(
    runtime: &str,
    model: Option<&str>,
    effort: Option<&str>,
    yolo: bool,
    address: &str,
    instance: &str,
) -> Result<Harness> {
    let model = model.map(str::trim).filter(|value| !value.is_empty());
    let effort = effort.map(str::trim).filter(|value| !value.is_empty());
    let mut env: Vec<(String, String)> = Vec::new();
    let mut args = Vec::new();
    let program = match runtime {
        "claude-code" => {
            if let Some(model) = model {
                args.push("--model".to_string());
                args.push(model.to_string());
            }
            if let Some(effort) = effort {
                args.push("--effort".to_string());
                args.push(effort.to_string());
            }
            args.extend(claude_posture_args(yolo));
            env.push((
                "CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN".to_string(),
                "1".to_string(),
            ));
            std::env::var("FACTORY_CLAUDE_BIN").unwrap_or_else(|_| "claude".to_string())
        }
        "codex" => {
            if let Some(model) = model {
                args.push("-m".to_string());
                args.push(model.to_string());
            }
            if let Some(effort) = effort {
                args.push("-c".to_string());
                args.push(format!("model_reasoning_effort={effort}"));
            }
            args.extend(codex_posture_args(yolo).into_iter().map(str::to_string));
            std::env::var("FACTORY_CODEX_BIN").unwrap_or_else(|_| "codex".to_string())
        }
        other => bail!("unsupported runtime '{other}'"),
    };
    // The startup packet's first action is `factory whoami`; queue defaults and
    // events also read these. Without them a seat cannot name itself, and with
    // several instances every instance-scoped command is ambiguous.
    env.push(("FACTORY_SEAT".to_string(), address.to_string()));
    env.push(("FACTORY_INSTANCE".to_string(), instance.to_string()));
    // Seats call `factory` from their terminal. Keep the binary that launched
    // them first on PATH, even when it was run from target/debug or a custom path.
    ensure_factory_binary_on_path(&mut env);
    Ok((program, args, env))
}

/// Program, arguments, and environment of one harness launch.
pub type Harness = (String, Vec<String>, Vec<(String, String)>);

/// What the dispatcher needs to start a per-run session for a seat. Stored
/// on the seat at `up`, so dispatch does not re-resolve the spec.
#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct RunTemplate {
    pub runtime: String,
    pub yolo: bool,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub retry_model: Option<String>,
    #[serde(default)]
    pub retry_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<Fallback>,
    pub capacity: u32,
}

pub fn run_template(seat: &ResolvedSeat) -> Result<RunTemplate> {
    let policy = LaunchPolicy::parse(seat.member.policy.as_deref())?;
    let env = std::env::var("FACTORY_YOLO").ok();
    Ok(RunTemplate {
        runtime: seat.runtime.clone(),
        yolo: yolo_enabled_with(env.as_deref(), policy),
        model: seat.member.model.clone(),
        effort: seat.member.effort.clone(),
        retry_model: seat.member.retry_model.clone(),
        retry_effort: seat.member.retry_effort.clone(),
        fallback: seat.member.fallback.clone().map(|fallback| Fallback {
            runtime: normalize_runtime(&fallback.runtime),
            ..fallback
        }),
        capacity: seat.member.capacity.unwrap_or(1).max(1),
    })
}

/// The prompt a run's session starts with. `limits` finds a Codex session by
/// it, so the words must be the same for the launch and later.
pub(crate) fn run_prompt(run: &Run, instance: &str, packet: &str, startup: &str) -> String {
    let (address, item) = (&run.seat, &run.item);
    format!(
        "You are {address}, run {} of factory {instance}. Read {startup} for your seat's guidance and skills. Queue item {item} is already claimed for you. Read the task packet {packet} and do exactly that item. Do not claim other work. Run `factory heartbeat` during long work. When the item is complete, blocked, or handed off, stop: this session ends with the run. Never wait at a prompt.",
        run.id
    )
}

/// Where a run finds its task. An item without a packet file carries it in the
/// item itself.
pub(crate) fn packet_of(item: &crate::queue::QueueItem) -> String {
    item.body_file
        .clone()
        .unwrap_or_else(|| format!("printed by `factory queue show {}`", item.id))
}

/// The shell command for one run: the harness, model, and effort on its
/// record, with `FACTORY_RUN` set and a prompt naming the claimed item and its
/// packet.
pub fn run_command(
    run: &Run,
    yolo: bool,
    instance: &str,
    packet: &str,
    startup: &str,
) -> Result<String> {
    let Some(runtime) = run.runtime.as_deref() else {
        bail!("no harness is on record for run {}", run.id);
    };
    let address = &run.seat;
    let (program, mut args, mut env) = harness(
        runtime,
        run.model.as_deref(),
        run.effort.as_deref(),
        yolo,
        address,
        instance,
    )?;
    env.push(("FACTORY_RUN".to_string(), run.id.clone()));
    env.push((
        "FACTORY_RUN_SESSION".to_string(),
        run.session.clone().unwrap_or_default(),
    ));
    if let Some(id) = run
        .agent_session
        .as_ref()
        .filter(|_| runtime == "claude-code")
    {
        args.extend(["--session-id".to_string(), id.clone()]);
    }
    args.push(run_prompt(run, instance, packet, startup));
    Ok(build_shell_command(&program, &args, &env))
}

pub fn build_launch_plan(
    seat: &ResolvedSeat,
    instance: &str,
    startup_path: &str,
) -> Result<LaunchPlan> {
    let env = std::env::var("FACTORY_YOLO").ok();
    build_launch_plan_with_env(seat, instance, startup_path, env.as_deref())
}

pub fn build_shell_command(program: &str, args: &[String], env: &[(String, String)]) -> String {
    let mut parts = Vec::new();
    for (key, value) in env {
        parts.push(format!("{}={}", key, shell_quote(value)));
    }
    parts.push(shell_quote(program));
    for arg in args {
        parts.push(shell_quote(arg));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specs::{load_factory_spec, resolve_all_seats};
    use crate::state::FactoryPaths;

    fn seats() -> Vec<ResolvedSeat> {
        let home = std::env::temp_dir().join(format!(
            "sdlc-factory-agent-{}-{}",
            std::process::id(),
            crate::util::now_iso().replace(':', "-")
        ));
        let paths = FactoryPaths::with_home(home);
        let factory = load_factory_spec(None, &paths).unwrap();
        resolve_all_seats(&factory, &paths).unwrap()
    }

    #[test]
    fn yolo_is_default_for_claude_and_codex() {
        let seats = seats();
        let build = seats.iter().find(|seat| seat.member.id == "build").unwrap();
        let plan = build_launch_plan_with_env(build, "sdlc-factory", "startup.md", None).unwrap();
        assert!(plan.yolo);
        assert_eq!(plan.runtime, "claude-code");
        let claude_flags = flags(&plan);
        assert_eq!(
            claude_flags.first().map(String::as_str),
            Some("--dangerously-skip-permissions")
        );
        assert!(claude_flags.contains(&"--settings".to_string()));
        assert!(!claude_flags.contains(&"--permission-mode".to_string()));
        assert!(plan
            .args
            .iter()
            .any(|arg| arg.contains("skipDangerousModePermissionPrompt")));
        assert_eq!(plan.args.last(), Some(&plan.startup_prompt));
        assert!(plan.startup_prompt.contains("startup.md"));
        assert!(plan
            .shell_command
            .contains("CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1"));

        let review = seats
            .iter()
            .find(|seat| seat.member.id == "review")
            .unwrap();
        let plan = build_launch_plan_with_env(review, "sdlc-factory", "startup.md", None).unwrap();
        assert!(plan.yolo);
        assert_eq!(plan.runtime, "codex");
        assert_eq!(flags(&plan), ["--dangerously-bypass-approvals-and-sandbox"]);
        assert_eq!(plan.args.last(), Some(&plan.startup_prompt));
        let old_brand = ["open", "rig"].concat();
        assert!(!plan.startup_prompt.contains(&old_brand));
    }

    fn flags(plan: &LaunchPlan) -> &[String] {
        &plan.args[..plan.args.len().saturating_sub(1)]
    }

    #[test]
    fn env_zero_turns_yolo_off_and_locked_policy_keeps_floor() {
        let seats = seats();
        let review = seats
            .iter()
            .find(|seat| seat.member.id == "review")
            .unwrap();
        let off =
            build_launch_plan_with_env(review, "sdlc-factory", "startup.md", Some("0")).unwrap();
        assert!(!off.yolo);
        assert_eq!(flags(&off), ["-s", "workspace-write", "-a", "never"]);
        assert_eq!(off.args.last(), Some(&off.startup_prompt));

        let mut locked = review.clone();
        locked.member.policy = Some("locked".to_string());
        let plan =
            build_launch_plan_with_env(&locked, "sdlc-factory", "startup.md", Some("1")).unwrap();
        assert!(!plan.yolo);
        assert_eq!(flags(&plan), ["-s", "workspace-write", "-a", "never"]);
        assert_eq!(plan.args.last(), Some(&plan.startup_prompt));

        let mut bypass = review.clone();
        bypass.member.policy = Some("full-bypass".to_string());
        let plan =
            build_launch_plan_with_env(&bypass, "sdlc-factory", "startup.md", Some("0")).unwrap();
        assert!(plan.yolo);
        assert_eq!(flags(&plan), ["--dangerously-bypass-approvals-and-sandbox"]);

        let mut build = seats
            .iter()
            .find(|seat| seat.member.id == "build")
            .unwrap()
            .clone();
        build.member.policy = Some("locked".to_string());
        let plan =
            build_launch_plan_with_env(&build, "sdlc-factory", "startup.md", Some("1")).unwrap();
        assert_eq!(flags(&plan)[..2], ["--permission-mode", "dontAsk"]);
        assert!(!plan
            .args
            .iter()
            .any(|arg| arg.contains("skipDangerousModePermissionPrompt")));
        assert!(!plan
            .args
            .contains(&"--dangerously-skip-permissions".to_string()));
        assert_eq!(plan.args.last(), Some(&plan.startup_prompt));
    }

    #[test]
    fn launch_names_the_seat_and_instance() {
        let seats = seats();
        let review = seats
            .iter()
            .find(|seat| seat.member.id == "review")
            .unwrap();
        let plan = build_launch_plan_with_env(review, "sdlc-factory", "startup.md", None).unwrap();
        let value = |key: &str| {
            plan.env
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(
            value("FACTORY_SEAT").as_deref(),
            Some("assurance-review@sdlc-factory")
        );
        assert_eq!(value("FACTORY_INSTANCE").as_deref(), Some("sdlc-factory"));
        assert!(plan
            .shell_command
            .contains("FACTORY_SEAT=assurance-review@sdlc-factory"));
    }

    #[test]
    fn launch_puts_running_factory_directory_on_path() {
        let seats = seats();
        let build = seats.iter().find(|seat| seat.member.id == "build").unwrap();
        let plan = build_launch_plan_with_env(build, "sdlc-factory", "startup.md", None).unwrap();
        let executable = std::env::current_exe().unwrap();
        let directory = executable.parent().unwrap();
        let effective_path = plan
            .env
            .iter()
            .rev()
            .find(|(key, _)| key == "PATH")
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| std::env::var("PATH").unwrap_or_default());
        assert_eq!(
            effective_path.split(':').next().map(Path::new),
            Some(directory)
        );
        assert_eq!(
            effective_path
                .split(':')
                .filter(|entry| Path::new(entry) == directory)
                .count(),
            1
        );
    }

    #[test]
    fn optional_model_is_passed_when_set() {
        let seats = seats();
        let mut build = seats
            .iter()
            .find(|seat| seat.member.id == "build")
            .unwrap()
            .clone();
        build.member.model = Some("model-x".to_string());
        let plan = build_launch_plan_with_env(&build, "sdlc-factory", "startup.md", None).unwrap();
        let model_pos = plan.args.iter().position(|arg| arg == "--model").unwrap();
        assert_eq!(plan.args[model_pos + 1], "model-x");
        assert!(plan
            .args
            .contains(&"--dangerously-skip-permissions".to_string()));
    }

    #[test]
    fn a_run_command_names_its_run_and_uses_what_is_on_its_record() {
        let run = Run {
            id: "q-0001-r1".to_string(),
            item: "q-0001".to_string(),
            seat: "delivery-build@demo".to_string(),
            session: Some("s1".to_string()),
            runtime: Some("claude-code".to_string()),
            model: Some("small".to_string()),
            effort: Some("medium".to_string()),
            ..Run::default()
        };
        let command =
            |run: &Run| run_command(run, true, "demo", "/p/t-1-build.md", "startup.md").unwrap();
        let first = command(&run);
        assert!(first.contains("FACTORY_RUN=q-0001-r1"));
        assert!(first.contains("FACTORY_SEAT=delivery-build@demo"));
        assert!(first.contains("--model small") && first.contains("--effort medium"));
        assert!(first.contains("/p/t-1-build.md"));
        // The prompt names no harness: the same words serve either one.
        let codex = command(&Run {
            runtime: Some("codex".to_string()),
            effort: Some("high".to_string()),
            ..run.clone()
        });
        assert!(codex.contains("model_reasoning_effort=high"), "{codex}");
        let prompt = |command: &str| command[command.find("You are").unwrap()..].to_string();
        assert_eq!(prompt(&first), prompt(&codex));
        // Nothing on record: nothing to start.
        let unknown = Run {
            runtime: None,
            ..run
        };
        assert!(run_command(&unknown, true, "demo", "p", "s").is_err());
    }
}
