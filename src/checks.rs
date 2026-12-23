use crate::skills::{self, InstallReport};
use crate::specs::{list_agent_specs, list_factory_specs, load_factory_spec, validate_factory};
use crate::state::FactoryPaths;
use anyhow::Result;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct CheckItem {
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckReport {
    pub ok: bool,
    pub command: String,
    pub items: Vec<CheckItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skills: Option<InstallReport>,
}

impl CheckReport {
    fn new(command: &str) -> Self {
        Self {
            ok: true,
            command: command.to_string(),
            items: Vec::new(),
            skills: None,
        }
    }

    fn push(&mut self, name: &str, status: &str, detail: impl Into<String>) {
        if status == "fail" {
            self.ok = false;
        }
        self.items.push(CheckItem {
            name: name.to_string(),
            status: status.to_string(),
            detail: detail.into(),
        });
    }
}

fn tool_version(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() && output.stdout.is_empty() && output.stderr.is_empty() {
        return None;
    }
    let text = if !output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stdout)
    } else {
        String::from_utf8_lossy(&output.stderr)
    };
    let first = text.lines().next().unwrap_or("").trim().to_string();
    if first.is_empty() {
        Some("installed".to_string())
    } else {
        Some(first)
    }
}

/// YOLO seats and the factory gate run with the factory user's authority
/// unless `isolation.wrapper` puts them behind a separate user, container,
/// or sandbox.
fn check_isolation(paths: &FactoryPaths, report: &mut CheckReport) {
    let wrapper = paths
        .load_config()
        .map(|config| config.isolation.wrapper)
        .unwrap_or_default();
    if !wrapper.is_empty() {
        report.push(
            "isolation",
            "ok",
            format!(
                "seats, runs, and the gate run under `{}`",
                wrapper.join(" ")
            ),
        );
    } else if crate::yolo::yolo_enabled() {
        report.push(
            "isolation",
            "warn",
            format!(
                "YOLO is on and no isolation.wrapper is set in {}: agents and the gate run with your user's full authority",
                paths.config_file().display()
            ),
        );
    } else {
        report.push("isolation", "ok", "YOLO is off; no wrapper set");
    }
}

fn check_tools(report: &mut CheckReport) {
    match tool_version("git", &["--version"]) {
        Some(version) => report.push("git", "ok", version),
        None => report.push("git", "fail", "git is required but was not found on PATH"),
    }
    match tool_version("tmux", &["-V"]) {
        Some(version) => report.push("tmux", "ok", version),
        None => report.push(
            "tmux",
            "warn",
            "tmux was not found; seats need tmux (install with `brew install tmux` or your package manager)",
        ),
    }
    match tool_version("claude", &["--version"]) {
        Some(version) => report.push("claude", "ok", version),
        None => report.push(
            "claude",
            "warn",
            "Claude Code (`claude`) was not found; install it or change seat runtimes to codex",
        ),
    }
    match tool_version("codex", &["--version"]) {
        Some(version) => report.push("codex", "ok", version),
        None => report.push(
            "codex",
            "warn",
            "Codex (`codex`) was not found; install it or change verify/review runtimes",
        ),
    }
    match tool_version("gh", &["--version"]) {
        Some(version) => report.push("gh", "ok", version),
        None => report.push(
            "gh",
            "warn",
            "GitHub CLI (`gh`) was not found; only needed for GitHub trackers",
        ),
    }
}

fn check_home(paths: &FactoryPaths, report: &mut CheckReport, dry_run: bool) {
    check_home_with(paths, report, dry_run, false)
}

/// `read_only`: inspect the home without creating anything (`doctor`).
fn check_home_with(paths: &FactoryPaths, report: &mut CheckReport, dry_run: bool, read_only: bool) {
    if dry_run {
        report.push(
            "home",
            "ok",
            format!("would create {}", paths.home.display()),
        );
        return;
    }
    if read_only {
        if paths.home.is_dir() {
            report.push("home", "ok", format!("{} exists", paths.home.display()));
        } else {
            report.push(
                "home",
                "warn",
                format!(
                    "{} does not exist yet; run `factory setup`",
                    paths.home.display()
                ),
            );
        }
    } else {
        match paths.ensure_dirs() {
            Ok(()) => report.push(
                "home",
                "ok",
                format!("{} is writable", paths.home.display()),
            ),
            Err(error) => report.push("home", "fail", format!("cannot use home: {error}")),
        }
    }
    if paths.config_file().exists() {
        match paths.load_config() {
            Ok(_) => report.push(
                "config",
                "ok",
                format!("{} parses", paths.config_file().display()),
            ),
            Err(error) => report.push("config", "fail", format!("config is invalid: {error}")),
        }
    } else {
        report.push(
            "config",
            "ok",
            "no user config yet; defaults apply (loopback hub on port 4790)",
        );
    }
}

