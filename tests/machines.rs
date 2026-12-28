//! `factory machine`, through the built binary. `ssh` is always a stand-in;
//! no test touches the network.

#[path = "support/clean_env.rs"]
mod clean_env;
#[cfg(unix)]
#[path = "support/free_port.rs"]
mod free_port;

#[cfg(unix)]
use free_port::free_port;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Sandbox {
    root: PathBuf,
    /// The binary under test.
    program: PathBuf,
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
        Self {
            root,
            program: env!("CARGO_BIN_EXE_factory").into(),
        }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn list_file(&self) -> PathBuf {
        self.home().join("machines.json")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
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
        let file = json!({"machines": {name: {"destination": "example"}}});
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
    let results = json!({"machines": {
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

#[cfg(unix)]
impl Sandbox {
    /// What a hub here runs in place of the tools of the host. `ssh` answers
    /// by the files in the sandbox, `SHELL` stands in for this computer's login
    /// shell, and what opens a browser opens no window.
    fn stand_ins(&self) {
        write_program(
            &self.root.join("shell"),
            "#!/bin/sh\n[ \"$2\" = 'exec sh -s' ] || exec /bin/sh \"$@\"\ncat >/dev/null\n\
             printf '@factory@ %s\\n' 'os Linux' 'tool git /bin/git' 'version git git 9' end\n",
        );
        write_program(
            &self.root.join("ssh"),
            &format!(
                r#"#!/bin/sh
root='{}'
echo "$*" >>"$root/calls"
case " $* " in *" -O exit "*|*" -G "*) exit 0 ;; esac
for word; do destination=$last; last=$word; done
cat >/dev/null
[ -f "$root/down-$destination" ] && {{ echo 'ssh: connect: refused' >&2; exit 255; }}
if [ -f "$root/hold-$destination" ]; then
  i=0
  while [ ! -f "$root/release" ] && [ $i -lt 400 ]; do sleep 0.05; i=$((i+1)); done
fi
printf '@factory@ %s\n' 'os Linux' 'tool git /bin/git' 'version git git 2' end
"#,
                self.root.display()
            ),
        );
        let bin = self.root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        for opener in ["open", "xdg-open"] {
            let opened = self.root.join("opened");
            let body = format!(
                "#!/bin/sh\necho \"$@\" >>'{}'\ncat \"$1\"\ncat \"$1\" >&2\n",
                opened.display()
            );
            write_program(&bin.join(opener), &body);
        }
    }

    /// Settings of the hub, besides a quick dispatcher.
    fn configure(&self, daemon: Value) {
        let mut config = json!({"daemon": {"poll_seconds": 1}});
        for (name, value) in daemon.as_object().unwrap() {
            config["daemon"][name] = value.clone();
        }
        fs::create_dir_all(self.home()).unwrap();
        fs::write(self.home().join("config.json"), config.to_string()).unwrap();
    }

    /// A command that is a hub or starts one, with the stand-ins.
    fn hub_command(&self, args: &[&str]) -> Command {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::iter::once(self.root.join("bin")).chain(std::env::split_paths(&path));
        let mut command = self.command(args);
        command
            .env("SHELL", self.root.join("shell"))
            .env("PATH", std::env::join_paths(path).unwrap());
        command
    }
}

/// A hub run by hand, with the stand-ins. What it says is in `log`.
#[cfg(unix)]
struct Hub {
    child: std::process::Child,
    address: std::net::SocketAddr,
}

#[cfg(unix)]
impl Hub {
    fn start(sandbox: &Sandbox) -> Self {
        let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
        Self::serve(sandbox, &["--port", &address.port().to_string()], || {
            Some(address)
        })
    }

    /// `factory serve` with `more`, once it listens at the address `find` gives.
    fn serve(
        sandbox: &Sandbox,
        more: &[&str],
        mut find: impl FnMut() -> Option<std::net::SocketAddr>,
    ) -> Self {
        sandbox.stand_ins();
        sandbox.configure(json!({}));
        let log = fs::File::create(sandbox.root.join("log")).unwrap();
        let child = sandbox
            .hub_command(&[&["serve"], more].concat())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap();
        // Ends the child also when it never listens.
        let mut hub = Self {
            child,
            address: ([127, 0, 0, 1], 0).into(),
        };
        eventually("the hub listens", || {
            find().is_some_and(|address| {
                hub.address = address;
                std::net::TcpStream::connect(address).is_ok()
            })
        });
        hub
    }

    /// The status and the JSON body.
    fn send(&self, head: &str, body: &str) -> (u16, Value) {
        self.request(&format!(
            "{head}Content-Length: {}\r\n\r\n{body}",
            body.len()
        ))
    }

    /// In one piece: the hub may refuse a request before it has read the rest.
    fn request(&self, request: &str) -> (u16, Value) {
        use std::io::{Read as _, Write as _};
        let mut stream = std::net::TcpStream::connect(self.address).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut said = String::new();
        stream.read_to_string(&mut said).unwrap();
        let (head, body) = said.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap())
    }

    /// The entry named, or this computer for the empty name.
    fn machine(&self, name: &str) -> Option<Value> {
        let head = format!("GET /api/machines HTTP/1.1\r\nHost: {}\r\n", self.address);
        let (status, view) = self.send(&head, "");
        assert_eq!(status, 200, "{view}");
        view["machines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|machine| {
                if name.is_empty() {
                    machine["here"] == true
                } else {
                    machine["here"] == false && machine["name"] == name
                }
            })
            .cloned()
    }

    /// `POST /api/do/machine`, as the page sends it.
    fn act(&self, sandbox: &Sandbox, body: Value) -> (u16, Value) {
        let key = fs::read_to_string(sandbox.home().join("state/page.key")).unwrap_or_default();
        self.post(&format!("X-Factory-Key: {}\r\n", key.trim()), body)
    }

    fn post(&self, extra: &str, body: Value) -> (u16, Value) {
        let head = format!(
            "POST /api/do/machine HTTP/1.1\r\nHost: {}\r\n\
             Content-Type: application/json\r\n{extra}",
            self.address
        );
        self.send(&head, &body.to_string())
    }

    fn state(&self, name: &str) -> String {
        let machine = self.machine(name).unwrap();
        machine["state"].as_str().unwrap().to_string()
    }
}

#[cfg(unix)]
impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(unix)]
fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let started = std::time::Instant::now();
    while !done() {
        assert!(started.elapsed().as_secs() < 60, "timed out: {what}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Stop listening at `address`. A child of another test can still have the
/// socket for a moment, as `free_port` says.
#[cfg(unix)]
fn release(listener: impl Sized, address: std::net::SocketAddr) {
    drop(listener);
    eventually("nothing listens there", || {
        std::net::TcpStream::connect(address).is_err()
    });
}

#[cfg(unix)]
fn stored(sandbox: &Sandbox) -> Value {
    fs::read_to_string(sandbox.home().join("machine-checks.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[cfg(unix)]
#[test]
fn machine_hub_checks_by_itself_and_keeps_findings_of_an_offline_machine() {
    let sandbox = Sandbox::new("round");
    sandbox.ok(&["machine", "add", "far", "far"]);
    let hub = Hub::start(&sandbox);
    // No page asked for anything.
    eventually("the first round", || {
        stored(&sandbox)["here"].is_object() && stored(&sandbox)["machines"]["far"].is_object()
    });
    let here = hub.machine("").unwrap();
    assert_eq!(here["state"], "online");
    let git = here["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "git")
        .unwrap();
    assert_eq!(git["version"], "git 9");
    for tool in here["tools"].as_array().unwrap() {
        let fix = tool["fix"].as_str().unwrap_or_default();
        assert!(!fix.starts_with("ssh "), "{fix}");
    }
    let online = hub.machine("far").unwrap();
    assert_eq!(online["state"], "online");
    assert_eq!(online["old"], false);
    drop(hub);
    let calls = fs::read_to_string(sandbox.root.join("calls")).unwrap();
    assert!(calls.lines().all(|call| call.contains("far")), "{calls}");

    // Added while no hub runs: shown, and not checked yet.
    sandbox.ok(&["machine", "add", "new", "new"]);
    fs::write(sandbox.root.join("down-far"), "").unwrap();
    fs::write(sandbox.root.join("hold-new"), "").unwrap();
    let hub = Hub::start(&sandbox);
    assert_eq!(hub.state("new"), "unchecked");
    eventually("the machine shows offline", || {
        hub.state("far") == "offline"
    });
    let offline = hub.machine("far").unwrap();
    assert_eq!(offline["reached_at"], online["reached_at"]);
    assert_eq!(offline["tools"], online["tools"]);
    assert_eq!(offline["old"], true);
    assert!(offline["problem"].as_str().unwrap().contains("refused"));
    // The other check still runs, and the page does not wait for it.
    assert_eq!(hub.state("new"), "unchecked");
    fs::write(sandbox.root.join("release"), "").unwrap();
    eventually("the held machine answers", || hub.state("new") == "online");
}

#[cfg(unix)]
#[test]
fn machine_removed_during_its_check_stays_removed() {
    let sandbox = Sandbox::new("gone");
    sandbox.ok(&["machine", "add", "far", "far"]);
    fs::write(sandbox.root.join("hold-far"), "").unwrap();
    let hub = Hub::start(&sandbox);
    let calls = || fs::read_to_string(sandbox.root.join("calls")).unwrap_or_default();
    eventually("the check is running", || calls().contains("far sh -s"));
    let asked = std::time::Instant::now();
    assert_eq!(hub.state("far"), "unchecked");
    assert!(asked.elapsed().as_secs() < 3);
    sandbox.ok(&["machine", "remove", "far"]);
    assert!(hub.machine("far").is_none());
    let closed = calls().matches("-O exit").count();
    fs::write(sandbox.root.join("release"), "").unwrap();
    // The connection the check left open is ended again.
    eventually("the result is dropped", || {
        calls().matches("-O exit").count() > closed
    });
    assert!(hub.machine("far").is_none());
    assert!(stored(&sandbox)["machines"]["far"].is_null());
}

#[cfg(unix)]
#[test]
fn machine_serve_once_checks_nothing() {
    let sandbox = Sandbox::new("once");
    write_program(
        &sandbox.root.join("ssh"),
        &format!(
            "#!/bin/sh\ntouch '{}'\n",
            sandbox.root.join("calls").display()
        ),
    );
    sandbox.ok(&["machine", "add", "far", "far"]);
    sandbox.ok(&["serve", "--once"]);
    assert!(!sandbox.root.join("calls").exists());
    assert!(!sandbox.home().join("machine-checks.json").exists());
}

#[cfg(unix)]
#[test]
fn machine_actions_add_check_and_remove_under_the_page_key() {
    let sandbox = Sandbox::new("act");
    let hub = Hub::start(&sandbox);
    // The hub makes the key when it first judges a request. `factory open`
    // would start a second hub that outlives the test.
    let keyless = hub.post("", json!({"name": "", "to": "check"}));
    assert_eq!(keyless.0, 403, "{}", keyless.1);
    eventually("the first round", || hub.state("") == "online");
    let ok = |body: Value| {
        let (status, said) = hub.act(&sandbox, body);
        assert_eq!(status, 200, "{said}");
    };

    ok(json!({"to": "add", "name": "far", "destination": "far"}));
    // At once, not at the next minute.
    let asked = std::time::Instant::now();
    eventually("a round after add", || hub.state("far") == "online");
    assert!(asked.elapsed().as_secs() < 30);
    fs::write(sandbox.root.join("down-far"), "").unwrap();
    ok(json!({"to": "check", "name": "far"}));
    eventually("a round after check", || hub.state("far") == "offline");
    fs::remove_file(sandbox.root.join("down-far")).unwrap();
    ok(json!({"to": "check", "name": ""}));
    eventually("this computer's check", || hub.state("far") == "online");

    let list = || fs::read(sandbox.list_file()).unwrap();
    let before = list();
    for body in [
        json!({"to": "add", "name": "two", "destination": "me:hunter2@host"}),
        json!({"to": "add", "name": "me:hunter2@host", "destination": "two"}),
        json!({"to": "add", "name": "far", "destination": "other"}),
        json!({"to": "add", "name": "", "destination": "h"}),
        json!({"to": "remove", "name": "nowhere"}),
        json!({"to": "remove", "name": ""}),
        json!({"to": "check", "name": "nowhere"}),
        json!({"to": "check", "name": "../x"}),
        json!({"to": "reboot", "name": "far"}),
        json!({"name": "far"}),
    ] {
        let (status, said) = hub.act(&sandbox, body.clone());
        assert_eq!(status, 400, "{body}: {said}");
        assert!(!said.to_string().contains("hunter2"), "{said}");
    }
    let remove = json!({"to": "remove", "name": "far"});
    let key = fs::read_to_string(sandbox.home().join("state/page.key")).unwrap();
    let elsewhere = format!(
        "X-Factory-Key: {}\r\nOrigin: http://evil.example\r\n",
        key.trim()
    );
    for extra in ["", "X-Factory-Key: wrong\r\n", elsewhere.as_str()] {
        assert_eq!(hub.post(extra, remove.clone()).0, 403);
    }
    let api = |seat: bool| {
        use std::io::Write as _;
        use std::process::Stdio;
        let mut command = sandbox.command(&["api", "--do", "machine"]);
        if seat {
            command.env("FACTORY_SEAT", "x");
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A refused caller may be gone before the body is written.
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(remove.to_string().as_bytes());
        child.wait_with_output().unwrap()
    };
    let output = api(true);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(text(&output).contains("person"), "{}", text(&output));
    assert_eq!(list(), before);

    ok(remove);
    assert!(hub.machine("far").is_none());
    assert!(stored(&sandbox)["machines"]["far"].is_null());
    assert!(fs::read_to_string(sandbox.root.join("calls"))
        .unwrap()
        .contains("-O exit -- far"));
}

/// Kills what a timed-out check could leave behind, when the test fails too.
#[cfg(unix)]
struct Leftovers {
    pids: PathBuf,
    bystander: std::process::Child,
}

#[cfg(unix)]
impl Leftovers {
    fn recorded(&self) -> Vec<String> {
        let said = fs::read_to_string(&self.pids).unwrap_or_default();
        said.split_whitespace().map(str::to_string).collect()
    }
}

#[cfg(unix)]
impl Drop for Leftovers {
    fn drop(&mut self) {
        for pid in self.recorded() {
            let _ = Command::new("kill")
                .args(["-s", "KILL", &pid])
                .stderr(std::process::Stdio::null())
                .status();
        }
        let _ = self.bystander.kill();
        let _ = self.bystander.wait();
    }
}

/// Still there and not only waiting to be reaped.
#[cfg(unix)]
fn running(pid: &str) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&output.stdout);
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

#[cfg(unix)]
#[test]
fn machine_timed_out_check_of_this_computer_leaves_nothing_running() {
    let sandbox = Sandbox::new("stuck");
    sandbox.ok(&["machine", "add", "far", "far"]);
    let hub = Hub::start(&sandbox);
    eventually("the first round", || {
        hub.state("") == "online" && hub.state("far") == "online"
    });
    let before = hub.machine("").unwrap();

    let shell = sandbox.root.join("shell");
    let quick = fs::read_to_string(&shell).unwrap();
    let pids = sandbox.root.join("pids");
    // The stand-in, a child that ignores what can be ignored, and its child.
    write_program(
        &shell,
        &format!(
            "#!/bin/sh\n[ \"$2\" = 'exec sh -s' ] || exec /bin/sh \"$@\"\npids='{}'\n\
             echo $$ >>\"$pids\"\n\
             sh -c 'trap \"\" TERM HUP INT; echo $$ >>\"$0\"; sleep 120 & echo $! >>\"$0\"; wait' \"$pids\" &\n\
             wait\n",
            pids.display()
        ),
    );
    let left = Leftovers {
        pids,
        bystander: Command::new("sleep").arg("120").spawn().unwrap(),
    };
    // The hub makes the page key when it first judges a request.
    assert_eq!(hub.post("", json!({"to": "check", "name": ""})).0, 403);
    let (status, said) = hub.act(&sandbox, json!({"to": "check", "name": "far"}));
    assert_eq!(status, 200, "{said}");
    eventually("the check times out", || {
        hub.machine("").unwrap()["problem"] == "the check did not finish within 25 s"
    });

    let recorded = left.recorded();
    assert_eq!(recorded.len(), 3, "{recorded:?}");
    let stopped = std::time::Instant::now();
    while recorded.iter().any(|pid| running(pid)) {
        let alive: Vec<_> = recorded.iter().filter(|pid| running(pid)).collect();
        assert!(
            stopped.elapsed() < std::time::Duration::from_secs(1),
            "left running: {alive:?} of {recorded:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(running(&left.bystander.id().to_string()));
    let after = hub.machine("").unwrap();
    assert_eq!(after["tools"], before["tools"]);
    assert_eq!(after["old"], true);

    write_program(&shell, &quick);
    let (status, said) = hub.act(&sandbox, json!({"to": "check", "name": ""}));
    assert_eq!(status, 200, "{said}");
    eventually("a later round", || hub.machine("").unwrap()["old"] == false);
    assert_eq!(hub.state(""), "online");
}

#[cfg(unix)]
#[test]
fn unlock_over_a_connection() {
    use std::os::unix::fs::PermissionsExt as _;
    let sandbox = Sandbox::new("unlock");
    let hub = Hub::start(&sandbox);
    let own = hub.address.to_string();
    let head = |method: &str, host: &str, origin: &str, more: &str| {
        format!(
            "{method} /api/do/unlock HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\
             Content-Type: application/json\r\n{more}"
        )
    };
    let origin = format!("http://{own}");
    let body = r##"{"place": "#/needs"}"##;
    let opened = sandbox.root.join("opened");
    let door = sandbox.home().join("state/open.html");
    let evil = format!("evil.example:{}", hub.address.port());
    let second = format!("Host: {own}\r\n");
    for (head, body, status) in [
        (head("POST", &evil, &origin, ""), body, 403),
        (
            head("POST", &evil, &format!("http://{evil}"), ""),
            body,
            403,
        ),
        (head("POST", &own, "http://evil.example", ""), body, 403),
        (head("POST", &own, "null", ""), body, 403),
        (head("POST", &own, &origin, &second), body, 400),
        (
            head("POST", &own, &origin, "Content-Type: text/plain\r\n"),
            body,
            400,
        ),
        (head("GET", &own, &origin, ""), "", 404),
        (head("PUT", &own, &origin, ""), body, 405),
        (head("OPTIONS", &own, &origin, ""), "", 405),
    ] {
        let (got, said) = hub.send(&head, body);
        assert_eq!(got, status, "{head}{said}");
        assert!(!opened.exists() && !door.exists(), "{head}");
    }
    // Refused by the length it gives, before any of it is read.
    let large = head("POST", &own, &origin, "Content-Length: 262145\r\n");
    assert_eq!(hub.request(&format!("{large}\r\n")).0, 413);
    assert!(!opened.exists() && !door.exists());

    let (status, first) = hub.send(&head("POST", &own, &origin, ""), body);
    assert_eq!((status, &first), (200, &json!({"opened": "now"})));
    let (status, second) = hub.send(&head("POST", &own, &origin, ""), body);
    assert_eq!((status, &second), (200, &json!({"opened": "before"})));
    let arguments = fs::read_to_string(&opened).unwrap();
    assert_eq!(arguments, format!("{}\n", door.display()));
    let mode = fs::metadata(&door).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0);

    // The key is in its own file and the private one, and nowhere else: not
    // in the log, the events, or what the opener was given.
    let key = fs::read_to_string(sandbox.home().join("state/page.key")).unwrap();
    assert!(fs::read_to_string(&door)
        .unwrap()
        .contains(&format!("\"{origin}/#key={key}&place=/needs\"")));
    assert_eq!(holders_of(&sandbox, &key), ["open.html", "page.key"]);
}

/// The names of the files in the sandbox that hold `key`.
#[cfg(unix)]
fn holders_of(sandbox: &Sandbox, key: &str) -> Vec<String> {
    let mut folders = vec![sandbox.root.clone()];
    let mut holders = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            } else if fs::read(entry.path())
                .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(key))
            {
                holders.push(entry.file_name().into_string().unwrap());
            }
        }
    }
    holders.sort_unstable();
    holders
}

/// Ask `hub` to unlock, as a page at `host` does, and give the address that
/// the browser is sent to, up to the key.
#[cfg(unix)]
fn sent_to(sandbox: &Sandbox, hub: &Hub, host: &str) -> String {
    let head = format!(
        "POST /api/do/unlock HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n\
         Content-Type: application/json\r\n"
    );
    let said = hub.send(&head, "{}");
    assert_eq!(said, (200, json!({"opened": "now"})));
    let page = fs::read_to_string(sandbox.home().join("state/open.html")).unwrap();
    let (_, address) = page.split_once("location.replace(\"").unwrap();
    address.split_once("#key=").unwrap().0.to_string()
}

/// The addresses of `localhost` here.
#[cfg(unix)]
fn localhost() -> Vec<std::net::IpAddr> {
    use std::net::ToSocketAddrs as _;
    let all = ("localhost", 0).to_socket_addrs().unwrap();
    let mut all: Vec<_> = all.map(|address| address.ip()).collect();
    all.sort_unstable();
    all.dedup();
    all.retain(|ip| free_port(*ip).is_ok());
    assert!(!all.is_empty());
    all
}

/// An address of `own` that is free, while someone else listens on its port at
/// every other address of `localhost`.
#[cfg(unix)]
fn beside_others(own: std::net::IpAddr) -> (std::net::SocketAddr, Vec<std::net::TcpListener>) {
    loop {
        let address = free_port(own).unwrap();
        let others: std::io::Result<Vec<_>> = localhost()
            .into_iter()
            .filter(|other| *other != own)
            .map(|other| std::net::TcpListener::bind((other, address.port())))
            .collect();
        if let Ok(others) = others {
            return (address, others);
        }
    }
}

/// `localhost` can be two addresses, and the hub listens at one. Another
/// account can listen at the other, and a browser may try that one first.
#[cfg(unix)]
#[test]
fn unlock_leads_to_the_listening_address_of_localhost() {
    for (n, own) in localhost().into_iter().enumerate() {
        let sandbox = Sandbox::new(&format!("localhost-{n}"));
        let (address, others) = beside_others(own);
        let port = address.port().to_string();
        let more = ["--host", "localhost", "--port", &port];
        let hub = Hub::serve(&sandbox, &more, || Some(address));
        let host = format!("localhost:{port}");
        let to = sent_to(&sandbox, &hub, &host);
        assert_eq!(to, format!("http://{address}/"));
        drop(others);
    }
}

#[cfg(unix)]
#[test]
fn unlock_leads_to_the_port_the_system_chose() {
    let sandbox = Sandbox::new("port-zero");
    let log = sandbox.root.join("log");
    let hub = Hub::serve(&sandbox, &["--host", "127.0.0.1", "--port", "0"], || {
        let said = fs::read_to_string(&log).ok()?;
        let (_, rest) = said.split_once("hub: http://")?;
        let address: std::net::SocketAddr = rest.split_once("/\n")?.0.parse().ok()?;
        assert_ne!(address.port(), 0, "{said}");
        Some(address)
    });
    let to = sent_to(&sandbox, &hub, &hub.address.to_string());
    assert_eq!(to, format!("http://{}/", hub.address));
}

/// The hub that `factory daemon start` leaves running. Ends the hubs of its
/// home, when the test fails too.
#[cfg(unix)]
struct Daemon<'a> {
    sandbox: &'a Sandbox,
}

#[cfg(unix)]
impl<'a> Daemon<'a> {
    fn new(sandbox: &'a Sandbox, settings: Value) -> Self {
        sandbox.stand_ins();
        sandbox.configure(settings);
        Self { sandbox }
    }

    fn run(&self, args: &[&str]) -> Output {
        self.sandbox.hub_command(args).output().unwrap()
    }

    fn pid_file(&self) -> PathBuf {
        self.sandbox.home().join("state/hub.pid")
    }

    /// The hubs that still run in this home: the record is locked, and the
    /// process is the binary of this sandbox. A number alone can be anyone's.
    fn left(&self) -> Vec<String> {
        let hubs = self.sandbox.home().join("state/hubs");
        let serve = format!("{} serve", self.sandbox.program.display());
        fs::read_dir(hubs)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                fs::File::open(entry.path()).is_ok_and(|record| {
                    matches!(record.try_lock_shared(), Err(fs::TryLockError::WouldBlock))
                })
            })
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                Some(name.strip_suffix(".json")?.to_string())
            })
            .filter(|pid| {
                Command::new("ps")
                    .args(["-ww", "-o", "args=", "-p", pid])
                    .output()
                    .is_ok_and(|said| {
                        String::from_utf8_lossy(&said.stdout)
                            .trim()
                            .starts_with(&serve)
                    })
            })
            .collect()
    }

    fn start(&self) -> Value {
        let output = self.run(&["--json", "daemon", "start"]);
        assert!(output.status.success(), "{}", text(&output));
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// The exit code and what it says.
    fn status(&self) -> (Option<i32>, Value) {
        let output = self.run(&["--json", "daemon", "status"]);
        let said = serde_json::from_slice(&output.stdout).unwrap();
        (output.status.code(), said)
    }

    /// Exit 1, no address of anyone, and no daemon left behind.
    fn start_fails(&self) -> String {
        let output = self.run(&["daemon", "start"]);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(1), "{said}");
        assert!(!said.contains("http://"), "{said}");
        assert!(!self.pid_file().exists(), "{said}");
        said
    }
}

