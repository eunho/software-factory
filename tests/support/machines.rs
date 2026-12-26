//! Tests of `src/machines.rs`. `ssh` and every tool it would reach are
//! stand-ins in a temp folder; the network and the host's tools are never used.

use super::*;
use std::os::unix::fs::PermissionsExt as _;

struct Fake {
    root: PathBuf,
    paths: FactoryPaths,
}

impl Fake {
    fn new(home: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Short: socket paths are limited.
        let root = PathBuf::from("/tmp").join(format!("fmu-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let paths = FactoryPaths::with_home(root.join(home));
        Self { root, paths }
    }

    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// An `ssh` that logs its arguments and answers by destination.
    fn ssh(&self, limit: Duration) -> Ssh {
        let calls = self.root.join("calls");
        let asked = self.root.join("asked");
        let program = self.script(
            "ssh",
            &format!(
                r#"for word; do destination=$last; last=$word; done
case " $* " in *" -G "*)
  printf '%s\n' "$*" >>'{asked}'
  if [ -f '{stall}' ]; then exec sleep 30; fi
  case $destination in
    latejump) i=0
      while [ $i -lt 900 ]; do
        echo 'sendenv FIXTURE_00000000000000000000000000000000000000000000000000000000000000000000000000000000'
        i=$((i+1))
      done
      echo 'proxyjump relay.internal' ;;
    jumped) printf '%s\n' 'user me' 'proxyjump relay.internal' ;;
    badconfig) echo '/c: line 3: Bad configuration option: nope' >&2; exit 255 ;;
    *) echo 'user me' ;;
  esac
  exit 0 ;;
esac
printf '%s\n' "$*" >>'{calls}'
case " $* " in *" -O exit "*) exit 0 ;; esac
cat >/dev/null
case $destination in
  hang*) exec sleep 30 ;;
  unknown) printf '%s\n' 'No ED25519 host key is known for x and you have requested strict checking.' 'Host key verification failed.' >&2; exit 255 ;;
  changed) printf '%s\n' '@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @' 'Host key verification failed.' >&2; exit 255 ;;
  denied) echo 'me@denied: Permission denied (publickey).' >&2; exit 255 ;;
  down) printf 'Warning: something\nssh: connect to host down: \033[31mrefused\nmore\n' >&2; exit 255 ;;
  windows) echo "'sh' is not recognized" >&2; exit 1 ;;
  mac) printf '@factory@ %s\n' 'os Darwin' 'pm brew' 'tool brew /opt/homebrew/bin/brew' 'tool npm /opt/homebrew/bin/npm' 'tool claude /x y/bin/claude' 'auth claude no' 'tool codex /o/codex' 'auth codex unknown' end ;;
  linux) printf '@factory@ %s\n' 'os Linux' 'pm apt-get' 'tool sudo /usr/bin/sudo' 'tool cargo /home/me/.cargo/bin/cargo' 'tool gh /usr/bin/gh' 'auth gh no' 'tool codex /a$b/codex' 'auth codex no' end ;;
  bare) printf '@factory@ %s\n' 'os Linux' end ;;
  *) printf '@factory@ %s\n' 'os Linux'
     for t in factory tmux git claude codex gh; do echo "@factory@ tool $t /bin/$t"; done
     printf '@factory@ %s\n' 'version factory factory 0.1.0' 'version tmux tmux 3.5' 'version git git version 2.4' 'auth claude yes' 'auth codex yes' 'auth gh yes' end ;;
esac"#,
                calls = calls.display(),
                asked = asked.display(),
                stall = self.root.join("stall").display()
            ),
        );
        Ssh {
            program: program.into(),
            limit,
        }
    }

    fn add(&self, destination: &str) {
        let name = destination.replace(['@', '.'], "-");
        add(&self.paths, &name, destination).unwrap();
    }

    fn calls(&self) -> Vec<String> {
        self.log("calls")
    }

    fn log(&self, name: &str) -> Vec<String> {
        fs::read_to_string(self.root.join(name))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn check(&self, limit: Duration) -> CheckReport {
        check_with(&self.paths, &self.ssh(limit), None).unwrap()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const LONG: Duration = Duration::from_secs(20);

fn one<'a>(report: &'a CheckReport, name: &str) -> &'a MachineReport {
    report.machines.iter().find(|m| m.name == name).unwrap()
}

