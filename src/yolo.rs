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

pub fn claude_posture_args(yolo: bool) -> Vec<&'static str> {
    if yolo {
        vec!["--dangerously-skip-permissions"]
    } else {
        vec!["--permission-mode", "acceptEdits"]
    }
}

pub fn codex_posture_args(yolo: bool) -> Vec<&'static str> {
    if yolo {
        vec!["-s", "danger-full-access"]
    } else {
        vec!["-s", "workspace-write"]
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
            vec!["--dangerously-skip-permissions"]
        );
        assert_eq!(
            claude_posture_args(false),
            vec!["--permission-mode", "acceptEdits"]
        );
        assert_eq!(codex_posture_args(true), vec!["-s", "danger-full-access"]);
        assert_eq!(codex_posture_args(false), vec!["-s", "workspace-write"]);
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