#[cfg(unix)]
impl Drop for Daemon<'_> {
    fn drop(&mut self) {
        let _ = self.run(&["daemon", "stop"]);
        for pid in self.left() {
            let _ = Command::new("kill")
                .args(["-s", "KILL", &pid])
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
}

/// The addresses with a listening socket of process `pid`, by the system.
#[cfg(unix)]
fn sockets(pid: &Value) -> Vec<String> {
    let output = Command::new("lsof")
        .args(["-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-Fn", "-p"])
        .arg(pid.to_string())
        .output();
    // Not every system has it; the connection then has to do.
    let Ok(output) = output else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix('n').map(str::to_string))
        .collect()
}

/// Whether what listens at `address` is a hub.
#[cfg(unix)]
fn hub_answers(address: &str) -> bool {
    use std::io::{Read as _, Write as _};
    let Ok(mut stream) = std::net::TcpStream::connect(address) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let head = format!("GET /healthz HTTP/1.1\r\nHost: {address}\r\n\r\n");
    let mut said = String::new();
    stream.write_all(head.as_bytes()).is_ok()
        && stream.read_to_string(&mut said).is_ok()
        && said.contains(" 200 ")
}

#[cfg(unix)]
#[test]
fn daemon_start_and_status_show_where_the_hub_listens() {
    let mut hosts = vec!["127.0.0.1"];
    if free_port("::1".parse().unwrap()).is_ok() {
        hosts.push("::1");
    }
    for host in hosts {
        for chosen in [true, false] {
            let sandbox = Sandbox::new("where");
            let free = free_port(host.parse().unwrap()).unwrap();
            let port = if chosen { free.port() } else { 0 };
            let daemon = Daemon::new(&sandbox, json!({"host": host, "port": port}));
            let started = daemon.start();
            let address = started["address"].as_str().unwrap().to_string();
            let parsed: std::net::SocketAddr = address.parse().unwrap();
            assert_eq!(parsed.ip(), free.ip(), "{started}");
            assert_ne!(parsed.port(), 0, "{started}");
            assert!(!chosen || parsed == free, "{started}");
            assert_eq!(started["url"], format!("http://{address}/"));
            assert_eq!(started["reachable"], true);
            assert_eq!(started["running"], true);
            // The settings, as before.
            assert_eq!(
                (&started["host"], &started["port"]),
                (&json!(host), &json!(port))
            );
            assert!(hub_answers(&address));
            let sockets = sockets(&started["pid"]);
            assert!(
                sockets.is_empty() || sockets == [address.clone()],
                "{sockets:?}"
            );
            assert_eq!(daemon.status(), (Some(0), started.clone()));
            // The line `factory serve` prints.
            let log = fs::read_to_string(started["log"].as_str().unwrap()).unwrap();
            assert!(log.contains(&format!("hub: http://{address}/\n")), "{log}");

            // Settings changed while it runs do not move it.
            let other = free_port(host.parse().unwrap()).unwrap().port();
            sandbox.configure(json!({"host": "localhost", "port": other}));
            for said in [daemon.start(), daemon.status().1] {
                assert_eq!(said["address"], started["address"], "{said}");
                assert_eq!(said["url"], started["url"], "{said}");
                assert_eq!(said["pid"], started["pid"], "{said}");
                assert_eq!(said["reachable"], true, "{said}");
                assert_eq!(said["port"], other, "{said}");
            }
            assert!(daemon.run(&["daemon", "stop"]).status.success());
            let (code, stopped) = daemon.status();
            assert_eq!(code, Some(1), "{stopped}");
            assert_eq!(stopped["address"], Value::Null, "{stopped}");
            assert_eq!(stopped["reachable"], false, "{stopped}");
        }
    }
}