fn fix<'a>(machine: &'a MachineReport, tool: &str) -> Option<&'a str> {
    let tool = machine.tools.iter().find(|t| t.name == tool).unwrap();
    tool.fix.as_deref()
}

#[test]
fn every_call_is_batch_strict_shared_and_ends_options_before_the_destination() {
    let fake = Fake::new("home");
    fake.add("good");
    assert!(fake.check(LONG).ok);
    assert!(fake.check(LONG).ok);
    let calls = fake.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[0], calls[1],
        "the second check shares the first's socket"
    );
    for wanted in [
        "-T -a -x ",
        "-o BatchMode=yes ",
        "-o ConnectTimeout=10 ",
        "-o StrictHostKeyChecking=yes ",
        "-o ForwardAgent=no ",
        "-o ForwardX11=no ",
        "-o ClearAllForwardings=yes ",
        "-o ControlMaster=auto -o ControlPersist=300 -S ",
        " -- good sh -s",
    ] {
        assert!(calls[0].contains(wanted), "{wanted}: {}", calls[0]);
    }
    // The settings are asked for first, with the options of the connection.
    let asked = fake.log("asked");
    assert_eq!(asked[0], calls[0].replace(" -- good", " -G -- good"));
    let folder = fake.paths.home.join("ssh");
    assert!(calls[0].contains(&format!("-S {}/", folder.display())));
    let mode = fs::metadata(&folder).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    remove_with(&fake.paths, &fake.ssh(LONG), "good").unwrap();
    let closed = fake.calls().pop().unwrap();
    assert!(closed.ends_with(" -O exit -- good"), "{closed}");
}

#[test]
fn a_machine_behind_a_jump_host_is_refused_before_connecting() {
    let fake = Fake::new("home");
    for destination in ["jumped", "latejump", "badconfig", "good"] {
        fake.add(destination);
    }
    let report = fake.check(LONG);
    assert!(!report.ok);
    let jumped = one(&report, "jumped");
    assert!(
        !jumped.reachable && jumped.state == "jump-host",
        "{jumped:?}"
    );
    assert!(jumped.problem.as_deref().unwrap().contains("ProxyJump"));
    assert!(jumped.fix.is_some());
    // Settings longer than any one report are still read to the end.
    assert_eq!(one(&report, "latejump").state, "jump-host");
    assert!(!render_check(&report).contains("relay.internal"));
    // Settings that cannot be read are not taken to be free of a jump.
    let bad = one(&report, "badconfig");
    assert!(bad
        .problem
        .as_deref()
        .unwrap()
        .contains("Bad configuration"));
    assert!(one(&report, "good").ok);
    let calls = fake.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].ends_with(" -- good sh -s"), "{calls:?}");
}

#[test]
fn each_failure_to_connect_has_its_own_message() {
    let fake = Fake::new("home");
    for destination in ["unknown", "changed", "denied", "down", "windows", "good"] {
        fake.add(destination);
    }
    let report = fake.check(LONG);
    assert!(!report.ok);
    let unknown = one(&report, "unknown");
    assert_eq!(unknown.state, "unknown-host-key");
    let how = unknown.fix.as_deref().unwrap();
    assert!(
        how.contains("`ssh unknown`") && how.contains("fingerprint"),
        "{how}"
    );
    let changed = one(&report, "changed");
    assert_eq!(changed.state, "changed-host-key");
    assert!(changed
        .fix
        .as_deref()
        .unwrap()
        .contains("verify the machine"));
    let denied = one(&report, "denied");
    assert!(denied.fix.as_deref().unwrap().contains("key login"));
    assert_eq!(
        one(&report, "down").problem.as_deref(),
        Some("unreachable: ssh: connect to host down: [31mrefused")
    );
    let windows = one(&report, "windows");
    assert!(windows.reachable && windows.state == "not-checkable");
    assert!(one(&report, "good").ok);
    assert!(!render_check(&report).contains('\u{1b}'));
}

