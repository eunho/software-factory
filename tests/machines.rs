//! `factory machine`, through the built binary. `ssh` is always a stand-in;
//! no test touches the network.

#[path = "support/clean_env.rs"]
mod clean_env;

use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        // Short: the sockets live under the home, and their paths are limited.
        let root = PathBuf::from("/tmp").join(format!("fm-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn list_file(&self) -> PathBuf {
        self.home().join("machines.json")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_factory"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.join("user"))
            .env("FACTORY_HOME", self.home())
            .env("FACTORY_SSH_BIN", self.root.join("ssh"))
            .env_remove("FACTORY_SEAT")
            .env_remove("FACTORY_RUN");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn ok(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "{args:?}: {}", text(&output));
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Exit 1, one line, and the list unchanged.
    fn refused(&self, args: &[&str]) -> String {
        let before = fs::read(self.list_file()).ok();
        let output = self.run(args);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {said}");
        assert_eq!(said.trim_end().lines().count(), 1, "{args:?}: {said}");
        assert_eq!(fs::read(self.list_file()).ok(), before, "{args:?}");
        said
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn machine_list_add_and_remove() {
    let sandbox = Sandbox::new("list");
    assert!(sandbox.ok(&["machine", "list"]).contains("no machines"));
    sandbox.ok(&["machine", "add", "zed", "me@zed.example"]);
    sandbox.ok(&["machine", "add", "abe", "abe-alias"]);
    let listed = sandbox.ok(&["machine", "list"]);
    assert!(listed.find("abe-alias").unwrap() < listed.find("me@zed.example").unwrap());
    let json: Value = serde_json::from_str(&sandbox.ok(&["machine", "list", "--json"])).unwrap();
    assert_eq!(json["machines"][0]["name"], "abe");
    assert_eq!(json["machines"][1]["destination"], "me@zed.example");
    sandbox.ok(&["machine", "remove", "abe"]);
    assert!(!sandbox.ok(&["machine", "list"]).contains("abe"));
}

#[test]
fn machine_refusals_change_nothing() {
    let sandbox = Sandbox::new("refuse");
    sandbox.ok(&["machine", "add", "one", "one.example"]);
    for name in ["Bad", "a b", "-x", "a/b", ""] {
        sandbox.refused(&["machine", "add", name, "h"]);
    }
    sandbox.refused(&["machine", "add", "one", "other.example"]);
    sandbox.refused(&["machine", "remove", "two"]);
    for destination in [
        "",
        "-oProxyCommand=x",
        "-x",
        "a b",
        "a\tb",
        "a\nb",
        "a\u{7}b",
    ] {
        sandbox.refused(&["machine", "add", "two", destination]);
    }
    for destination in [
        "me:hunter2@host",
        "ssh://me:hunter2@host:22",
        "ssh://me%3Ahunter2@host",
        "me:hun@ter2@host",
    ] {
        let said = sandbox.refused(&["machine", "add", "two", destination]);
        assert!(
            !said.contains("hunter2") && !said.contains("ter2"),
            "{said}"
        );
        // Swapped arguments do not print it either.
        let said = sandbox.refused(&["machine", "add", destination, "two"]);
        assert!(
            !said.contains("hunter2") && !said.contains("ter2"),
            "{said}"
        );
    }
    sandbox.ok(&["machine", "add", "uri", "ssh://me@host:2222"]);
}

#[test]
fn machine_names_starting_with_a_dash_are_refused_like_any_unknown_name() {
    let sandbox = Sandbox::new("dash");
    sandbox.ok(&["machine", "add", "one", "one.example"]);
    for verb in ["check", "remove"] {
        for name in ["-bad", "--bad", "-x", "-"] {
            sandbox.refused(&["machine", verb, name]);
            let output = sandbox.run(&["machine", verb, name, "--json"]);
            assert_eq!(output.status.code(), Some(1), "{}", text(&output));
            let said: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(said["error"].is_string(), "{said}");
        }
        assert!(sandbox.ok(&["machine", verb, "--help"]).contains("Usage"));
    }
    sandbox.ok(&["machine", "remove", "--json", "one"]);
    assert!(sandbox
        .ok(&["machine", "check", "--json"])
        .contains("\"ok\""));
}

#[test]
fn machine_agents_read_but_do_not_change() {
    let sandbox = Sandbox::new("agent");
    sandbox.ok(&["machine", "add", "one", "one.example"]);
    let before = fs::read(sandbox.list_file()).unwrap();
    for variable in ["FACTORY_SEAT", "FACTORY_RUN"] {
        for args in [["add", "two", "h"].as_slice(), &["remove", "one"]] {
            let mut command = sandbox.command(&["machine"]);
            let output = command.args(args).env(variable, "x").output().unwrap();
            assert_eq!(output.status.code(), Some(1), "{}", text(&output));
        }
        let output = sandbox
            .command(&["machine", "list"])
            .env(variable, "x")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", text(&output));
    }
    sandbox.refused(&["--run", "r1", "machine", "add", "two", "h"]);
    sandbox.refused(&["--run", "r1", "machine", "remove", "one"]);
    assert_eq!(fs::read(sandbox.list_file()).unwrap(), before);
}

#[test]
fn machine_file_survives_two_writers_and_is_never_overwritten_when_broken() {
    let sandbox = Sandbox::new("file");
    let writers: Vec<_> = (0..8)
        .map(|n| {
            let name = format!("m{n}");
            sandbox
                .command(&["machine", "add", &name, "h"])
                .spawn()
                .unwrap()
        })
        .collect();
    for mut writer in writers {
        assert!(writer.wait().unwrap().success());
    }
    let json: Value = serde_json::from_str(&sandbox.ok(&["machine", "list", "--json"])).unwrap();
    assert_eq!(json["machines"].as_array().unwrap().len(), 8);

    for broken in [
        "not json",
        "{\"machines\": \"me:hunter2@host\"}",
        "{\"x\":1}",
    ] {
        fs::write(sandbox.list_file(), broken).unwrap();
        for args in [
            ["machine", "list"].as_slice(),
            &["machine", "add", "a", "h"],
            &["machine", "remove", "m1"],
        ] {
            let said = sandbox.refused(args);
            assert!(said.contains("machines.json"), "{said}");
            assert!(!said.contains("hunter2"), "{said}");
        }
    }
}

#[test]
fn machine_entries_edited_by_hand_are_held_to_the_rules() {
    let sandbox = Sandbox::new("hand");
    fs::create_dir_all(sandbox.home()).unwrap();
    fs::write(
        sandbox.list_file(),
        r#"{"machines":{"bad":{"destination":"me:hunter2@host"}}}"#,
    )
    .unwrap();
    for args in [
        ["machine", "list"].as_slice(),
        &["machine", "list", "--json"],
    ] {
        let listed = sandbox.ok(args);
        assert!(
            listed.contains("bad") && listed.contains("refused"),
            "{listed}"
        );
        assert!(!listed.contains("hunter2"), "{listed}");
    }
}

#[cfg(unix)]
#[test]
fn machine_check_reports_and_exits_by_what_is_missing() {
    use std::os::unix::fs::PermissionsExt as _;
    let sandbox = Sandbox::new("check");
    assert!(sandbox.ok(&["machine", "check"]).contains("no machines"));
    let ssh = sandbox.root.join("ssh");
    fs::write(
        &ssh,
        r#"#!/bin/sh
case " $* " in *" -O exit "*) exit 0 ;; esac
for word; do destination=$last; last=$word; done
cat >/dev/null
printf '@factory@ %s\n' 'os Linux'
tools='factory tmux git claude codex gh'
[ "$destination" = bare ] && tools=git
for t in $tools; do echo "@factory@ tool $t /bin/$t"; done
echo '@factory@ end'
"#,
    )
    .unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
    sandbox.ok(&["machine", "add", "full", "full"]);
    sandbox.ok(&["machine", "add", "bare", "bare"]);

    let output = sandbox.run(&["machine", "check"]);
    let said = text(&output);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(said.contains("fix: ") && said.contains("missing"), "{said}");
    let output = sandbox.run(&["machine", "check", "--json"]);
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["machines"][0]["name"], "bare");
    assert_eq!(json["machines"][1]["ok"], true);

    let one = sandbox.ok(&["machine", "check", "full"]);
    assert!(one.contains("ready") && !one.contains("bare"), "{one}");
    let output = sandbox
        .command(&["machine", "check", "full"])
        .env("FACTORY_SEAT", "x")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output));
    sandbox.refused(&["machine", "check", "nowhere"]);
    assert!(sandbox.ok(&["--help"]).contains("machine"));
}