#[cfg(unix)]
#[test]
fn daemon_start_fails_when_another_program_has_the_port() {
    let sandbox = Sandbox::new("taken");
    let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
    let daemon = Daemon::new(&sandbox, json!({"port": address.port()}));
    // An earlier hub names the same address in the log.
    daemon.start();
    assert!(daemon.run(&["daemon", "stop"]).status.success());
    let other = std::net::TcpListener::bind(address).unwrap();
    let said = daemon.start_fails();
    assert!(said.contains("in use"), "{said}");
    let (code, status) = daemon.status();
    assert_eq!(code, Some(1), "{status}");
    assert_eq!(status["address"], Value::Null, "{status}");
    release(other, address);
    assert_eq!(daemon.start()["address"], address.to_string());
}

#[cfg(unix)]
#[test]
fn daemon_start_fails_when_the_hub_cannot_say_where_it_listens() {
    let sandbox = Sandbox::new("mute");
    let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
    let daemon = Daemon::new(&sandbox, json!({"port": address.port()}));
    let state = sandbox.home().join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("hubs"), "").unwrap();
    let said = daemon.start_fails();
    assert!(said.contains("state/hubs"), "{said}");
    assert!(std::net::TcpStream::connect(address).is_err());
}

#[cfg(unix)]
#[test]
fn daemon_started_twice_at_once_is_one_hub() {
    let sandbox = Sandbox::new("twice");
    let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
    let daemon = Daemon::new(&sandbox, json!({"port": address.port()}));
    let starts: Vec<_> = (0..4)
        .map(|_| {
            sandbox
                .hub_command(&["--json", "daemon", "start"])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let outputs: Vec<_> = starts
        .into_iter()
        .map(|start| start.wait_with_output().unwrap())
        .collect();
    let (code, status) = daemon.status();
    assert_eq!(code, Some(0), "{status}");
    for output in outputs {
        assert!(output.status.success(), "{}", text(&output));
        let said: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(said["pid"], status["pid"], "{said}");
        assert_eq!(said["address"], address.to_string(), "{said}");
    }
    assert!(daemon.run(&["daemon", "stop"]).status.success());
    assert!(std::net::TcpStream::connect(address).is_err());
}

#[cfg(unix)]
#[test]
fn daemon_without_a_known_address_shows_the_settings_and_says_so() {
    let sandbox = Sandbox::new("unknown");
    let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
    let daemon = Daemon::new(&sandbox, json!({"port": address.port()}));
    let started = daemon.start();
    let pid = &started["pid"];
    fs::remove_file(sandbox.home().join(format!("state/hubs/{pid}.json"))).unwrap();
    let (code, status) = daemon.status();
    assert_eq!(code, Some(0), "{status}");
    assert_eq!(status["address"], Value::Null, "{status}");
    assert_eq!(status["url"], format!("http://{address}/"));
    assert_eq!(status["reachable"], true, "{status}");
    for verb in ["start", "status"] {
        let output = daemon.run(&["daemon", verb]);
        assert!(output.status.success(), "{}", text(&output));
        assert!(
            text(&output).contains("from the settings"),
            "{}",
            text(&output)
        );
    }
}

/// The process numbers in `state/hubs`.
#[cfg(unix)]
fn recorded(sandbox: &Sandbox) -> Vec<String> {
    fs::read_dir(sandbox.home().join("state/hubs"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .map(|name| name.trim_end_matches(".json").to_string())
        .collect()
}

#[cfg(unix)]
#[test]
fn daemon_start_leaves_a_hub_run_by_hand_at_that_address_alone() {
    for host in ["127.0.0.1", "localhost"] {
        let sandbox = Sandbox::new("by-hand");
        let free = free_port("127.0.0.1".parse().unwrap()).unwrap();
        let log = sandbox.root.join("log");
        let port = free.port().to_string();
        let hub = Hub::serve(&sandbox, &["--host", host, "--port", &port], || {
            let said = fs::read_to_string(&log).ok()?;
            let (_, rest) = said.split_once("hub: http://")?;
            rest.split_once("/\n")?.0.parse().ok()
        });
        let address = hub.address.to_string();
        let daemon = Daemon::new(&sandbox, json!({"host": host, "port": free.port()}));
        let before = daemon.status();
        for (code, said) in [before, (Some(1), daemon.start()), daemon.status()] {
            assert_eq!(code, Some(1), "{said}");
            assert_eq!(said["address"], address, "{said}");
            assert_eq!(said["url"], format!("http://{address}/"));
            assert_eq!(said["reachable"], true, "{said}");
            assert_eq!(said["running"], false, "{said}");
            assert_eq!(said["pid"], Value::Null, "{said}");
        }
        let said = text(&daemon.run(&["daemon", "start"]));
        assert!(
            said.contains("already runs") && !said.contains("pid"),
            "{said}"
        );
        assert!(!daemon.pid_file().exists());
        assert_eq!(recorded(&sandbox), [hub.child.id().to_string()]);
        assert!(daemon.run(&["daemon", "stop"]).status.success());
        assert!(hub_answers(&address));
    }
}

#[cfg(unix)]
#[test]
fn daemon_is_not_hidden_by_a_hub_run_by_hand_on_another_port() {
    let sandbox = Sandbox::new("beside");
    let hub = Hub::start(&sandbox);
    let own = free_port("127.0.0.1".parse().unwrap()).unwrap();
    let daemon = Daemon::new(&sandbox, json!({"port": own.port()}));
    assert_eq!(daemon.status().1["address"], Value::Null);
    let started = daemon.start();
    assert_eq!(started["address"], own.to_string(), "{started}");
    assert_eq!(daemon.status(), (Some(0), started));
    // Not even when the settings now name the other one.
    sandbox.configure(json!({"port": hub.address.port()}));
    assert_eq!(daemon.status().1["address"], own.to_string());
    sandbox.configure(json!({"port": own.port()}));
    assert!(daemon.run(&["daemon", "stop"]).status.success());
    assert_eq!(daemon.status().1["address"], Value::Null);
    assert!(hub_answers(&hub.address.to_string()));
}

#[cfg(unix)]
impl Daemon<'_> {
    fn door(&self) -> PathBuf {
        self.sandbox.home().join("state/open.html")
    }

    /// Where the private file sends the browser, all of it.
    fn destination(&self) -> String {
        let page = fs::read_to_string(self.door()).unwrap();
        let (_, rest) = page.split_once("location.replace(\"").unwrap();
        rest.split_once("\")").unwrap().0.to_string()
    }

    /// The page key, which `output` must not have. Never shown when it does.
    fn key_not_in(&self, output: &Output) -> String {
        let key = fs::read_to_string(self.sandbox.home().join("state/page.key")).unwrap();
        assert_eq!(key.len(), 64);
        for (name, bytes) in [("stdout", &output.stdout), ("stderr", &output.stderr)] {
            let leaked = String::from_utf8_lossy(bytes).contains(&key);
            assert!(!leaked, "the key is in {name}");
        }
        key
    }

    /// `factory open` and `factory open --print` lead to `address` with the
    /// key, which is nowhere else.
    fn opens(&self, address: &str) {
        let calls = self.sandbox.root.join("opened");
        for print in [false, true] {
            let _ = fs::remove_file(self.door());
            let _ = fs::remove_file(&calls);
            let output = self.run(if print {
                &["open", "--print"]
            } else {
                &["open"]
            });
            let key = self.key_not_in(&output);
            let said = text(&output);
            assert!(output.status.success(), "{said}");
            let sent = self.destination() == format!("http://{address}/#key={key}");
            assert!(sent, "not sent to {address}");
            let door = self.door().display().to_string();
            if print {
                assert_eq!(String::from_utf8_lossy(&output.stdout), format!("{door}\n"));
                assert!(!calls.exists());
            } else {
                assert!(said.contains(&format!("dashboard: http://{address}/\n")));
                assert_eq!(fs::read_to_string(&calls).unwrap(), format!("{door}\n"));
            }
            assert_eq!(holders_of(self.sandbox, &key), ["open.html", "page.key"]);
        }
    }

    /// Exit 1, no opener started, private file not written.
    fn sends_nothing(&self, args: &[&str]) -> String {
        let _ = fs::remove_file(self.door());
        let calls = self.sandbox.root.join("opened");
        let _ = fs::remove_file(&calls);
        let output = self.run(args);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(1), "{said}");
        assert!(!said.contains("http://"), "{said}");
        assert!(!self.door().exists() && !calls.exists(), "{said}");
        said
    }
}

/// Someone else has the port at the other address of `localhost`, and the
/// system gives the hub the one that is left.
#[cfg(unix)]
#[test]
fn open_leads_to_the_listening_address_of_localhost() {
    for own in localhost() {
        let sandbox = Sandbox::new("open-local");
        let (address, others) = beside_others(own);
        let settings = json!({"host": "localhost", "port": address.port()});
        let daemon = Daemon::new(&sandbox, settings);
        daemon.opens(&address.to_string());
        let pid = daemon.status().1["pid"].clone();
        let sockets = sockets(&pid);
        assert!(
            sockets.is_empty() || sockets == [address.to_string()],
            "{sockets:?}"
        );
        drop(others);
    }
}

#[cfg(unix)]
#[test]
fn open_leads_to_the_listening_address_of_an_ip_host() {
    for host in ["127.0.0.1", "::1"] {
        let Ok(address) = free_port(host.parse().unwrap()) else {
            continue;
        };
        let sandbox = Sandbox::new("open-ip");
        let daemon = Daemon::new(&sandbox, json!({"host": host, "port": address.port()}));
        daemon.opens(&address.to_string());
        // The settings change, the hub does not.
        let other = free_port("127.0.0.1".parse().unwrap()).unwrap().port();
        sandbox.configure(json!({"host": "localhost", "port": other}));
        daemon.opens(&address.to_string());
    }
    let sandbox = Sandbox::new("open-zero");
    let daemon = Daemon::new(&sandbox, json!({"port": 0}));
    let address = daemon.start()["address"].as_str().unwrap().to_string();
    assert!(!address.ends_with(":0"), "{address}");
    daemon.opens(&address);
}

#[cfg(unix)]
#[test]
fn open_leads_to_a_hub_run_by_hand_at_that_address() {
    let sandbox = Sandbox::new("open-hand");
    let hub = Hub::start(&sandbox);
    let daemon = Daemon::new(&sandbox, json!({"port": hub.address.port()}));
    daemon.opens(&hub.address.to_string());
    assert_eq!(recorded(&sandbox), [hub.child.id().to_string()]);
    assert!(!daemon.pid_file().exists());
}

#[cfg(unix)]
#[test]
fn open_sends_nothing_to_a_program_that_has_the_port() {
    let sandbox = Sandbox::new("open-taken");
    let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
    let daemon = Daemon::new(&sandbox, json!({"port": address.port()}));
    let other = std::net::TcpListener::bind(address).unwrap();
    for args in [["open"].as_slice(), &["open", "--print"]] {
        let said = daemon.sends_nothing(args);
        assert!(said.contains("in use"), "{said}");
    }
    release(other, address);
    daemon.opens(&address.to_string());

    // The hub is killed, and another program takes its address.
    let pid = daemon.status().1["pid"].to_string();
    let killed = Command::new("kill").args(["-s", "KILL", &pid]).status();
    assert!(killed.unwrap().success());
    let mut other = None;
    eventually("the address is free", || {
        other = std::net::TcpListener::bind(address).ok();
        other.is_some()
    });
    assert_eq!(recorded(&sandbox), [pid.as_str()]);
    for args in [["open"].as_slice(), &["open", "--print"]] {
        daemon.sends_nothing(args);
    }
    // The number of the hub is now that of a program that is no hub.
    let mut stranger = Command::new("sleep").arg("120").spawn().unwrap();
    let hubs = sandbox.home().join("state/hubs");
    fs::write(daemon.pid_file(), stranger.id().to_string()).unwrap();
    fs::write(
        hubs.join(format!("{}.json", stranger.id())),
        json!({"address": address}).to_string(),
    )
    .unwrap();
    let said = daemon.sends_nothing(&["open"]);
    assert!(said.contains("in use"), "{said}");
    // With the port free again, it leads to a new hub.
    fs::write(daemon.pid_file(), stranger.id().to_string()).unwrap();
    release(other, address);
    daemon.opens(&address.to_string());
    assert_ne!(
        daemon.status().1["pid"].to_string(),
        stranger.id().to_string()
    );
    assert!(running(&stranger.id().to_string()));
    let _ = stranger.kill();
    let _ = stranger.wait();
}

/// A program the hub was just starting has the lock of its record too, so the
/// lock can outlive the hub. Here this test keeps it.
#[cfg(unix)]
#[test]
fn open_sends_nothing_to_the_address_of_an_ended_hub_whose_record_is_still_locked() {
    let taken = |address: std::net::SocketAddr| {
        let mut other = None;
        eventually("the address is free", || {
            other = std::net::TcpListener::bind(address).ok();
            other.is_some()
        });
        other.unwrap()
    };
    for by_hand in [false, true] {
        let sandbox = Sandbox::new("open-locked");
        let mut hub = by_hand.then(|| Hub::start(&sandbox));
        let address = match &hub {
            Some(hub) => hub.address,
            None => free_port("127.0.0.1".parse().unwrap()).unwrap(),
        };
        let daemon = Daemon::new(&sandbox, json!({"port": address.port()}));
        daemon.opens(&address.to_string());
        let [pid] = recorded(&sandbox).try_into().unwrap();
        let record = sandbox.home().join(format!("state/hubs/{pid}.json"));
        let lock = fs::File::open(&record).unwrap();
        match &mut hub {
            // Not waited for, so its process number is still in use.
            Some(hub) => hub.child.kill().unwrap(),
            None => {
                let killed = Command::new("kill").args(["-s", "KILL", &pid]).status();
                assert!(killed.unwrap().success());
            }
        }
        lock.lock().unwrap();
        let other = taken(address);
        let refuses = || {
            assert_eq!(daemon.status().1["address"], Value::Null);
            for args in [["open"].as_slice(), &["open", "--print"]] {
                let said = daemon.sends_nothing(args);
                assert!(said.contains("in use"), "{said}");
            }
        };
        refuses();
        // Its process number now is that of a program that is no hub.
        let mut stranger = Command::new("sleep").arg("120").spawn().unwrap();
        let reused = record.with_file_name(format!("{}.json", stranger.id()));
        fs::rename(&record, &reused).unwrap();
        refuses();
        let _ = stranger.kill();
        let _ = stranger.wait();
        // With the port free again, it leads to a new hub.
        release(other, address);
        daemon.opens(&address.to_string());
        assert_eq!(daemon.status().0, Some(0));
        drop(lock);
    }
}

/// The number of the ended hub is now that of a hub of another home: the same
/// program with the same command line. Neither a silent program at the old
/// address nor one that repeats what it hears is the hub.
#[cfg(unix)]
#[test]
fn open_sends_nothing_when_the_hub_of_another_home_has_the_number_of_the_ended_one() {
    use std::io::{Read as _, Write as _};
    // Side by side: each waits as long as a start may take.
    let refuses = |echo: bool| {
        let sandbox = Sandbox::new("open-reused");
        let address = free_port("127.0.0.1".parse().unwrap()).unwrap();
        let daemon = Daemon::new(&sandbox, json!({"port": address.port()}));
        let pid = daemon.start()["pid"].to_string();
        let record = sandbox.home().join(format!("state/hubs/{pid}.json"));
        let lock = fs::File::open(&record).unwrap();
        assert!(daemon.run(&["daemon", "stop"]).status.success());
        lock.lock().unwrap();
        let other = std::net::TcpListener::bind(address).unwrap();
        if echo {
            let other = other.try_clone().unwrap();
            // Ends with the test program.
            std::thread::spawn(move || {
                for stream in other.incoming().flatten() {
                    std::thread::spawn(move || {
                        let mut stream = stream;
                        let mut heard = [0; 4096];
                        while let Ok(count @ 1..) = stream.read(&mut heard) {
                            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
                            let _ = stream.write_all(&heard[..count]);
                        }
                    });
                }
            });
        }

        let elsewhere = Sandbox::new("open-elsewhere");
        let neighbour = Daemon::new(&elsewhere, json!({"port": 0}));
        let started = neighbour.start();
        let reused = started["pid"].to_string();
        fs::rename(&record, record.with_file_name(format!("{reused}.json"))).unwrap();
        // Looked for as a hub run by hand, and as the daemon.
        for as_daemon in [false, true] {
            for args in [["open"].as_slice(), &["open", "--print"]] {
                if as_daemon {
                    fs::write(daemon.pid_file(), &reused).unwrap();
                }
                assert_eq!(daemon.status().1["address"], Value::Null);
                daemon.sends_nothing(args);
            }
        }
        // It is not the daemon of this home, so nothing here may stop it.
        fs::remove_file(daemon.pid_file()).unwrap();
        assert_eq!(neighbour.status(), (Some(0), started));
        drop(lock);
    };
    std::thread::scope(|scope| {
        for echo in [false, true] {
            scope.spawn(move || refuses(echo));
        }
    });
}

/// An opener that prints the file it is given, and one that then fails.
#[cfg(unix)]
#[test]
fn open_shows_nothing_of_what_the_opener_prints() {
    let sandbox = Sandbox::new("open-echo");
    let daemon = Daemon::new(&sandbox, json!({"port": 0}));
    let address = daemon.start()["address"].as_str().unwrap().to_string();
    daemon.opens(&address);
    for opener in ["open", "xdg-open"] {
        write_program(
            &sandbox.root.join("bin").join(opener),
            "#!/bin/sh\ncat \"$1\"\ncat \"$1\" >&2\nexit 1\n",
        );
    }
    let output = daemon.run(&["open"]);
    daemon.key_not_in(&output);
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(
        text(&output),
        format!(
            "open this file in your browser: {}\ndashboard: http://{address}/\n",
            daemon.door().display()
        )
    );
}

#[cfg(unix)]
#[test]
fn daemon_in_a_folder_with_a_space_is_found_and_stopped() {
    let mut sandbox = Sandbox::new("space");
    let folder = sandbox.root.join("Two Words");
    fs::create_dir_all(&folder).unwrap();
    let program = folder.join("factory");
    fs::copy(&sandbox.program, &program).unwrap();
    sandbox.program = program;
    let daemon = Daemon::new(&sandbox, json!({"port": 0}));
    let started = daemon.start();
    assert_eq!(started["running"], true, "{started}");
    let address = started["address"].as_str().unwrap().to_string();
    assert_eq!(daemon.status(), (Some(0), started.clone()));
    daemon.opens(&address);
    // Settings changed while it runs start no second one.
    let other = free_port("127.0.0.1".parse().unwrap()).unwrap().port();
    sandbox.configure(json!({"port": other}));
    daemon.opens(&address);
    assert_eq!(recorded(&sandbox), [started["pid"].to_string()]);
    assert!(daemon.run(&["daemon", "stop"]).status.success());
    assert!(std::net::TcpStream::connect(&address).is_err());
    assert_eq!(daemon.left(), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn open_sends_nothing_while_the_address_of_the_hub_is_not_known() {
    // Side by side: each waits as long as a start may take.
    std::thread::scope(|scope| {
        for (case, record) in [("gone", None), ("cut", Some(r#"{"address":"127.0.0.1:47"#))] {
            scope.spawn(move || {
                let sandbox = Sandbox::new(&format!("open-{case}"));
                let free = free_port("127.0.0.1".parse().unwrap()).unwrap();
                let daemon = Daemon::new(&sandbox, json!({"port": free.port()}));
                let pid = daemon.start()["pid"].clone();
                let file = sandbox.home().join(format!("state/hubs/{pid}.json"));
                match record {
                    None => fs::remove_file(&file).unwrap(),
                    // In place: the hub still holds this file.
                    Some(text) => fs::write(&file, text).unwrap(),
                }
                let said = daemon.sends_nothing(&["open"]);
                assert_eq!(said.trim_end().lines().count(), 1, "{said}");
                let stop = said.find("factory daemon stop").unwrap();
                assert!(said[stop..].contains("factory open"), "{said}");
                assert!(said.contains("restart"), "{said}");
                // Which helps.
                assert!(daemon.run(&["daemon", "stop"]).status.success());
                daemon.opens(&free.to_string());
            });
        }
        // One that is only just starting is waited for.
        scope.spawn(|| {
            let sandbox = Sandbox::new("open-late");
            let free = free_port("127.0.0.1".parse().unwrap()).unwrap();
            let daemon = Daemon::new(&sandbox, json!({"port": free.port()}));
            let pid = daemon.start()["pid"].clone();
            let file = sandbox.home().join(format!("state/hubs/{pid}.json"));
            let away = sandbox.root.join("away");
            fs::rename(&file, &away).unwrap();
            let open = sandbox.hub_command(&["open", "--print"]).spawn().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1500));
            assert!(!daemon.door().exists());
            fs::rename(&away, &file).unwrap();
            assert!(open.wait_with_output().unwrap().status.success());
            assert!(daemon
                .destination()
                .starts_with(&format!("http://{free}/#key=")));
        });
    });
}

#[cfg(unix)]
#[test]
fn open_gives_no_key_to_a_hub_beyond_this_machine() {
    let sandbox = Sandbox::new("open-wide");
    let port = free_port("0.0.0.0".parse().unwrap()).unwrap().port();
    let settings = json!({"host": "0.0.0.0", "port": port, "token": "a-token"});
    let daemon = Daemon::new(&sandbox, settings);
    for args in [["open"].as_slice(), &["open", "--print"]] {
        let output = daemon.run(args);
        let said = text(&output);
        assert!(output.status.success(), "{said}");
        assert_eq!(daemon.destination(), format!("http://0.0.0.0:{port}/"));
        let notes = String::from_utf8_lossy(&output.stderr);
        assert!(
            notes.contains("stay locked") && notes.contains("beyond this machine"),
            "{said}"
        );
        if args.len() == 2 {
            let door = format!("{}\n", daemon.door().display());
            assert_eq!(String::from_utf8_lossy(&output.stdout), door);
        }
    }
}
