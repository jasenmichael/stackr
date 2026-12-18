//! M3: doctor (+ --fix) and non-interactive setup.

mod common;
use common::Env;
use predicates::prelude::*;

fn set_enabled(e: &Env, id: &str, on: bool) {
    let t = e.read(e.app_file(id));
    let t = if on {
        t.replace("enabled: false", "enabled: true")
    } else {
        t.replace("enabled: true", "enabled: false")
    };
    std::fs::write(e.app_file(id), t).unwrap();
}

fn issues(e: &Env) -> serde_json::Value {
    e.json(&["doctor"])
}

fn has(v: &serde_json::Value, app: Option<&str>, kind: &str) -> bool {
    v.as_array().unwrap().iter().any(|i| {
        i["kind"] == kind
            && match app {
                Some(a) => i["app"] == a,
                None => i["app"].is_null(),
            }
    })
}

#[test]
fn doctor_reports_each_issue_read_only() {
    let e = Env::new();
    e.fixture_app("missing", "stackr-fx-missing", "");
    set_enabled(&e, "missing", true);
    e.fixture_app("leftover", "stackr-fx-leftover", "");
    e.cmd()
        .args(["install", "leftover", "--yes"])
        .assert()
        .success();
    set_enabled(&e, "leftover", false);
    e.fixture_app("external", "stackr-fx-external", "");
    std::fs::write(
        e.bin().join("stackr-fx-external"),
        "#!/bin/sh\necho 1.0.0\n",
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(e.bin().join("stackr-fx-external"))
        .status()
        .unwrap();
    e.fixture_app("vanished", "stackr-fx-vanished", "");
    e.cmd()
        .args(["install", "vanished", "--yes"])
        .assert()
        .success();
    std::fs::remove_file(e.bin().join("stackr-fx-vanished")).unwrap();
    e.fixture_app("dep", "stackr-fx-dep", "");
    e.fixture_app("top", "stackr-fx-top", "depends: [dep]\n");
    set_enabled(&e, "top", true);
    e.fixture_app(
        "plat",
        "stackr-fx-plat",
        "platforms: [macos-x86_64, linux-aarch64]\n",
    );
    set_enabled(&e, "plat", true);
    e.write_app(
        "invalid",
        "schema: 1\nlabel: x\nenabled: true\ndescription: d\nsource: { type: script }\n",
    );
    std::fs::write(e.dir().join(".core-version"), "0.0.0\n").unwrap();

    let before: Vec<String> = ["missing", "leftover", "top", "dep"]
        .iter()
        .map(|i| e.read(e.app_file(i)))
        .collect();
    let v = issues(&e);
    assert!(has(&v, Some("missing"), "enabled-not-installed"), "{v}");
    assert!(has(&v, Some("leftover"), "disabled-installed-by-stackr"));
    assert!(has(&v, Some("external"), "disabled-installed-external"));
    assert!(has(&v, Some("vanished"), "recorded-but-missing"));
    assert!(has(&v, Some("top"), "disabled-dependency"));
    let native_plat = (cfg!(target_os = "linux") && cfg!(target_arch = "aarch64"))
        || (cfg!(target_os = "macos") && cfg!(target_arch = "x86_64"));
    if !native_plat {
        assert!(has(&v, Some("plat"), "platform-mismatch"));
    }
    assert!(has(&v, Some("invalid"), "invalid-app"));
    assert!(has(&v, None, "core-version-behind"));
    // read-only
    let after: Vec<String> = ["missing", "leftover", "top", "dep"]
        .iter()
        .map(|i| e.read(e.app_file(i)))
        .collect();
    assert_eq!(before, after);
    assert!(e.bin().join("stackr-fx-leftover").exists());
    e.cmd()
        .arg("doctor")
        .assert()
        .success()
        .stderr(predicate::str::contains("doctor --fix"));
    // --fix without a TTY needs --yes
    e.cmd().args(["doctor", "--fix"]).assert().code(2);

    // --fix --yes applies the default fixes
    e.cmd()
        .args(["doctor", "--fix", "--yes"])
        .assert()
        .success();
    assert!(
        e.bin().join("stackr-fx-missing").exists(),
        "enabled-not-installed -> install"
    );
    assert!(
        !e.bin().join("stackr-fx-leftover").exists(),
        "disabled+stackr -> uninstall"
    );
    assert!(
        e.bin().join("stackr-fx-external").exists(),
        "unproven external install defaults to leave"
    );
    assert!(
        e.read(e.app_file("external")).contains("enabled: false"),
        "unknown provenance must not be adopted"
    );
    assert!(
        e.bin().join("stackr-fx-vanished").exists(),
        "enabled + recorded but missing -> reinstall"
    );
    assert!(
        e.read(e.app_file("dep")).contains("enabled: true"),
        "disabled dependency -> enable"
    );
    assert!(
        e.read(e.dir().join(".core-version"))
            .starts_with(env!("CARGO_PKG_VERSION")),
        "core sync ran"
    );
    let v = issues(&e);
    assert!(!has(&v, Some("missing"), "enabled-not-installed"));
    assert!(!has(&v, Some("leftover"), "disabled-installed-by-stackr"));
    assert!(
        has(&v, Some("external"), "disabled-installed-external"),
        "unproven external install remains an issue"
    );
}

#[test]
fn doctor_releases_unproven_claim_without_removing_binary() {
    let e = Env::new();
    e.write_app(
        "jq",
        "schema: 1\nlabel: jq\nenabled: true\ndescription: d\nexposes: [jq]\nsource: { type: nix, package: jq }\n",
    );
    let apt_bin = e.tmp.path().join("usr/bin");
    std::fs::create_dir_all(&apt_bin).unwrap();
    let binary = apt_bin.join("jq");
    std::fs::write(&binary, "#!/bin/sh\necho 'jq-1.7'\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(
        e.dir().join("state.json"),
        r#"{
  "schema": 1,
  "apps": {
    "jq": {
      "installed_by_stackr": true,
      "installed_at": "2026-01-01T00:00:00Z"
    }
  }
}
"#,
    )
    .unwrap();
    let path = format!("{}:/usr/bin:/bin", apt_bin.display());

    let out = e
        .cmd()
        .env("PATH", &path)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "doctor failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let issues: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let issue = issues
        .as_array()
        .unwrap()
        .iter()
        .find(|issue| issue["app"] == "jq")
        .unwrap_or_else(|| panic!("missing jq issue: {issues}"));
    assert_eq!(issue["kind"], "recorded-provenance-mismatch");
    assert_eq!(issue["provenance"]["kind"], "unknown");
    assert_eq!(issue["choices"][0], "release");

    e.cmd()
        .env("PATH", path)
        .args(["doctor", "--fix", "--yes"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "jq: released claim; kept installed binary",
        ));

    assert!(binary.exists(), "Release must not remove the binary");
    assert!(e.state()["apps"].get("jq").is_none());
}