#[cfg(unix)]
#[test]
fn machine_unsafe_stored_names_are_refused_and_left_for_the_file() {
    use std::os::unix::fs::PermissionsExt as _;
    let sandbox = Sandbox::new("stored");
    let ssh = sandbox.root.join("ssh");
    let calls = sandbox.root.join("calls");
    let body = format!("#!/bin/sh\necho \"$*\" >>'{}'\n", calls.display());
    fs::write(&ssh, body).unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(sandbox.home()).unwrap();
    for name in ["-bad", "Bad", "a\nb"] {
        let file = serde_json::json!({"machines": {name: {"destination": "example"}}});
        fs::write(sandbox.list_file(), file.to_string()).unwrap();
        for verb in ["check", "remove"] {
            sandbox.refused(&["machine", verb, name]);
            let before = fs::read(sandbox.list_file()).unwrap();
            let output = sandbox.run(&["machine", verb, name, "--json"]);
            assert_eq!(output.status.code(), Some(1), "{}", text(&output));
            let said: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(said["error"].is_string(), "{said}");
            assert_eq!(fs::read(sandbox.list_file()).unwrap(), before);
        }
        // The check of every machine sends the person to the file, since
        // `remove` does not take such a name.
        let output = sandbox.run(&["machine", "check"]);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(1), "{said}");
        assert!(said.contains("machines.json"), "{said}");
        assert!(!said.contains("factory machine remove"), "{said}");
    }
    assert!(!calls.exists(), "{:?}", fs::read_to_string(&calls));
}