#[test]
fn a_hanging_machine_costs_one_limit_and_has_its_connection_closed() {
    let fake = Fake::new("home");
    for destination in ["hang1", "hang2", "hang3", "good", "mac"] {
        fake.add(destination);
    }
    let started = Instant::now();
    let report = fake.check(Duration::from_secs(2));
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    assert!(one(&report, "good").ok);
    assert!(one(&report, "mac").reachable);
    let hung = one(&report, "hang1");
    assert!(hung
        .problem
        .as_deref()
        .unwrap()
        .contains("no answer within 2 s"));
    let closed = |call: &String| call.contains(" -O exit -- hang1");
    assert!(fake.calls().iter().any(closed), "{:?}", fake.calls());
}

#[test]
fn settings_that_time_out_close_the_connection_an_earlier_check_left() {
    let fake = Fake::new("home");
    fake.add("good");
    assert!(fake.check(LONG).ok);
    let socket = socket(&fake.paths, "good", "good").unwrap();
    fs::write(&socket, "").unwrap();
    fs::write(fake.root.join("stall"), "").unwrap();
    let report = fake.check(Duration::from_secs(2));
    let good = one(&report, "good");
    assert!(good
        .problem
        .as_deref()
        .unwrap()
        .contains("no answer within 2 s"));
    let closed = fake.calls().pop().unwrap();
    assert!(closed.ends_with(" -O exit -- good"), "{closed}");
    assert!(!socket.exists());
}

#[test]
fn homes_with_spaces_and_percents_share_and_a_long_one_says_once_that_it_cannot() {
    let fake = Fake::new("a home 100%");
    fake.add("good");
    let report = fake.check(LONG);
    assert!(report.ok && report.note.is_none());
    assert!(
        fake.calls()[0].contains("a home 100%%/ssh/"),
        "{:?}",
        fake.calls()
    );

    let fake = Fake::new(&"long".repeat(30));
    fake.add("good");
    fake.add("mac");
    let report = fake.check(LONG);
    assert!(one(&report, "good").ok);
    assert!(report.note.unwrap().contains("too long"));
    for call in fake.calls() {
        assert!(call.contains("-o ControlMaster=no -S none"), "{call}");
    }
}

#[test]
fn a_stored_destination_that_breaks_the_rules_is_never_called() {
    let fake = Fake::new("home");
    fs::create_dir_all(&fake.paths.home).unwrap();
    fs::write(
        fake.paths.home.join("machines.json"),
        r#"{"machines":{"bad":{"destination":"-oProxyCommand=x"}}}"#,
    )
    .unwrap();
    let report = fake.check(LONG);
    assert_eq!(one(&report, "bad").state, "refused");
    assert!(!report.ok);
    remove(&fake.paths, "bad").unwrap();
    assert!(fake.calls().is_empty());
}

