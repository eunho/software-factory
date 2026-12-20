use crate::specs::ResolvedSeat;
use crate::util::shell_quote;
use crate::yolo::{claude_posture_args, codex_posture_args, yolo_enabled_with, LaunchPolicy};
use anyhow::{bail, Result};
use serde::Serialize;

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

pub fn build_launch_plan_with_env(
    seat: &ResolvedSeat,
    instance: &str,
    startup_path: &str,
    yolo_env: Option<&str>,
) -> Result<LaunchPlan> {
    let policy = LaunchPolicy::parse(seat.member.policy.as_deref())?;
    let yolo = yolo_enabled_with(yolo_env, policy);
    let runtime = seat.runtime.as_str();
    let mut env: Vec<(String, String)> = Vec::new();
    let (program, args): (String, Vec<String>) = match runtime {
        "claude-code" => {
            let mut args = Vec::new();
            if let Some(model) = seat
                .member
                .model
                .as_ref()
                .filter(|value| !value.trim().is_empty())
            {
                args.push("--model".to_string());
                args.push(model.trim().to_string());
            }
            args.extend(claude_posture_args(yolo).into_iter().map(str::to_string));
            env.push((
                "CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN".to_string(),
                "1".to_string(),
            ));
            ("claude".to_string(), args)
        }
        "codex" => {
            let mut args = Vec::new();
            if let Some(model) = seat
                .member
                .model
                .as_ref()
                .filter(|value| !value.trim().is_empty())
            {
                args.push("-m".to_string());
                args.push(model.trim().to_string());
            }
            args.extend(codex_posture_args(yolo).into_iter().map(str::to_string));
            ("codex".to_string(), args)
        }
        other => bail!(
            "seat '{}' has unsupported runtime '{other}'",
            seat.local_address()
        ),
    };

    let address = seat.address(instance);
    let startup_prompt = format!(
        "You are {address}, the {} seat of factory {instance}. Read {startup_path} and follow it before any work. Use the `factory` CLI to read your queue, claim work, and hand off. Never wait at a prompt.",
        seat.member.id
    );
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
        assert!(plan
            .args
            .contains(&"--dangerously-skip-permissions".to_string()));
        assert!(!plan.args.contains(&"--permission-mode".to_string()));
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
        assert_eq!(
            plan.args,
            vec!["-s".to_string(), "danger-full-access".to_string()]
        );
        let old_brand = ["open", "rig"].concat();
        assert!(!plan.startup_prompt.contains(&old_brand));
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
        assert_eq!(
            off.args,
            vec!["-s".to_string(), "workspace-write".to_string()]
        );

        let mut locked = review.clone();
        locked.member.policy = Some("locked".to_string());
        let plan =
            build_launch_plan_with_env(&locked, "sdlc-factory", "startup.md", Some("1")).unwrap();
        assert!(!plan.yolo);
        assert_eq!(
            plan.args,
            vec!["-s".to_string(), "workspace-write".to_string()]
        );

        let mut bypass = review.clone();
        bypass.member.policy = Some("full-bypass".to_string());
        let plan =
            build_launch_plan_with_env(&bypass, "sdlc-factory", "startup.md", Some("0")).unwrap();
        assert!(plan.yolo);
        assert_eq!(
            plan.args,
            vec!["-s".to_string(), "danger-full-access".to_string()]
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
}
