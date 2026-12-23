use crate::state::FactoryPaths;
use crate::util::{home_dir, write_json, write_text};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The bundle's release number; installs are keyed by `bundle_version`.
pub const BUNDLE_RELEASE: &str = "0.1.0";

/// The release plus a digest of every bundled skill file, so any change to
/// the bundled skills reaches existing installs (person-edited copies are
/// still kept).
pub fn bundle_version() -> &'static str {
    static VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    VERSION.get_or_init(|| {
        let mut all = String::new();
        for file in bundled_files()
            .iter()
            .filter(|file| file.path.starts_with("skills/"))
        {
            all.push_str(file.path);
            all.push('\0');
            all.push_str(file.content);
            all.push('\0');
        }
        format!("{BUNDLE_RELEASE}+{}", crate::util::hash_str(&all))
    })
}

#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub dir: String,
    pub description: String,
    pub files: Vec<(String, String)>,
}

impl Skill {
    pub fn skill_md(&self) -> Option<&str> {
        self.files
            .iter()
            .find(|(path, _)| path == "SKILL.md")
            .map(|(_, content)| content.as_str())
    }

    pub fn file(&self, relative: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|(path, _)| path == relative)
            .map(|(_, content)| content.as_str())
    }
}

fn bundled_files() -> &'static [crate::bundled::BundledFile] {
    crate::bundled::BUNDLED_FILES
}