#[test]
fn each_gap_has_its_command_and_unknown_is_not_a_gap() {
    let fake = Fake::new("home");
    for destination in ["mac", "linux", "bare", "good"] {
        fake.add(destination);
    }
    let report = fake.check(LONG);
    let mac = one(&report, "mac");
    assert_eq!(
        fix(mac, "tmux"),
        Some(r#"ssh -t mac 'env PATH="/opt/homebrew/bin:$PATH" brew install tmux'"#)
    );
    assert_eq!(
        fix(mac, "claude"),
        Some(r#"ssh -t mac 'env PATH="/x y/bin:$PATH" claude auth login'"#)
    );
    assert_eq!(fix(mac, "codex"), None);
    // No cargo there: its installer comes first.
    assert_eq!(
        fix(mac, "factory"),
        Some(
            r#"ssh -t mac 'curl --proto '\''=https'\'' --tlsv1.2 -sSf https://sh.rustup.rs | sh && "$HOME/.cargo/bin/cargo" install --locked --git https://github.com/eunho/software-factory'"#
        )
    );
    let linux = one(&report, "linux");
    assert_eq!(
        fix(linux, "git"),
        Some("ssh -t linux 'sudo apt-get install git'")
    );
    assert_eq!(
        fix(linux, "gh"),
        Some(r#"ssh -t linux 'env PATH="/usr/bin:$PATH" gh auth login'"#)
    );
    // A folder a shell would still read is quoted as it is.
    assert_eq!(
        fix(linux, "codex"),
        Some(r#"ssh -t linux 'env PATH='\''/a$b'\'':"$PATH" codex login --device-auth'"#)
    );
    assert!(fix(linux, "factory")
        .unwrap()
        .contains(r#"PATH="/home/me/.cargo/bin:$PATH""#));
    let bare = one(&report, "bare");
    // Without a package manager or npm there is still a command to paste.
    for name in ["tmux", "git", "gh"] {
        let command = format!(
            r#"ssh -t bare '/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)" && env PATH="/opt/homebrew/bin:/usr/local/bin:/home/linuxbrew/.linuxbrew/bin:$PATH" brew install {name}'"#
        );
        assert_eq!(fix(bare, name), Some(command.as_str()));
    }
    assert_eq!(
        fix(bare, "codex"),
        Some("ssh -t bare 'curl -fsSL https://chatgpt.com/codex/install.sh | sh'")
    );
    assert!(bare.tools.iter().all(|tool| tool.signed_in.is_none()));
    // A sign-in nobody can tell is not a failure by itself.
    let mut probe = Probe::default();
    for (tool, _) in TOOLS {
        probe
            .found
            .insert(tool.to_string(), format!("/bin/{tool}").into());
    }
    assert!(tools("h", &probe).iter().all(|tool| tool.fix.is_none()));
    for call in fake.calls() {
        assert!(call.ends_with(" sh -s"), "{call}");
        assert!(
            !call.contains("login") && !call.contains("install"),
            "{call}"
        );
    }
}

/// The printed command, run as a person pastes it, through an `ssh` whose
/// other side has none of the tool folders on its `PATH`.
#[test]
fn a_sign_in_command_runs_the_tool_from_whatever_folder_holds_it() {
    let fake = Fake::new("home");
    fake.script("near/ssh", "exec env -i PATH=/usr/bin:/bin sh -c \"$3\"");
    let path = format!("{}:/usr/bin:/bin", fake.root.join("near").display());
    let long = format!("{0}/{0}/tools$local", "n".repeat(200));
    for folder in [
        long.as_str(),
        "tools$local",
        "a \"b\"",
        "back\\slash",
        "`false`",
        "$(false)",
        "it's $HOME",
        "x y",
    ] {
        fake.script(&format!("{folder}/codex"), "echo \"ran $*\"");
        // As the other machine reports it.
        let report = format!(
            "{MARK}tool codex {}/{folder}/codex\n{MARK}end\n",
            fake.root.display()
        );
        let probe = parse(&report).unwrap();
        let command = sign_in_fix("example", "codex", &probe);
        let output = Command::new("/bin/sh")
            .args(["-c", &command])
            .env("PATH", &path)
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "ran login --device-auth\n",
            "{folder}: {command}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// The real probe finds the tool, and the printed command is run. A folder
/// with the same name less its control characters holds another program.
#[test]
fn a_sign_in_command_runs_the_program_the_check_examined() {
    let fake = Fake::new("home");
    let base = fake.root.join("base");
    fs::create_dir_all(&base).unwrap();
    for program in ["sh", "cat", "uname", "head", "grep", "od"] {
        let real = ["/bin", "/usr/bin"]
            .iter()
            .map(|folder| Path::new(folder).join(program))
            .find(|path| path.exists())
            .unwrap();
        std::os::unix::fs::symlink(real, base.join(program)).unwrap();
    }
    let program = fake.script(
        "ssh",
        &format!(
            "case \" $* \" in *\" -G \"*) exit 0 ;; esac\n\
             exec env -i HOME='{root}' PATH=\"$(cat '{root}/path')\" SHELL=/nonexistent sh -s",
            root = fake.root.display()
        ),
    );
    let ssh = Ssh {
        program: program.into(),
        limit: LONG,
    };
    fake.script("near/ssh", "exec env -i PATH=/usr/bin:/bin sh -c \"$3\"");
    let near = format!("{}:/usr/bin:/bin", fake.root.join("near").display());
    fake.add("real");
    let script = probe_script(&["/nonexistent"]);
    for folder in [
        "tools\tlocal",
        "two\nlines",
        "ends\n",
        "esc\u{1b}[31m",
        "cr\rhere",
        "100%s\t'q' \"r\" `false` \\n $HOME",
        "Jos\u{e9}",
    ] {
        let lookalike: String = folder.chars().filter(|ch| !ch.is_control()).collect();
        if lookalike != folder {
            fake.script(&format!("{lookalike}/codex"), "echo 'another program'");
        }
        fake.script(
            &format!("{folder}/codex"),
            "case \"$*\" in *--help) echo 'login status' ;; *status) exit 1 ;; \
             *) echo \"ran $*\" ;; esac",
        );
        let path = format!("{}/{folder}:{}", fake.root.display(), base.display());
        fs::write(fake.root.join("path"), path).unwrap();

        let machine = &list(&fake.paths).unwrap()[0];
        let report = check_one(&fake.paths, &ssh, machine, None, &script);
        let command = fix(&report, "codex").unwrap_or_else(|| panic!("{folder:?}: {report:?}"));
        assert!(!command.contains(char::is_control), "{command:?}");
        let output = Command::new("/bin/sh")
            .args(["-c", command])
            .env("PATH", &near)
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "ran login --device-auth\n",
            "{folder:?}: {command}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// A folder name need not be text. Not every system here can make one, so the
/// report is written by hand and `env` on the far side only says what it got.
#[test]
fn a_folder_that_is_not_utf_8_reaches_the_command_byte_for_byte() {
    let fake = Fake::new("home");
    fake.script("spy/env", "printf %s \"$1\"");
    fake.script(
        "near/ssh",
        &format!(
            "PATH='{}':/usr/bin:/bin exec /bin/sh -c \"$3\"",
            fake.root.join("spy").display()
        ),
    );
    // `/x<ff>` + `/codex`.
    let report = format!("{MARK}bytes codex 2f 78 ff 2f 63 6f 64 65 78\n{MARK}end\n");
    let command = sign_in_fix("example", "codex", &parse(&report).unwrap());
    let output = Command::new("/bin/sh")
        .args(["-c", &command])
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", fake.root.join("near").display()),
        )
        .output()
        .unwrap();
    assert!(
        output.stdout.starts_with(b"PATH=/x\xff:"),
        "{command}: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn every_package_manager_gives_a_command_with_its_own_package_names() {
    let fix_of = |found: &[&str], manager: &str, tool: &str| {
        let mut probe = Probe {
            manager: Some(manager.to_string()),
            ..Probe::default()
        };
        for name in found {
            probe
                .found
                .insert(name.to_string(), format!("/usr/bin/{name}").into());
        }
        let tools = tools("h", &probe);
        tools.into_iter().find(|t| t.name == tool).unwrap().fix
    };
    let repo = "https://cli.github.com/packages/rpm/gh-cli.repo";
    for (manager, tool, command) in [
        ("apt-get", "tmux", "sudo apt-get install tmux".to_string()),
        ("dnf", "gh", "sudo dnf install gh".to_string()),
        ("yum", "git", "sudo yum install git".to_string()),
        (
            "yum",
            "gh",
            format!("sudo yum install yum-utils && sudo yum-config-manager --add-repo {repo} && sudo yum install gh"),
        ),
        ("apk", "git", "sudo apk add git".to_string()),
        ("apk", "gh", "sudo apk add github-cli".to_string()),
        ("pacman", "tmux", "sudo pacman -S tmux".to_string()),
        ("pacman", "gh", "sudo pacman -S github-cli".to_string()),
        ("zypper", "git", "sudo zypper install git".to_string()),
        (
            "zypper",
            "gh",
            format!("sudo zypper addrepo {repo} && sudo zypper ref && sudo zypper install gh"),
        ),
        ("pkg", "gh", "sudo pkg install gh".to_string()),
    ] {
        assert_eq!(
            fix_of(&["sudo"], manager, tool),
            Some(format!("ssh -t h '{command}'")),
            "{manager} {tool}"
        );
    }
    // Without sudo: doas, else su, which root runs without being asked.
    assert_eq!(
        fix_of(&["doas"], "apk", "git").as_deref(),
        Some("ssh -t h 'doas apk add git'")
    );
    assert_eq!(
        fix_of(&[], "apk", "git").as_deref(),
        Some(r#"ssh -t h 'su -c '\''apk add git'\'''"#)
    );
}

/// The real probe, run under `env -i` with a fake home, login shell, and
/// tools. Only the few system programs the script itself needs are on `PATH`.
#[test]
fn the_probe_finds_tools_and_keeps_what_sign_in_prints_on_the_machine() {
    let fake = Fake::new("home");
    let base = fake.root.join("base");
    fs::create_dir_all(&base).unwrap();
    for program in ["sh", "cat", "uname", "head", "grep"] {
        let real = ["/bin", "/usr/bin"]
            .iter()
            .map(|folder| Path::new(folder).join(program))
            .find(|path| path.exists())
            .unwrap();
        std::os::unix::fs::symlink(real, base.join(program)).unwrap();
    }
    fake.script("profile-bin/factory", "echo 'factory 9.9'");
    fake.script(
        "profile-bin/tmux",
        "[ \"$1\" = -V ] && printf 'tmux \\0339.9\\n'",
    );
    fake.script("user/.local/bin/git", "echo 'git version 9'\necho second");
    let status = |words: &str, code: u8| {
        format!(
            "case \"$*\" in *--help) echo 'Usage: {words}' ;; \
             *) echo 'token sk-SECRET me@example.com'; echo sk-SECRET >&2; exit {code} ;; esac"
        )
    };
    fake.script("profile-bin/claude", &status("claude auth status", 0));
    fake.script("profile-bin/codex", &status("codex login status", 1));
    fake.script("user/.local/bin/gh", &status("gh auth status", 2));
    fake.script(
        "login-shell",
        "echo 'welcome to the machine'; printf 'no newline'\n. \"$HOME/.profile\"\n\
         shift; eval \"$1\"",
    );
    let profile = format!(
        "PATH=\"{}:$PATH\"; export PATH",
        fake.root.join("profile-bin").display()
    );
    fs::write(fake.root.join("user/.profile"), profile).unwrap();

    let program = fake.script(
        "ssh",
        &format!(
            "case \" $* \" in *\" -O exit \"*) exit 0 ;; esac\n\
             exec env -i HOME='{root}/user' PATH='{root}/base' SHELL=\"{root}/$(cat '{root}/shell')\" sh -s",
            root = fake.root.display()
        ),
    );
    let ssh = Ssh {
        program: program.into(),
        limit: LONG,
    };
    fake.add("real");
    let run = || {
        let paths = &fake.paths;
        let machine = &list(paths).unwrap()[0];
        let script = probe_script(&["\"$HOME/.local/bin\""]);
        check_one(paths, &ssh, machine, None, &script)
    };

    fs::write(fake.root.join("shell"), "login-shell").unwrap();
    let report = run();
    assert!(report.reachable, "{report:?}");
    let tool = |name: &str| report.tools.iter().find(|t| t.name == name).unwrap();
    assert_eq!(tool("factory").version.as_deref(), Some("factory 9.9"));
    assert_eq!(tool("tmux").version.as_deref(), Some("tmux 9.9"));
    assert_eq!(tool("git").version.as_deref(), Some("git version 9"));
    assert_eq!(tool("claude").signed_in, Some("yes"));
    assert_eq!(tool("codex").signed_in, Some("no"));
    assert_eq!(tool("gh").signed_in, Some("unknown"));
    let all = format!("{report:?}{}", serde_json::to_string(&report).unwrap());
    assert!(
        !all.contains("SECRET") && !all.contains("example.com"),
        "{all}"
    );

    // A login shell that cannot run it: plain `sh` still reports.
    fs::write(fake.root.join("shell"), "no-such-shell").unwrap();
    let report = run();
    assert!(report.reachable, "{report:?}");
    let found: Vec<_> = report
        .tools
        .iter()
        .filter(|t| t.installed)
        .map(|t| t.name)
        .collect();
    assert_eq!(found, ["git", "gh"]);

    // The probe itself finds the package manager and how to become root.
    fake.script("user/.local/bin/doas", "exit 0");
    for (manager, add) in [("apk", "apk add"), ("pacman", "pacman -S")] {
        let program = fake.script(&format!("user/.local/bin/{manager}"), "exit 0");
        let report = run();
        let tmux = report.tools.iter().find(|t| t.name == "tmux").unwrap();
        let wanted = format!("ssh -t real 'doas {add} tmux'");
        assert_eq!(tmux.fix.as_deref(), Some(wanted.as_str()));
        fs::remove_file(program).unwrap();
    }
}
