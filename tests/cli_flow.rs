#[path = "support/clean_env.rs"]
mod clean_env;

use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn temp_root(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sdlc-factory-cli-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Self {
        Self {
            root: temp_root(tag),
        }
    }

    fn home(&self) -> PathBuf {
        self.root.join("factory-home")
    }

    fn user_home(&self) -> PathBuf {
        self.root.join("user-home")
    }

    fn claude_skills(&self) -> PathBuf {
        self.root.join("claude-skills")
    }

    fn agents_skills(&self) -> PathBuf {
        self.root.join("agents-skills")
    }

    fn repo(&self) -> PathBuf {
        self.root.join("repo")
    }

    fn command(&self, args: &[&str]) -> Output {
        self.command_in(&self.root, args)
    }

    fn command_in(&self, dir: &Path, args: &[&str]) -> Output {
        self.prepared(dir, args).output().unwrap()
    }

    /// `factory <args>` with `body` on standard input.
    fn fed(&self, args: &[&str], envs: &[(&str, &str)], body: &[u8]) -> Output {
        let mut child = self
            .prepared(&self.root, args)
            .envs(envs.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A refused body may be left unread, which closes the pipe.
        let _ = child.stdin.take().unwrap().write_all(body);
        child.wait_with_output().unwrap()
    }

    fn prepared(&self, dir: &Path, args: &[&str]) -> Command {
        let binary = env!("CARGO_BIN_EXE_factory");
        let mut command = Command::new(binary);
        command
            .args(args)
            .current_dir(dir)
            .env("HOME", self.user_home())
            .env("FACTORY_HOME", self.home())
            .env("FACTORY_CLAUDE_SKILLS_DIR", self.claude_skills())
            .env("FACTORY_AGENTS_SKILLS_DIR", self.agents_skills())
            .env_remove("FACTORY_INSTANCE")
            .env_remove("FACTORY_SEAT")
            .env_remove("FACTORY_YOLO")
            .env_remove("FACTORY_SKILLS_AUTO");
        command
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn has_skill(dir: &Path, name: &str) -> bool {
    let path = dir.join(name).join("SKILL.md");
    path.exists()
        && fs::read_to_string(path)
            .map(|text| text.contains(&format!("name: {name}")))
            .unwrap_or(false)
}

#[test]
fn first_run_installs_bundled_skills_without_network() {
    let sandbox = Sandbox::new("first-run");
    let output = sandbox.command(&["status"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    assert!(
        stderr(&output).contains("skills: installed"),
        "expected first-run skill notice, stderr: {}",
        stderr(&output)
    );
    for dir in [
        sandbox.claude_skills(),
        sandbox.agents_skills(),
        sandbox.home().join("skills"),
    ] {
        assert!(
            has_skill(&dir, "factory-skills"),
            "missing factory-skills in {}",
            dir.display()
        );
        assert!(
            has_skill(&dir, "factory-define"),
            "missing factory-define in {}",
            dir.display()
        );
        assert!(
            has_skill(&dir, "factory-verify"),
            "missing factory-verify in {}",
            dir.display()
        );
        assert!(has_skill(&dir, "test-driven-development"));
        assert!(dir.join(".factory-skills.json").exists());
    }
    let claude_md =
        fs::read_to_string(sandbox.claude_skills().join("factory-skills/SKILL.md")).unwrap();
    assert!(claude_md.contains("SDLC Software Factory"));
    let old_brand = ["open", "rig"].concat();
    assert!(!claude_md.to_ascii_lowercase().contains(&old_brand));

    // Second run must not reinstall or print the first-run notice.
    let second = sandbox.command(&["status"]);
    assert!(second.status.success(), "stderr: {}", stderr(&second));
    assert!(
        !stderr(&second).contains("skills: installed"),
        "second run reinstalled skills: {}",
        stderr(&second)
    );

    let skills = sandbox.claude_skills();
    let expected = fs::read_dir(&skills)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .map(|entry| entry.path().is_dir())
                .unwrap_or(false)
        })
        .count();
    assert!(
        expected >= 35,
        "expected full bundled skill set, got {expected}"
    );
}

#[test]
fn skill_install_preserves_unmanaged_conflicts_until_forced() {
    let sandbox = Sandbox::new("conflict");
    let conflict = sandbox.claude_skills().join("factory-define");
    fs::create_dir_all(&conflict).unwrap();
    fs::write(conflict.join("SKILL.md"), "USER CUSTOM SKILL").unwrap();

    let output = sandbox.command(&["skills", "install", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == "factory-define"));
    assert_eq!(
        fs::read_to_string(conflict.join("SKILL.md")).unwrap(),
        "USER CUSTOM SKILL"
    );
    assert!(has_skill(&sandbox.agents_skills(), "factory-define"));
    assert!(!conflict.join(".factory-managed").exists());

    let forced = sandbox.command(&["skills", "install", "--force", "--json"]);
    assert!(forced.status.success(), "stderr: {}", stderr(&forced));
    assert!(has_skill(&sandbox.claude_skills(), "factory-define"));
    assert!(conflict.join(".factory-managed").exists());
}

#[test]
fn an_update_keeps_a_managed_skill_a_person_edited() {
    let sandbox = Sandbox::new("edited");
    let output = sandbox.command(&["skills", "install", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let target = sandbox.claude_skills();
    // The install an earlier build left: release 0.1.0 without a content
    // digest, as after a factory upgrade.
    let age = |path: PathBuf| {
        let mut value: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        value["version"] = Value::String("0.1.0".to_string());
        fs::write(&path, value.to_string()).unwrap();
    };
    age(target.join(".factory-skills.json"));
    age(target.join("factory-define/.factory-managed"));
    age(target.join("factory-plan/.factory-managed"));
    let edited = target.join("factory-define/SKILL.md");
    fs::write(&edited, "---\nname: factory-define\n---\nMY LOCAL NOTES\n").unwrap();

    let output = sandbox.command(&["skills", "install", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(report["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == "factory-define"));
    assert!(fs::read_to_string(&edited)
        .unwrap()
        .contains("MY LOCAL NOTES"));
    // The unedited managed skill was brought up to date.
    let plan_marker = fs::read_to_string(target.join("factory-plan/.factory-managed")).unwrap();
    assert!(plan_marker.contains("\"0.1.0+"), "{plan_marker}");

    let forced = sandbox.command(&["skills", "install", "--force", "--json"]);
    assert!(forced.status.success(), "stderr: {}", stderr(&forced));
    assert!(!fs::read_to_string(&edited)
        .unwrap()
        .contains("MY LOCAL NOTES"));
}

#[test]
fn dry_run_up_and_doctor_work_from_the_cli() {
    let sandbox = Sandbox::new("dry-up");
    fs::create_dir_all(sandbox.repo()).unwrap();
    let repo = sandbox.repo();
    let output = sandbox.command(&["up", "--cwd", repo.to_str().unwrap(), "--dry-run", "--json"]);
    assert!(output.status.success(), "stderr: {}", stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).expect("dry-run stdout is JSON");
    assert_eq!(report["instance"], "sdlc-factory");
    assert_eq!(report["dry_run"], true);
    assert_eq!(report["seats"].as_array().unwrap().len(), 8);
    assert!(report["seats"]
        .as_array()
        .unwrap()
        .iter()
        .all(|seat| seat["yolo"] == true));
    let build = report["seats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|seat| seat["member"] == "build")
        .unwrap();
    assert!(build["command"]
        .as_str()
        .unwrap()
        .contains("--dangerously-skip-permissions"));
    let review = report["seats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|seat| seat["member"] == "review")
        .unwrap();
    assert!(review["command"]
        .as_str()
        .unwrap()
        .contains("--dangerously-bypass-approvals-and-sandbox"));
    assert!(
        !sandbox.home().join("instances").exists(),
        "a dry run creates nothing"
    );
    assert!(!repo.join(".factory").exists());

    // Doctor only reads: on a fresh machine it reports, and installs nothing.
    let doctor = sandbox.command(&["doctor", "--json"]);
    assert!(doctor.status.success(), "stderr: {}", stderr(&doctor));
    let report: Value = serde_json::from_str(&stdout(&doctor)).expect("doctor stdout is JSON");
    assert_eq!(report["ok"], true);
    let item = |report: &Value, name: &str| {
        report["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["name"] == name)
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert_eq!(item(&report, "skill install")["status"], "warn");
    assert!(!has_skill(&sandbox.claude_skills(), "factory-skills"));
    // YOLO on with no isolation wrapper is flagged.
    assert_eq!(item(&report, "isolation")["status"], "warn");

    let setup = sandbox.command(&["setup", "--json"]);
    assert!(setup.status.success(), "stderr: {}", stderr(&setup));
    let doctor = sandbox.command(&["doctor", "--json"]);
    let report: Value = serde_json::from_str(&stdout(&doctor)).expect("doctor stdout is JSON");
    assert_eq!(item(&report, "skill install")["status"], "ok");
}

#[test]
fn help_and_specs_list_are_branded_and_offline() {
    let sandbox = Sandbox::new("brand");
    let help = sandbox.command(&["--help"]);
    assert!(help.status.success());
    let text = stdout(&help);
    assert!(text.contains("SDLC Software Factory"));
    let old_brand = ["open", "rig"].concat();
    assert!(!text.to_ascii_lowercase().contains(&old_brand));

    let specs = sandbox.command(&["specs", "list", "--json"]);
    assert!(specs.status.success(), "stderr: {}", stderr(&specs));
    let list: Value = serde_json::from_str(&stdout(&specs)).unwrap();
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["name"] == "sdlc-factory" && item["source"] == "builtin"));

    let preview = sandbox.command(&["specs", "preview", "sdlc-factory", "--json"]);
    assert!(preview.status.success(), "stderr: {}", stderr(&preview));
    let preview: Value = serde_json::from_str(&stdout(&preview)).unwrap();
    assert_eq!(preview["errors"].as_array().unwrap().len(), 0);
    assert_eq!(preview["seats"].as_array().unwrap().len(), 8);
}

fn answer(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("not one JSON document: {}", stdout(output)))
}

#[test]
fn api_reads_work_with_no_hub_and_leave_nothing() {
    let sandbox = Sandbox::new("api-read");
    let output = sandbox.command(&["api", "/api/board"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(answer(&output)["instances"].is_array());
    assert_eq!(stderr(&output), "");
    for made in [
        sandbox.home().join("state/page.key"),
        sandbox.home().join("state/hub.pid"),
        sandbox.home().join("skills"),
        sandbox.claude_skills(),
        sandbox.agents_skills(),
    ] {
        assert!(!made.exists(), "a read made {}", made.display());
    }
}

#[test]
fn api_reads_refuse_as_the_hub_does() {
    let sandbox = Sandbox::new("api-refuse");
    let refused = |path: &str, error: &str| {
        let output = sandbox.command(&["api", path]);
        assert_eq!(output.status.code(), Some(1), "{path}");
        assert_eq!(answer(&output)["error"], error, "{path}");
    };
    for path in [
        "/",
        "/app.js",
        "/healthz",
        "/api/do/ticket",
        "api/board",
        "/api/nope",
    ] {
        refused(path, "not found");
    }
    refused("/api/ticket", "missing parameter 'instance'");
    refused(
        "/api/queue?instance=a&instance=b",
        "parameter 'instance' must appear exactly once",
    );
    for args in [&["api"][..], &["api", "/api/board", "--do", "ticket"][..]] {
        assert_eq!(sandbox.command(args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn api_reads_do_not_depend_on_the_directory() {
    let sandbox = Sandbox::new("api-cwd");
    let odd = sandbox.root.join("odd");
    fs::create_dir_all(&odd).unwrap();
    // A file named like the bundled team.
    fs::write(odd.join("sdlc-factory"), "not a spec").unwrap();
    for path in ["/api/agents", "/api/projects"] {
        let plain = sandbox.command(&["api", path]);
        assert_eq!(plain.status.code(), Some(0), "{}", stdout(&plain));
        let there = sandbox.command_in(&odd, &["api", path]);
        assert_eq!(stdout(&plain), stdout(&there), "{path}");
    }
}

#[test]
fn a_relative_factory_home_is_refused() {
    let sandbox = Sandbox::new("relative-home");
    for args in [&["api", "/api/board"][..], &["status"][..]] {
        let output = sandbox
            .prepared(&sandbox.root, args)
            .env("FACTORY_HOME", "factory-home")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert_eq!(stdout(&output), "", "{args:?}");
        let error = stderr(&output);
        assert!(error.contains("FACTORY_HOME"), "{error}");
        assert!(error.contains("absolute path"), "{error}");
    }
    assert!(!sandbox.home().exists());
}

#[test]
fn api_actions_refuse_what_the_page_would() {
    let sandbox = Sandbox::new("api-do");
    let act = |action: &str, body: &[u8]| {
        let output = sandbox.fed(&["api", "--do", action], &[], body);
        assert_eq!(output.status.code(), Some(1), "{action}");
        answer(&output)["error"].as_str().unwrap().to_string()
    };
    assert_eq!(act("nope", b"{}"), "not found");
    assert_eq!(act("/api/do/ticket", b"{}"), "not found");
    // `factory open` is that command.
    assert_eq!(act("unlock", b"{}"), "not found");
    assert!(act("add-ticket", b"{").starts_with("the request is not complete"));
    let limit = sdlc_factory::actions::MAX_BODY;
    assert_eq!(act("add-ticket", &vec![b' '; limit + 1]), "too long");
    assert!(act("add-ticket", &vec![b' '; limit]).starts_with("the request is not complete"));
    assert!(!sandbox.home().join("state/page.key").exists());
}

#[test]
fn api_actions_are_for_a_person() {
    let sandbox = Sandbox::new("api-agent");
    let body = br#"{"project": "none", "to": "pause"}"#;
    let pause = ["api", "--do", "project"];
    let run_flag = ["--run", "q-0002-r1", "api", "--do", "project"];
    let seat = [("FACTORY_SEAT", "delivery-build@demo")];
    let own = [("FACTORY_RUN", "q-0001-r1")];
    let refused = [
        (&pause[..], &seat[..]),
        (&pause[..], &own[..]),
        (&run_flag[..], &[][..]),
        // Still the refusal, not an error about the other run.
        (&run_flag[..], &own[..]),
    ];
    for (args, envs) in refused {
        let output = sandbox.fed(args, envs, body);
        assert_eq!(output.status.code(), Some(1), "{args:?} {envs:?}");
        let error = answer(&output)["error"].as_str().unwrap().to_string();
        assert!(error.contains("for a person"), "{error}");
    }
    let read = sandbox.fed(&["api", "/api/board"], &seat, b"");
    assert_eq!(read.status.code(), Some(0), "{}", stderr(&read));
    // A blank value marks no agent: the action reaches its own checks.
    let blank = [("FACTORY_SEAT", " "), ("FACTORY_RUN", "")];
    let output = sandbox.fed(&pause, &blank, body);
    let error = answer(&output)["error"].as_str().unwrap().to_string();
    assert!(!error.contains("for a person"), "{error}");
}