#[test]
fn doctor_reinstalls_enabled_recorded_but_missing() {
    let e = Env::new();
    e.fixture_app("vanished", "stackr-fx-vanished", "");
    e.cmd()
        .args(["install", "vanished", "--yes"])
        .assert()
        .success();
    std::fs::remove_file(e.bin().join("stackr-fx-vanished")).unwrap();
    let v = issues(&e);
    let i = v
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["app"] == "vanished")
        .unwrap();
    assert_eq!(i["kind"], "recorded-but-missing");
    assert_eq!(i["enabled"], true);
    assert!(i["message"].as_str().unwrap().contains("reinstall?"));
    e.cmd()
        .args(["doctor", "--fix", "--yes"])
        .assert()
        .success();
    assert!(e.bin().join("stackr-fx-vanished").exists());
}

#[test]
fn doctor_forgets_record_of_disabled_missing_app() {
    let e = Env::new();
    e.fixture_app("gone", "stackr-fx-gone", "");
    e.cmd()
        .args(["install", "gone", "--yes"])
        .assert()
        .success();
    std::fs::remove_file(e.bin().join("stackr-fx-gone")).unwrap();
    set_enabled(&e, "gone", false);
    assert!(has(&issues(&e), Some("gone"), "recorded-but-missing"));
    e.cmd()
        .args(["doctor", "--fix", "--yes"])
        .assert()
        .success();
    assert!(e.state()["apps"].get("gone").is_none());
    assert!(!e.bin().join("stackr-fx-gone").exists());
}

#[test]
fn doctor_fix_dry_run_changes_nothing() {
    let e = Env::new();
    e.fixture_app("missing", "stackr-fx-missing", "");
    set_enabled(&e, "missing", true);
    e.cmd()
        .args(["doctor", "--fix", "--dry-run"])
        .assert()
        .success();
    assert!(!e.bin().join("stackr-fx-missing").exists());
}

#[test]
fn doctor_clean() {
    let e = Env::new();
    e.cmd()
        .arg("doctor")
        .assert()
        .success()
        .stderr(predicate::str::contains("no issues"));
}

#[test]
fn setup_non_interactive() {
    let e = Env::new();
    e.fixture_app("base", "stackr-fx-base", "");
    e.fixture_app("top", "stackr-fx-top", "depends: [base]\n");
    e.fixture_app("old", "stackr-fx-old", "");
    e.cmd().args(["install", "old", "--yes"]).assert().success();
    std::fs::create_dir_all(e.home().join(".old-data")).unwrap();
    e.cmd()
        .arg("setup")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--apps"));
    let out = e
        .cmd()
        .args([
            "setup",
            "--apps",
            "top",
            "--purge",
            "old",
            "--dry-run",
            "--json",
        ])
        .output()
        .unwrap();
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let steps: Vec<String> = plan["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            format!(
                "{} {}",
                s["action"].as_str().unwrap(),
                s["app"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        steps,
        vec!["uninstall old", "purge old", "install base", "install top"]
    );
    e.cmd()
        .args(["setup", "--apps", "top", "--purge", "old", "--yes"])
        .assert()
        .success()
        .stderr(predicate::str::contains("dependencies added: base"));
    assert!(e.bin().join("stackr-fx-top").exists() && e.bin().join("stackr-fx-base").exists());
    assert!(!e.bin().join("stackr-fx-old").exists());
    assert!(!e.home().join(".old-data").exists());
    assert!(e.read(e.app_file("old")).contains("enabled: false"));
    assert!(e.read(e.app_file("base")).contains("enabled: true"));
}
