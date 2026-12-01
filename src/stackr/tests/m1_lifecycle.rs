//! M1: install/uninstall/enable/disable, PATH refresh, deps, failures, lock, dry-run.

mod common;
use common::Env;
use predicates::prelude::*;

fn enable_line(e: &Env, id: &str) -> bool {
    e.read(e.app_file(id)).contains("\nenabled: true\n")
}

#[test]
fn install_uses_fresh_shell_path_and_records_state() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    let before = e.read(e.app_file("alpha"));
    e.cmd()
        .args(["install", "alpha", "--yes"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[alpha] installed alpha"))
        .stderr(predicate::str::contains("PATH changed"));
    // only the enabled line changed
    assert_eq!(
        e.read(e.app_file("alpha")),
        before.replace("enabled: false", "enabled: true")
    );
    assert_eq!(e.state()["apps"]["alpha"]["installed_by_stackr"], true);
    let l = e.json(&["list", "--installed"]);
    assert_eq!(l[0]["id"], "alpha");
    assert_eq!(l[0]["version"], "1.0.0");
    // a log file was written
    let logs: Vec<_> = std::fs::read_dir(e.dir().join("logs")).unwrap().collect();
    assert_eq!(logs.len(), 1);
    // second install: already installed, nothing to do
    e.cmd()
        .args(["install", "alpha", "--yes"])
        .assert()
        .success()
        .stderr(predicate::str::contains("already installed"));
    // --force reinstalls
    e.cmd()
        .args(["install", "alpha", "--yes", "--force"])
        .assert()
        .success()
        .stdout(predicate::str::contains("installed alpha"));
}

#[test]
fn dependency_command_available_in_same_run() {
    // "rust -> ripgrep": the dependent's install calls a command the dependency
    // just installed, which is only on PATH through the profile file.
    let e = Env::new();
    e.fixture_app("toolchain", "stackr-fx-cargo", "");
    e.write_app(
        "consumer",
        r#"schema: 1
label: consumer
enabled: false
description: uses stackr-fx-cargo
depends: [toolchain]
exposes: [stackr-fx-consumer]
source: { type: script }
version: stackr-fx-consumer
install: |
  stackr-fx-cargo --version
  printf '#!/bin/sh\necho 2.0.0\n' > "$HOME/bin/stackr-fx-consumer"
  chmod +x "$HOME/bin/stackr-fx-consumer"
uninstall: rm -f "$HOME/bin/stackr-fx-consumer"
"#,
    );
    e.cmd()
        .args(["install", "consumer", "--yes"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[consumer] stackr-fx-cargo 1.0.0"))
        .stderr(predicate::str::contains(
            "also enabling dependency 'toolchain'",
        ));
    assert!(enable_line(&e, "toolchain") && enable_line(&e, "consumer"));
}

#[test]
fn succeeded_but_not_on_path_is_a_failure() {
    let e = Env::new();
    e.write_app(
        "hidden",
        r#"schema: 1
label: hidden
enabled: false
description: d
exposes: [stackr-fx-hidden]
source: { type: script }
version: stackr-fx-hidden
install: |
  mkdir -p "$HOME/secret"
  printf '#!/bin/sh\necho 1.0\n' > "$HOME/secret/stackr-fx-hidden"
  chmod +x "$HOME/secret/stackr-fx-hidden"
uninstall: rm -f "$HOME/secret/stackr-fx-hidden"
"#,
    );
    e.cmd().args(["install", "hidden", "--yes"]).assert().code(3).stderr(predicate::str::contains(
        "install command succeeded, but 'stackr-fx-hidden' is not on PATH in a new shell — the installer didn't add it to your shell config.",
    ));
    assert!(e.state()["apps"].get("hidden").is_none());
}

#[test]
fn failure_skips_dependents_but_not_independent_apps() {
    let e = Env::new();
    e.write_app("broken", "schema: 1\nlabel: b\nenabled: true\ndescription: d\nexposes: [stackr-fx-nope]\nsource: { type: script }\nversion: x\ninstall: echo boom >&2; exit 7\nuninstall: 'true'\n");
    e.write_app("child", "schema: 1\nlabel: c\nenabled: true\ndescription: d\ndepends: [broken]\nexposes: [stackr-fx-child]\nsource: { type: script }\nversion: x\ninstall: touch \"$HOME/child-ran\"\nuninstall: 'true'\n");
    e.fixture_app("indep", "stackr-fx-indep", "");
    std::fs::write(
        e.app_file("indep"),
        e.read(e.app_file("indep"))
            .replace("enabled: false", "enabled: true"),
    )
    .unwrap();
    let out = e
        .cmd()
        .args(["install", "--yes", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let status = |id: &str| {
        r["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["app"] == id)
            .unwrap()["status"]
            .clone()
    };
    assert_eq!(status("broken"), "failed");
    assert_eq!(status("child"), "skipped");
    assert_eq!(status("indep"), "ok");
    assert!(!e.home().join("child-ran").exists());
    assert!(r["log_file"].is_string());
}

#[test]
fn dry_run_changes_nothing() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    let before = e.read(e.app_file("alpha"));
    let out = e
        .cmd()
        .args(["install", "alpha", "--dry-run", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(plan["steps"][0]["app"], "alpha");
    assert_eq!(plan["steps"][0]["action"], "install");
    assert_eq!(plan["enable"][0], "alpha");
    e.cmd()
        .args(["install", "alpha", "--dry-run"])
        .assert()
        .success()
        .stderr(predicate::str::contains("dry run"));
    e.cmd()
        .args(["enable", "alpha", "--dry-run"])
        .assert()
        .success();
    assert_eq!(e.read(e.app_file("alpha")), before);
    assert!(!e.home().join("bin/stackr-fx-alpha").exists());
    assert!(!e.dir().join("state.json").exists());
    assert!(!e.dir().join("logs").exists());
}

#[test]
fn lock_contention_fails_fast() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(e.dir().join(".lock"))
        .unwrap();
    f.try_lock().unwrap();
    std::fs::write(e.dir().join(".lock"), "4242\n").unwrap();
    e.cmd()
        .args(["install", "alpha", "--yes"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "another stackr is running (pid 4242)",
        ));
    drop(f);
    e.cmd()
        .args(["install", "alpha", "--yes"])
        .assert()
        .success();
}

#[test]
fn uninstall_and_purge() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    e.cmd()
        .args(["install", "alpha", "--yes"])
        .assert()
        .success();
    std::fs::create_dir_all(e.home().join(".alpha-data")).unwrap();
    e.cmd()
        .args(["uninstall", "alpha", "--yes"])
        .assert()
        .success();
    assert!(!e.home().join("bin/stackr-fx-alpha").exists());
    assert!(
        e.home().join(".alpha-data").exists(),
        "no purge without --purge"
    );
    assert!(!enable_line(&e, "alpha"));
    assert!(e.state()["apps"].get("alpha").is_none());
    e.cmd()
        .args(["install", "alpha", "--yes"])
        .assert()
        .success();
    e.cmd()
        .args(["uninstall", "alpha", "--purge", "--yes"])
        .assert()
        .success();
    assert!(!e.home().join(".alpha-data").exists());
}

#[test]
fn uninstall_not_installed_by_stackr_needs_force() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    // installed outside stackr: binary on PATH via profile, no state entry
    std::fs::create_dir_all(e.bin()).unwrap();
    std::fs::write(e.bin().join("stackr-fx-alpha"), "#!/bin/sh\necho 1.0.0\n").unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(e.bin().join("stackr-fx-alpha"))
        .status()
        .unwrap();
    std::fs::write(
        e.home().join(".bash_profile"),
        "export PATH=\"$HOME/bin:$PATH\"\n",
    )
    .unwrap();
    e.cmd()
        .args(["uninstall", "alpha", "--yes"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("not installed by stackr"));
    assert!(e.bin().join("stackr-fx-alpha").exists());
    e.cmd()
        .args(["uninstall", "alpha", "--yes", "--force"])
        .assert()
        .success();
    assert!(!e.bin().join("stackr-fx-alpha").exists());
}

#[test]
fn disable_with_dependents_requires_cascade() {
    let e = Env::new();
    e.fixture_app("base", "stackr-fx-base", "");
    e.fixture_app("top", "stackr-fx-top", "depends: [base]\n");
    e.cmd()
        .args(["enable", "top"])
        .assert()
        .success()
        .stderr(predicate::str::contains("also enabling dependency 'base'"))
        .stderr(predicate::str::contains("run: stackr install"));
    assert!(enable_line(&e, "base") && enable_line(&e, "top"));
    e.cmd()
        .args(["disable", "base"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("enabled apps depend on it: top"))
        .stderr(predicate::str::contains("--cascade"));
    e.cmd()
        .args(["uninstall", "base", "--yes"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--cascade"));
    e.cmd()
        .args(["disable", "base", "--cascade"])
        .assert()
        .success();
    assert!(!enable_line(&e, "base") && !enable_line(&e, "top"));
}

#[test]
fn uninstall_cascade_removes_dependents_first() {
    let e = Env::new();
    e.fixture_app("base", "stackr-fx-base", "");
    e.fixture_app("top", "stackr-fx-top", "depends: [base]\n");
    e.cmd().args(["install", "top", "--yes"]).assert().success();
    let out = e
        .cmd()
        .args(["uninstall", "base", "--cascade", "--yes", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let order: Vec<&str> = r["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["app"].as_str().unwrap())
        .collect();
    assert_eq!(order, vec!["top", "base"]);
}

#[test]
fn disable_uninstall_flag() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    e.cmd()
        .args(["enable", "alpha", "--install", "--yes"])
        .assert()
        .success();
    assert!(e.bin().join("stackr-fx-alpha").exists());
    e.cmd()
        .args(["disable", "alpha", "--uninstall", "--yes"])
        .assert()
        .success();
    assert!(!e.bin().join("stackr-fx-alpha").exists());
    assert!(!enable_line(&e, "alpha"));
}

#[test]
fn install_without_ids_installs_enabled_only() {
    let e = Env::new();
    e.fixture_app("on", "stackr-fx-on", "");
    e.fixture_app("off", "stackr-fx-off", "");
    std::fs::write(
        e.app_file("on"),
        e.read(e.app_file("on"))
            .replace("enabled: false", "enabled: true"),
    )
    .unwrap();
    e.cmd().args(["install", "--yes"]).assert().success();
    assert!(e.bin().join("stackr-fx-on").exists());
    assert!(!e.bin().join("stackr-fx-off").exists());
}

#[test]
fn injected_env_and_cwd() {
    let e = Env::new();
    e.write_app("envy", r#"schema: 1
label: envy
enabled: false
description: d
pin: "3.1"
exposes: [stackr-fx-envy]
source: { type: script }
version: stackr-fx-envy
install: |
  ./helper.sh
  env | grep '^STACKR_' | sort > "$HOME/env.txt"
  pwd > "$HOME/cwd.txt"
  mkdir -p "$HOME/bin"; printf '#!/bin/sh\necho 3.1.0\n' > "$HOME/bin/stackr-fx-envy"; chmod +x "$HOME/bin/stackr-fx-envy"
  echo 'export PATH="$HOME/bin:$PATH"' >> "$HOME/.bash_profile"
uninstall: 'true'
"#);
    let helper = e.dir().join("apps/envy/helper.sh");
    std::fs::write(&helper, "#!/bin/sh\necho helper-ran\n").unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(&helper)
        .status()
        .unwrap();
    e.cmd()
        .args(["install", "envy", "--yes"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[envy] helper-ran"));
    let env = e.read(e.home().join("env.txt"));
    for k in [
        "STACKR_APP_ID=envy",
        "STACKR_PIN=3.1",
        "STACKR_OS=",
        "STACKR_ARCH=",
        "STACKR_DIR=",
        "STACKR_APP_DIR=",
    ] {
        assert!(env.contains(k), "{k} missing in {env}");
    }
    let cwd = e.read(e.home().join("cwd.txt"));
    assert!(cwd.trim().ends_with("apps/envy"), "{cwd}");
}

#[test]
fn confirmation_required_without_tty() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    e.cmd()
        .args(["install", "alpha"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--yes"));
}

#[test]
fn unknown_and_invalid_apps() {
    let e = Env::new();
    e.write_app(
        "bad",
        "schema: 1\nlabel: b\nenabled: false\ndescription: d\nsource: { type: script }\n",
    );
    e.cmd()
        .args(["install", "nope", "--yes"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown app"));
    e.cmd()
        .args(["install", "bad", "--yes"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("invalid"));
}

#[test]
fn piped_sudo_reads_one_password_line_and_continues() {
    let e = Env::new();
    std::fs::create_dir_all(e.bin()).unwrap();
    std::fs::write(
        e.bin().join("sudo"),
        r#"#!/bin/sh
printf '%s\n' "$*" >> "$HOME/sudo-args"
case " $* " in
  *" -S "*|*" -n "*|*" -k "*) cat >/dev/null; exit 0 ;;
esac
echo "sudo: a password is required" >&2
exit 1
"#,
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(e.bin().join("sudo"))
        .status()
        .unwrap();
    std::fs::write(
        e.home().join(".bash_profile"),
        "export PATH=\"$HOME/bin:$PATH\"\n",
    )
    .unwrap();
    e.fixture_app("rooty", "stackr-fx-rooty", "sudo: true\n");
    let secret = "not-a-real-secret";
    // Without the opt-in env var a pipe is not a password channel: no prompt, and
    // sudo never gets -S (only the -n preflight).
    e.cmd()
        .env("STACKR_TEST_SUDO", e.bin().join("sudo"))
        .args(["install", "rooty", "--yes"])
        .write_stdin(format!("{secret}\n"))
        .assert()
        .stderr(predicate::str::contains("sudo needed").not());
    let args = std::fs::read_to_string(e.home().join("sudo-args")).unwrap_or_default();
    assert!(!args.contains("-S"), "{args}");
    e.cmd()
        .env("STACKR_TEST_SUDO", e.bin().join("sudo"))
        .args(["uninstall", "rooty", "--yes"])
        .assert()
        .success();
    let out = e
        .cmd()
        .env("STACKR_TEST_SUDO", e.bin().join("sudo"))
        .env("STACKR_SUDO_PASSWORD_STDIN", "1")
        .args(["install", "rooty", "--yes", "--json"])
        .write_stdin(format!("{secret}\n"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(err.contains("sudo needed: rooty"), "{err}");
    // stdout is the --json stream only.
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("sudo needed"), "{stdout}");
    for v in serde_json::Deserializer::from_str(&stdout).into_iter::<serde_json::Value>() {
        v.unwrap_or_else(|e| panic!("non-JSON on stdout ({e}): {stdout}"));
    }
    assert!(e.bin().join("stackr-fx-rooty").exists());
    let logs = std::fs::read_dir(e.dir().join("logs")).unwrap();
    for entry in logs.flatten() {
        let body = std::fs::read_to_string(entry.path()).unwrap_or_default();
        assert!(!body.contains(secret), "password landed in a log");
    }
}

#[test]
fn sudo_app_fails_fast_without_cached_credentials() {
    let e = Env::new();
    // fake sudo that "needs a password"
    std::fs::create_dir_all(e.bin()).unwrap();
    std::fs::write(
        e.bin().join("sudo"),
        "#!/bin/sh\necho 'sudo: a password is required' >&2\nexit 1\n",
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(e.bin().join("sudo"))
        .status()
        .unwrap();
    std::fs::write(
        e.home().join(".bash_profile"),
        "export PATH=\"$HOME/bin:$PATH\"\n",
    )
    .unwrap();
    e.fixture_app("rooty", "stackr-fx-rooty", "sudo: true\n");
    e.cmd()
        .env("STACKR_TEST_SUDO", e.bin().join("sudo"))
        .args(["install", "rooty", "--yes"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("call sudo"))
        .stderr(predicate::str::contains("covers EVERY step in this run"))
        .stderr(predicate::str::contains("sudo needs a password"))
        .stderr(predicate::str::contains("sudo -v"));
    assert!(
        !e.bin().join("stackr-fx-rooty").exists(),
        "install command must not run"
    );
}

#[test]
fn step_timeout_kills_hung_install_and_releases_lock() {
    let e = Env::new();
    e.write_app("slow", "schema: 1\nlabel: s\nenabled: false\ndescription: d\nexposes: [stackr-fx-slow]\nsource: { type: script }\nversion: x\ninstall: sleep 60\nuninstall: 'true'\ntimeout: 1s\n");
    e.fixture_app("after", "stackr-fx-after", "");
    let t = std::time::Instant::now();
    e.cmd()
        .args(["install", "slow", "after", "--yes"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("timed out after 1s"));
    assert!(t.elapsed() < std::time::Duration::from_secs(30));
    assert!(
        e.bin().join("stackr-fx-after").exists(),
        "independent app still ran"
    );
    // the lock was released: another mutating run works right away
    e.cmd()
        .args(["uninstall", "after", "--yes"])
        .assert()
        .success();
    e.write_app("bad", "schema: 1\nlabel: b\nenabled: false\ndescription: d\nexposes: [x]\nsource: { type: script }\nversion: x\ninstall: x\nuninstall: x\ntimeout: soon\n");
    let out = e
        .cmd()
        .args(["app", "validate", "bad", "--json"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("timeout"));
}

#[test]
fn stopped_recipe_is_killed_in_non_interactive_run() {
    let e = Env::new();
    e.write_app("prompty", "schema: 1\nlabel: p\nenabled: false\ndescription: d\nexposes: [stackr-fx-prompty]\nsource: { type: script }\nversion: x\ninstall: kill -TTIN $$\nuninstall: 'true'\n");
    let t = std::time::Instant::now();
    e.cmd()
        .args(["install", "prompty", "--yes"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "stopped waiting for terminal input",
        ));
    assert!(t.elapsed() < std::time::Duration::from_secs(30));
}

#[test]
fn app_pin_takes_the_lock() {
    // a concurrent `enable`/`install` holds the lock: pin must not race it
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    let before = e.read(e.app_file("alpha"));
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(e.dir().join(".lock"))
        .unwrap();
    f.try_lock().unwrap();
    e.cmd()
        .args(["app", "pin", "alpha", "1.0.0"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("another stackr is running"));
    e.cmd()
        .args(["enable", "alpha"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("another stackr is running"));
    assert_eq!(e.read(e.app_file("alpha")), before);
    drop(f);
    e.cmd()
        .args(["app", "pin", "alpha", "1.0.0"])
        .assert()
        .success();
}

#[test]
fn sudo_on_the_fresh_shell_path_is_never_used() {
    // A "sudo" planted in ~/bin (on stackr's augmented PATH) must not run, even when
    // the app needs sudo. stackr only uses the root-owned system sudo.
    let e = Env::new();
    std::fs::create_dir_all(e.bin()).unwrap();
    std::fs::write(
        e.bin().join("sudo"),
        "#!/bin/sh\ntouch \"$HOME/planted-sudo-ran\"\nexit 0\n",
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(e.bin().join("sudo"))
        .status()
        .unwrap();
    std::fs::write(
        e.home().join(".bash_profile"),
        "export PATH=\"$HOME/bin:$PATH\"\n",
    )
    .unwrap();
    e.fixture_app("rooty", "stackr-fx-rooty", "sudo: true\n");
    let _ = e
        .cmd()
        .env("STACKR_SUDO_PASSWORD_STDIN", "1")
        .args(["install", "rooty", "--yes"])
        .write_stdin("pw\n")
        .output()
        .unwrap();
    assert!(
        !e.home().join("planted-sudo-ran").exists(),
        "stackr ran the sudo from the augmented PATH"
    );
}

#[test]
fn non_interactive_steps_get_sudo_with_n() {
    // A step's own `sudo` must not be able to prompt in a non-interactive run: the
    // first `sudo` on its PATH runs the system sudo with -n.
    let e = Env::new();
    let fake = e.home().join("fake-sudo");
    std::fs::write(
        &fake,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$HOME/sudo-args\"\nexit 0\n",
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(&fake)
        .status()
        .unwrap();
    e.write_app(
        "nested",
        "schema: 1\nlabel: nested\nenabled: false\ndescription: d\nexposes: [stackr-fx-nested]\nsource: { type: script }\nversion: stackr-fx-nested --version\nsudo: true\ninstall: |\n  sudo apt-get install -y thing\n  mkdir -p \"$HOME/bin\"\n  printf '#!/bin/sh\\necho 1.0.0\\n' > \"$HOME/bin/stackr-fx-nested\"\n  chmod +x \"$HOME/bin/stackr-fx-nested\"\n  echo 'export PATH=\"$HOME/bin:$PATH\"' >> \"$HOME/.bash_profile\"\nuninstall: rm -f \"$HOME/bin/stackr-fx-nested\"\n",
    );
    e.cmd()
        .env("STACKR_TEST_SUDO", &fake)
        .args(["install", "nested", "--yes"])
        .assert()
        .success();
    let args = std::fs::read_to_string(e.home().join("sudo-args")).unwrap();
    assert!(args.lines().any(|l| l == "-n true"), "{args}"); // preflight
    assert!(
        args.lines().any(|l| l == "-n apt-get install -y thing"),
        "{args}"
    );
}