/// The id a stored result carries: what `util::hash_str` makes of the pair.
fn result_id(name: &str, destination: &str) -> String {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{name}\n{destination}").hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[test]
fn machine_api_answers_from_stored_results_alone() {
    let sandbox = Sandbox::new("api");
    let ssh = sandbox.root.join("ssh");
    let calls = sandbox.root.join("calls");
    let body = format!("#!/bin/sh\necho \"$*\" >>'{}'\n", calls.display());
    write_program(&ssh, &body);
    let view =
        || -> Value { serde_json::from_str(&sandbox.ok(&["api", "/api/machines"])).unwrap() };

    let empty = view();
    assert_eq!(empty["machines"].as_array().unwrap().len(), 1, "{empty}");
    assert_eq!(empty["machines"][0]["here"], true);
    assert_eq!(empty["machines"][0]["state"], "unchecked");

    sandbox.ok(&["machine", "add", "zed", "zed.example"]);
    sandbox.ok(&["machine", "add", "abe", "me@abe.example"]);
    let results = serde_json::json!({"machines": {
        "abe": {"id": result_id("abe", "me@abe.example"), "checked_at": "2026-01-02T00:00:00Z",
                "reachable": false, "reached_at": "2026-01-01T00:00:00Z",
                "problem": "unreachable: gone", "old": true,
                "tools": [{"name": "git", "installed": true, "version": "git 9"}]},
        "zed": {"id": result_id("zed", "other.example"), "checked_at": "2026-01-02T00:00:00Z",
                "reachable": true},
    }});
    let file = sandbox.home().join("machine-checks.json");
    fs::write(&file, results.to_string()).unwrap();
    let seen = view();
    let abe = &seen["machines"][1];
    assert_eq!(abe["name"], "abe");
    assert_eq!(abe["destination"], "me@abe.example");
    assert_eq!(abe["state"], "offline");
    assert_eq!(abe["reached_at"], "2026-01-01T00:00:00Z");
    assert_eq!(abe["checked_at"], "2026-01-02T00:00:00Z");
    assert_eq!(abe["problem"], "unreachable: gone");
    assert_eq!(abe["tools"][0]["version"], "git 9");
    assert_eq!(abe["old"], true);
    // Stored for another destination: none of it shows.
    assert_eq!(seen["machines"][2]["state"], "unchecked");
    assert!(seen["machines"][2].get("checked_at").is_none(), "{seen}");
    assert!(!sandbox.ok(&["api", "/api/board"]).contains("abe.example"));

    fs::write(&file, "not json").unwrap();
    assert_eq!(view()["machines"][1]["state"], "unchecked");

    fs::write(
        sandbox.list_file(),
        r#"{"machines":{"bad":{"destination":"me:hunter2@host"}}}"#,
    )
    .unwrap();
    let refused = view();
    assert!(refused["machines"][1]["refused"].is_string(), "{refused}");
    assert!(refused["machines"][1]["fix"].is_string(), "{refused}");
    assert!(!refused.to_string().contains("hunter2"), "{refused}");

    fs::write(sandbox.list_file(), "{\"x\": \"me:hunter2@host\"}").unwrap();
    let broken = view();
    assert_eq!(broken["machines"].as_array().unwrap().len(), 1, "{broken}");
    assert!(broken["error"].as_str().unwrap().contains("machines.json"));
    assert!(!broken.to_string().contains("hunter2"), "{broken}");
    assert!(!calls.exists(), "{:?}", fs::read_to_string(&calls));
}

fn write_program(path: &std::path::Path, body: &str) {
    fs::write(path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}
