//! Launch posture. YOLO mode is ON by default so no agent waits at a prompt.
//! `FACTORY_YOLO=0` (or false/no/off) turns it off for seats that use the
//! default policy. A seat policy still wins in both directions.

use anyhow::{bail, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchPolicy {
    Default,
    Locked,
    FullBypass,
}

impl LaunchPolicy {
    pub fn parse(value: Option<&str>) -> Result<Self> {
        match value.map(|item| item.trim().to_ascii_lowercase()) {
            None => Ok(Self::Default),
            Some(value) if value.is_empty() || value == "default" => Ok(Self::Default),
            Some(value) if value == "locked" || value == "floor" => Ok(Self::Locked),
            Some(value)
                if value == "full-bypass" || value == "full_bypass" || value == "bypass" =>
            {
                Ok(Self::FullBypass)
            }
            Some(other) => {
                bail!("unknown launch policy '{other}' (use default, locked, or full-bypass)")
            }
        }
    }
}

pub fn env_yolo_flag(value: Option<&str>) -> bool {
    match value.map(|item| item.trim().to_ascii_lowercase()) {
        None => true,
        Some(value) if value.is_empty() => true,
        Some(value) => !matches!(value.as_str(), "0" | "false" | "no" | "off"),
    }
}

pub fn yolo_enabled_with(env: Option<&str>, policy: LaunchPolicy) -> bool {
    match policy {
        LaunchPolicy::Locked => false,
        LaunchPolicy::FullBypass => true,
        LaunchPolicy::Default => env_yolo_flag(env),
    }
}

pub fn yolo_enabled() -> bool {
    let env = std::env::var("FACTORY_YOLO").ok();
    yolo_enabled_with(env.as_deref(), LaunchPolicy::Default)
}

/// What a Claude Code seat on the non-bypass floor may do without asking.
/// `dontAsk` denies everything else instead of prompting, so the seat keeps
/// working: file reads and edits, the `factory` CLI (queue, advance, gate), and
/// git for the ticket branch.
pub const CLAUDE_FLOOR_ALLOW: [&str; 4] = ["Read", "Edit", "Bash(factory *)", "Bash(git *)"];

/// Claude Code launch posture. Neither posture waits on a prompt: YOLO
/// bypasses permissions (and skips the one-time bypass warning on a fresh
/// profile); the floor uses `dontAsk` with a short allow list.
pub fn claude_posture_args(yolo: bool) -> Vec<String> {
    if yolo {
        vec![
            "--dangerously-skip-permissions".to_string(),
            "--settings".to_string(),
            r#"{"skipDangerousModePermissionPrompt":true}"#.to_string(),
        ]
    } else {
        let settings = serde_json::json!({ "permissions": { "allow": CLAUDE_FLOOR_ALLOW } });
        vec![
            "--permission-mode".to_string(),
            "dontAsk".to_string(),
            "--settings".to_string(),
            settings.to_string(),
        ]
    }
}

/// Codex asks for approval by default even with a full-access sandbox, so both
/// postures set the approval policy: YOLO skips approvals and the sandbox, and
/// the floor keeps the workspace sandbox but returns failures to the model
/// (`-a never`) instead of waiting on a prompt.
pub fn codex_posture_args(yolo: bool) -> Vec<&'static str> {
    if yolo {
        vec!["--dangerously-bypass-approvals-and-sandbox"]
    } else {
        vec!["-s", "workspace-write", "-a", "never"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yolo_is_on_by_default() {
        assert!(yolo_enabled_with(None, LaunchPolicy::Default));
        assert!(yolo_enabled_with(Some("1"), LaunchPolicy::Default));
        assert!(yolo_enabled_with(Some("true"), LaunchPolicy::Default));
        assert!(!yolo_enabled_with(Some("0"), LaunchPolicy::Default));
        assert!(!yolo_enabled_with(Some("false"), LaunchPolicy::Default));
        assert!(!yolo_enabled_with(Some("no"), LaunchPolicy::Default));
        assert!(!yolo_enabled_with(Some("off"), LaunchPolicy::Default));
    }

    #[test]
    fn seat_policy_wins_in_both_directions() {
        assert!(!yolo_enabled_with(Some("1"), LaunchPolicy::Locked));
        assert!(yolo_enabled_with(Some("0"), LaunchPolicy::FullBypass));
    }

    #[test]
    fn posture_flags_match_the_harness() {
        assert_eq!(
            claude_posture_args(true),
            vec![
                "--dangerously-skip-permissions",
                "--settings",
                r#"{"skipDangerousModePermissionPrompt":true}"#
            ]
        );
        let floor = claude_posture_args(false);
        assert_eq!(floor[..3], ["--permission-mode", "dontAsk", "--settings"]);
        let settings: serde_json::Value = serde_json::from_str(&floor[3]).unwrap();
        assert_eq!(
            settings["permissions"]["allow"],
            serde_json::json!(["Read", "Edit", "Bash(factory *)", "Bash(git *)"])
        );
        assert_eq!(
            codex_posture_args(true),
            vec!["--dangerously-bypass-approvals-and-sandbox"]
        );
        assert_eq!(
            codex_posture_args(false),
            vec!["-s", "workspace-write", "-a", "never"]
        );
    }

    #[test]
    fn policies_parse() {
        assert_eq!(LaunchPolicy::parse(None).unwrap(), LaunchPolicy::Default);
        assert_eq!(
            LaunchPolicy::parse(Some("locked")).unwrap(),
            LaunchPolicy::Locked
        );
        assert_eq!(
            LaunchPolicy::parse(Some("full-bypass")).unwrap(),
            LaunchPolicy::FullBypass
        );
        assert!(LaunchPolicy::parse(Some("whatever")).is_err());
    }
}
