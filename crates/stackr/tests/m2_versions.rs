//! M2: check, cache, update, pins, mocked registries.

mod common;
use common::Env;
use predicates::prelude::*;

/// Installed fixture whose `check` prints the contents of ~/latest.txt and touches ~/checked.
fn setup(e: &Env, extra: &str) {
    e.write_app("tool", &format!(r#"schema: 1
label: tool
enabled: false
description: d
exposes: [stackr-fx-tool]
source: {{ type: script }}
version: stackr-fx-tool --version
check: touch "$HOME/checked"; cat "$HOME/latest.txt"
install: |
  mkdir -p "$HOME/bin"
  v="${{STACKR_TARGET_VERSION:-${{STACKR_PIN:-1.0.0}}}}"
  printf '#!/bin/sh\necho "tool %s"\n' "$v" > "$HOME/bin/stackr-fx-tool"
  chmod +x "$HOME/bin/stackr-fx-tool"
  grep -q HOME/bin "$HOME/.bash_profile" || echo 'export PATH="$HOME/bin:$PATH"' >> "$HOME/.bash_profile"
uninstall: rm -f "$HOME/bin/stackr-fx-tool"
{extra}"#));
    std::fs::write(e.home().join("latest.txt"), "2.0.0\n").unwrap();
    e.cmd()
        .args(["install", "tool", "--yes"])
        .assert()
        .success();
}

fn check_json(e: &Env, args: &[&str]) -> serde_json::Value {
    let mut a = vec!["check"];
    a.extend_from_slice(args);
    e.json(&a)
}

#[test]
fn check_reports_update_and_uses_cache() {
    let e = Env::new();
    setup(&e, "");
    let r = check_json(&e, &[]);
    assert_eq!(r[0]["id"], "tool");
    assert_eq!(r[0]["current"], "1.0.0");
    assert_eq!(r[0]["latest"], "2.0.0");
    assert_eq!(r[0]["status"], "update-available");
    assert_eq!(r[0]["cached"], false);
    assert!(e.dir().join("cache/checks.json").exists());
    // cached: new upstream value isn't seen until --refresh
    std::fs::write(e.home().join("latest.txt"), "3.0.0\n").unwrap();
    let r = check_json(&e, &[]);
    assert_eq!(r[0]["latest"], "2.0.0");
    assert_eq!(r[0]["cached"], true);
    let r = check_json(&e, &["--refresh"]);
    assert_eq!(r[0]["latest"], "3.0.0");
    // list shows latest from cache only
    assert_eq!(e.json(&["list"])[0]["latest"], "3.0.0");
    e.cmd().args(["check", "--exit-code"]).assert().code(10);
    e.cmd()
        .args(["check"])
        .assert()
        .success()
        .stdout(predicate::str::contains("update available"));
}

#[test]
fn check_ttl_from_settings() {
    let e = Env::new();
    std::fs::write(e.dir().join("stackr.yml"), "check_ttl: 0s\n").unwrap();
    setup(&e, "");
    check_json(&e, &[]);
    std::fs::write(e.home().join("latest.txt"), "3.0.0\n").unwrap();
    assert_eq!(check_json(&e, &[])[0]["latest"], "3.0.0");
}

#[test]
fn pinned_app_is_skipped_without_lookup() {
    let e = Env::new();
    setup(&e, "pin: \"1.0.0\"\n");
    std::fs::remove_file(e.home().join("checked")).ok();
    let r = check_json(&e, &["--refresh"]);
    assert_eq!(r[0]["status"], "pinned");
    assert!(
        !e.home().join("checked").exists(),
        "no lookup for pinned app"
    );
    e.cmd().args(["check", "--exit-code"]).assert().success();
    e.cmd()
        .args(["update", "--yes"])
        .assert()
        .success()
        .stderr(predicate::str::contains("up to date"));
    // --ignore-pin overrides
    e.cmd()
        .args(["update", "--yes", "--ignore-pin"])
        .assert()
        .success();
    assert_eq!(check_json(&e, &["--refresh"])[0]["current"], "2.0.0");
}

#[test]
fn update_runs_and_reprobes() {
    let e = Env::new();
    setup(&e, "");
    let out = e
        .cmd()
        .args(["update", "--yes", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["results"][0]["action"], "update");
    assert_eq!(r["results"][0]["status"], "ok");
    let c = check_json(&e, &[]);
    assert_eq!(c[0]["current"], "2.0.0");
    assert_eq!(c[0]["status"], "up-to-date");
    e.cmd()
        .args(["update", "--yes"])
        .assert()
        .success()
        .stderr(predicate::str::contains("up to date"));
}

#[test]
fn update_dry_run_shows_plan() {
    let e = Env::new();
    setup(&e, "");
    let out = e
        .cmd()
        .args(["update", "--dry-run", "--yes", "--json"])
        .output()
        .unwrap();
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(plan["steps"][0]["target_version"], "2.0.0");
    assert_eq!(check_json(&e, &[])[0]["current"], "1.0.0");
}

#[test]
fn pinned_but_not_on_pin_updates_to_pin() {
    let e = Env::new();
    setup(&e, "");
    e.cmd()
        .args(["app", "pin", "tool", "1.5.0"])
        .assert()
        .success();
    e.cmd().args(["update", "--yes"]).assert().success();
    assert_eq!(check_json(&e, &[])[0]["current"], "1.5.0");
    assert_eq!(check_json(&e, &[])[0]["status"], "pinned");
}

#[test]
fn failed_check_does_not_abort_others() {
    let e = Env::new();
    setup(&e, "");
    e.fixture_app("other", "stackr-fx-other", "check: exit 1\n");
    e.cmd()
        .args(["install", "other", "--yes"])
        .assert()
        .success();
    let r = check_json(&e, &[]);
    let by = |id: &str| {
        r.as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by("other")["status"], "failed");
    assert_eq!(by("tool")["status"], "update-available");
}

#[test]
fn check_not_installed_and_no_check() {
    let e = Env::new();
    e.fixture_app("absent", "stackr-fx-absent", "check: echo 1.0.0\n");
    let r = check_json(&e, &["absent"]);
    assert_eq!(r[0]["status"], "not-installed");
    assert_eq!(check_json(&e, &[]).as_array().unwrap().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn shorthand_checks_against_mocked_registries() {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/repos/o/gh/releases/latest"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"tag_name": "v1.2.0", "assets": []})),
        )
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/@scope/np/latest"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"version": "1.0.0"})),
        )
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/crates/cr"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"crate": {"max_stable_version": "0.9.0"}})),
        )
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/stackr-releases/repos/jasenmichael/stackr/releases/latest",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"tag_name": "v99.0.0", "assets": []})),
        )
        .mount(&s)
        .await;
    let uri = s.uri();
    tokio::task::spawn_blocking(move || {
        let e = Env::new();
        for (id, check) in [
            ("gh", "github:o/gh"),
            ("np", "npm:@scope/np"),
            ("cr", "crates:cr"),
        ] {
            e.fixture_app(
                id,
                &format!("stackr-fx-{id}"),
                &format!("check: \"{check}\"\n"),
            );
            e.cmd().args(["install", id, "--yes"]).assert().success();
        }
        let out = e
            .cmd()
            .env("STACKR_GITHUB_API", &uri)
            .env("STACKR_NPM_REGISTRY", &uri)
            .env("STACKR_CRATES_API", &uri)
            .args(["check", "--json"])
            .output()
            .unwrap();
        let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let by = |id: &str| {
            r.as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == id)
                .unwrap()
                .clone()
        };
        assert_eq!(by("gh")["latest"], "1.2.0");
        assert_eq!(by("gh")["status"], "update-available");
        assert_eq!(by("np")["status"], "up-to-date");
        assert_eq!(by("cr")["status"], "ahead");
        // stackr itself
        let out = e
            .cmd()
            .env("STACKR_GITHUB_API", format!("{uri}/stackr-releases"))
            .args(["check", "stackr", "--json"])
            .output()
            .unwrap();
        let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(r[0]["id"], "stackr");
        assert_eq!(r[0]["latest"], "99.0.0");
        assert_eq!(r[0]["status"], "update-available");
        // unreachable registry: per-app failure, not an abort
        let out = e
            .cmd()
            .args(["check", "--refresh", "--json"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(
            r.as_array()
                .unwrap()
                .iter()
                .all(|x| x["status"] == "failed")
        );
    })
    .await
    .unwrap();
}