fn check_bundled_specs(paths: &FactoryPaths, report: &mut CheckReport) {
    match skills::validate_bundled_skills() {
        Ok(errors) if errors.is_empty() => {
            let count = skills::bundled_skills().map(|list| list.len()).unwrap_or(0);
            report.push(
                "skills",
                "ok",
                format!("{count} bundled skills have valid metadata"),
            );
        }
        Ok(errors) => report.push("skills", "fail", errors.join("; ")),
        Err(error) => report.push(
            "skills",
            "fail",
            format!("cannot load bundled skills: {error}"),
        ),
    }
    match load_factory_spec(None, paths) {
        Ok(factory) => {
            let errors = validate_factory(&factory, paths);
            if errors.is_empty() {
                report.push(
                    "starter factory",
                    "ok",
                    format!(
                        "{} is valid ({} seats)",
                        factory.spec.name,
                        factory
                            .spec
                            .pods
                            .iter()
                            .map(|pod| pod.members.len())
                            .sum::<usize>()
                    ),
                );
            } else {
                report.push("starter factory", "fail", errors.join("; "));
            }
        }
        Err(error) => report.push("starter factory", "fail", error.to_string()),
    }
    match (list_factory_specs(paths), list_agent_specs(paths)) {
        (Ok(factories), Ok(agents)) => report.push(
            "spec library",
            "ok",
            format!("{} factories, {} agents", factories.len(), agents.len()),
        ),
        (Err(error), _) | (_, Err(error)) => report.push(
            "spec library",
            "warn",
            format!("cannot list specs: {error}"),
        ),
    }
}

fn check_skills_installed(paths: &FactoryPaths, report: &mut CheckReport) {
    match skills::installation_current(paths) {
        Ok(true) => report.push(
            "skill install",
            "ok",
            "bundled skills are installed for Claude Code and Codex",
        ),
        Ok(false) => report.push(
            "skill install",
            "warn",
            "bundled skills are not installed yet; run `factory skills install`",
        ),
        Err(error) => report.push("skill install", "warn", error.to_string()),
    }
}

pub fn setup(paths: &FactoryPaths, dry_run: bool) -> Result<CheckReport> {
    let mut report = CheckReport::new("setup");
    check_home(paths, &mut report, dry_run);
    check_bundled_specs(paths, &mut report);
    if dry_run {
        let targets = skills::skill_targets(paths)?;
        report.push(
            "skill install",
            "ok",
            format!(
                "would install bundled skills into {}",
                targets
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
        report.skills = None;
        check_tools(&mut report);
        return Ok(report);
    }
    match skills::ensure_installed(paths, false) {
        Ok(install) => {
            let detail = if install.already_current {
                format!("{} bundled skills already installed", install.total)
            } else {
                format!(
                    "installed {} bundled skills (version {}); skipped {} unmanaged conflicts",
                    install.installed.len(),
                    install.version,
                    install.skipped.len()
                )
            };
            report.push("skill install", "ok", detail);
            report.skills = Some(install);
        }
        Err(error) => report.push(
            "skill install",
            "fail",
            format!("skill install failed: {error}"),
        ),
    }
    check_tools(&mut report);
    Ok(report)
}

pub fn doctor(paths: &FactoryPaths, strict: bool) -> Result<CheckReport> {
    // Doctor only reads: it creates no directories and installs no skills.
    let mut report = CheckReport::new("doctor");
    check_home_with(paths, &mut report, false, true);
    check_bundled_specs(paths, &mut report);
    check_skills_installed(paths, &mut report);
    check_tools(&mut report);
    check_isolation(paths, &mut report);
    let has_warning = report.items.iter().any(|item| item.status == "warn");
    if strict && has_warning {
        report.ok = false;
    }
    Ok(report)
}

pub fn print_report(report: &CheckReport) -> String {
    let mut out = String::new();
    for item in &report.items {
        let marker = match item.status.as_str() {
            "ok" => "ok  ",
            "warn" => "warn",
            _ => "FAIL",
        };
        out.push_str(&format!("[{marker}] {:<18} {}\n", item.name, item.detail));
    }
    out.push_str(if report.ok {
        "\nstatus: ok\n"
    } else {
        "\nstatus: failed\n"
    });
    out
}

pub fn is_writable_dir(path: &Path) -> bool {
    if let Ok(meta) = fs::metadata(path) {
        if meta.is_dir() {
            return true;
        }
    }
    false
}