pub fn parse_frontmatter(content: &str) -> Result<(String, String)> {
    let normalized = content.replace("\r\n", "\n");
    let mut lines = normalized.lines();
    if lines.next().map(str::trim) != Some("---") {
        bail!("SKILL.md has no YAML frontmatter");
    }
    let mut yaml = String::new();
    let mut closed = false;
    for line in lines.by_ref() {
        if line.trim() == "---" {
            closed = true;
            break;
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    if !closed {
        bail!("SKILL.md frontmatter is not closed");
    }
    let value: serde_yaml::Value = serde_yaml::from_str(&yaml).context("parse frontmatter YAML")?;
    let name = value
        .get("name")
        .and_then(|item| item.as_str())
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .ok_or_else(|| anyhow!("frontmatter is missing a non-empty name"))?;
    let description = value
        .get("description")
        .and_then(|item| item.as_str())
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .ok_or_else(|| anyhow!("frontmatter is missing a non-empty description"))?;
    Ok((name.to_string(), description.to_string()))
}

pub fn bundled_skills() -> Result<Vec<Skill>> {
    let mut groups: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for file in bundled_files() {
        let Some(rest) = file.path.strip_prefix("skills/") else {
            continue;
        };
        let Some((dir, inner)) = rest.split_once('/') else {
            continue;
        };
        groups
            .entry(dir.to_string())
            .or_default()
            .push((inner.to_string(), file.content.to_string()));
    }
    let mut skills = Vec::new();
    for (dir, mut files) in groups {
        files.sort_by(|left, right| left.0.cmp(&right.0));
        let Some((_, skill_md)) = files.iter().find(|(path, _)| path == "SKILL.md") else {
            continue;
        };
        let (name, description) =
            parse_frontmatter(skill_md).with_context(|| format!("skill directory '{dir}'"))?;
        if name != dir {
            bail!("skill '{dir}' declares name '{name}'");
        }
        skills.push(Skill {
            name,
            dir,
            description,
            files,
        });
    }
    Ok(skills)
}

pub fn validate_bundled_skills() -> Result<Vec<String>> {
    let skills = bundled_skills()?;
    let mut errors = Vec::new();
    let mut names = BTreeSet::new();
    for skill in &skills {
        if !names.insert(skill.name.clone()) {
            errors.push(format!("duplicate skill name '{}'", skill.name));
        }
        if skill.skill_md().is_none() {
            errors.push(format!("skill '{}' has no SKILL.md", skill.name));
        }
        for (relative, _) in &skill.files {
            if relative.contains("..") || Path::new(relative).is_absolute() {
                errors.push(format!(
                    "skill '{}' has unsafe path '{}'",
                    skill.name, relative
                ));
            }
        }
    }
    let names: BTreeSet<_> = skills.iter().map(|skill| skill.name.clone()).collect();
    if let Some(index) = skills.iter().find(|skill| skill.name == "factory-skills") {
        let body = index.skill_md().unwrap_or_default();
        for line in body.lines() {
            // The index names skills either as **name** bullets or in backtick runs.
            for part in line.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')) {
                if part.starts_with("factory-") || part == "factory-skills" {
                    if part != "factory-skills" && !names.contains(part) {
                        errors.push(format!("factory-skills index names missing skill '{part}'"));
                    }
                }
            }
        }
    }
    Ok(errors)
}

pub fn find_skill(reference: &str) -> Result<Skill> {
    let skills = bundled_skills()?;
    let wanted = reference
        .trim()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(reference);
    skills
        .into_iter()
        .find(|skill| skill.name == wanted)
        .ok_or_else(|| {
            let names: Vec<_> = bundled_skills()
                .unwrap_or_default()
                .into_iter()
                .map(|skill| skill.name)
                .collect();
            anyhow!(
                "unknown skill '{reference}'; available: {}",
                names.join(", ")
            )
        })
}

pub fn skill_names() -> Result<Vec<String>> {
    Ok(bundled_skills()?
        .into_iter()
        .map(|skill| skill.name)
        .collect())
}

pub fn skill_exists(name: &str) -> bool {
    find_skill(name).is_ok()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallReport {
    pub version: String,
    pub already_current: bool,
    pub total: usize,
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
    pub targets: Vec<String>,
    pub canonical: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TargetManifest {
    version: String,
    installed: Vec<String>,
    skipped: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SkillMarker {
    version: String,
    /// The files the factory wrote, with a hash of each. An update replaces
    /// a managed folder only when every listed file is unchanged and no other
    /// file was added; otherwise the person edited it and it is kept (until
    /// `--force`). Older markers have no inventory and are replaced.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    files: std::collections::BTreeMap<String, String>,
}

/// Every file under `dir` except the marker, as relative paths.
fn files_under(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(path);
            } else if let Ok(relative) = path.strip_prefix(dir) {
                let relative = relative.to_string_lossy().replace('\\', "/");
                if relative != ".factory-managed" {
                    out.push(relative);
                }
            }
        }
    }
    out.sort();
    out
}

/// True when a managed folder still holds exactly what the factory wrote.
fn managed_unchanged(dest: &Path, marker: &SkillMarker) -> bool {
    if marker.files.is_empty() {
        return true;
    }
    let present = files_under(dest);
    present.len() == marker.files.len()
        && marker.files.iter().all(|(relative, hash)| {
            fs::read_to_string(dest.join(relative))
                .is_ok_and(|text| &crate::util::hash_str(&text) == hash)
        })
}

pub fn skill_targets(paths: &FactoryPaths) -> Result<Vec<PathBuf>> {
    let home = home_dir()?;
    let claude = std::env::var_os("FACTORY_CLAUDE_SKILLS_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".claude").join("skills"));
    let agents = std::env::var_os("FACTORY_AGENTS_SKILLS_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".agents").join("skills"));
    let canonical = paths.skills_dir();
    let mut targets = Vec::new();
    for target in [canonical, claude, agents] {
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
    Ok(targets)
}

fn manifest_current(target: &Path, wanted: usize) -> bool {
    let path = target.join(".factory-skills.json");
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(manifest) = serde_json::from_str::<TargetManifest>(&text) else {
        return false;
    };
    manifest.version == bundle_version()
        && manifest.installed.len() + manifest.skipped.len() == wanted
}

pub fn installation_current(paths: &FactoryPaths) -> Result<bool> {
    let skills = bundled_skills()?;
    for target in skill_targets(paths)? {
        if !manifest_current(&target, skills.len()) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn ensure_installed(paths: &FactoryPaths, force: bool) -> Result<InstallReport> {
    let skills = bundled_skills()?;
    let targets = skill_targets(paths)?;
    let canonical_path = paths.skills_dir();
    if !force && installation_current(paths)? {
        return Ok(InstallReport {
            version: bundle_version().to_string(),
            already_current: true,
            total: skills.len(),
            installed: skills.iter().map(|skill| skill.name.clone()).collect(),
            skipped: Vec::new(),
            targets: targets
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
            canonical: canonical_path.display().to_string(),
        });
    }

    let mut installed = Vec::new();
    let mut skipped = Vec::new();
    let mut target_reports = Vec::new();

    for target in &targets {
        let is_canonical = target == &canonical_path;
        if force && target.exists() {
            if let Ok(entries) = fs::read_dir(target) {
                for entry in entries.flatten() {
                    let skill_dir = entry.path();
                    let marker = skill_dir.join(".factory-managed");
                    if is_canonical || marker.exists() {
                        let _ = fs::remove_dir_all(&skill_dir);
                    }
                }
            }
        }
        fs::create_dir_all(target).with_context(|| format!("create {}", target.display()))?;

        let mut target_installed = Vec::new();
        let mut target_skipped = Vec::new();
        for skill in &skills {
            let dest = target.join(&skill.dir);
            let marker_path = dest.join(".factory-managed");
            let owned = marker_path.exists();
            if dest.exists() && !owned && !is_canonical && !force {
                target_skipped.push(skill.name.clone());
                if !skipped.contains(&skill.name) {
                    skipped.push(skill.name.clone());
                }
                continue;
            }
            if owned && !force {
                if let Ok(text) = fs::read_to_string(&marker_path) {
                    if let Ok(marker) = serde_json::from_str::<SkillMarker>(&text) {
                        if !is_canonical
                            && marker.version != bundle_version()
                            && !managed_unchanged(&dest, &marker)
                        {
                            // Edited by a person since the last install.
                            target_skipped.push(skill.name.clone());
                            if !skipped.contains(&skill.name) {
                                skipped.push(skill.name.clone());
                            }
                            continue;
                        }
                        if marker.version == bundle_version() {
                            // Still make sure files exist (partial install recovery).
                            let complete = skill
                                .files
                                .iter()
                                .all(|(relative, _)| dest.join(relative).exists());
                            if complete {
                                target_installed.push(skill.name.clone());
                                if !installed.contains(&skill.name) {
                                    installed.push(skill.name.clone());
                                }
                                continue;
                            }
                        }
                    }
                }
            }
            // Files an older bundle wrote (its inventory) that this one no
            // longer has. Files a person added are never in the inventory.
            if let Some(previous) = fs::read_to_string(&marker_path)
                .ok()
                .and_then(|text| serde_json::from_str::<SkillMarker>(&text).ok())
            {
                for stale in previous.files.keys() {
                    if !skill.files.iter().any(|(relative, _)| relative == stale) {
                        let _ = fs::remove_file(dest.join(stale));
                    }
                }
            }
            for (relative, content) in &skill.files {
                write_text(&dest.join(relative), content)?;
            }
            write_json(
                &marker_path,
                &SkillMarker {
                    version: bundle_version().to_string(),
                    files: skill
                        .files
                        .iter()
                        .map(|(relative, content)| {
                            (relative.clone(), crate::util::hash_str(content))
                        })
                        .collect(),
                },
            )?;
            target_installed.push(skill.name.clone());
            if !installed.contains(&skill.name) {
                installed.push(skill.name.clone());
            }
        }
        // Remove old managed skills no longer in the bundle.
        if let Ok(entries) = fs::read_dir(target) {
            let known: BTreeSet<_> = skills.iter().map(|skill| skill.dir.as_str()).collect();
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() || !path.join(".factory-managed").exists() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if is_canonical && !known.contains(name.as_str()) {
                    let _ = fs::remove_dir_all(path);
                }
            }
        }
        write_json(
            &target.join(".factory-skills.json"),
            &TargetManifest {
                version: bundle_version().to_string(),
                installed: target_installed,
                skipped: target_skipped,
            },
        )?;
        target_reports.push(target.display().to_string());
    }

    installed.sort();
    skipped.sort();
    Ok(InstallReport {
        version: bundle_version().to_string(),
        already_current: false,
        total: skills.len(),
        installed,
        skipped,
        targets: target_reports,
        canonical: canonical_path.display().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_skills_have_valid_frontmatter_and_index() {
        let skills = bundled_skills().expect("bundled skills parse");
        assert!(
            skills.len() >= 30,
            "expected a full skill set, got {}",
            skills.len()
        );
        let errors = validate_bundled_skills().expect("validation runs");
        assert!(errors.is_empty(), "skill errors: {errors:#?}");
        for name in [
            "factory-skills",
            "factory-sdlc",
            "factory-sdlc-contract",
            "factory-triage",
            "factory-define",
            "factory-verify",
            "factory-review",
            "factory-human",
            "test-driven-development",
            "orchestration-team",
        ] {
            assert!(skill_exists(name), "missing skill {name}");
        }
    }

    #[test]
    fn no_old_brand_in_bundled_skills() {
        let old_brand = ["open", "rig"].concat();
        for file in bundled_files() {
            let lower = file.content.to_ascii_lowercase();
            assert!(!lower.contains(&old_brand), "old brand in {}", file.path);
        }
    }
}
