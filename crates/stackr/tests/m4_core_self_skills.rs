//! M4: changed-core sync paths, app diff/reset, skills install, self-update planning.

mod common;
use common::Env;
use predicates::prelude::*;

fn first_run() -> Env {
    let e = Env::bare();
    e.cmd().args(["app", "validate"]).assert().success();
    e
}

#[test]
fn core_sync_keep_and_replace_preserve_enabled_and_pin() {
    let e = first_run();
    let f = e.app_file("ripgrep");
    let orig = e.read(&f);
    e.cmd()
        .args(["app", "pin", "ripgrep", "14.1.0"])
        .assert()
        .success();
    let t = e.read(&f).replace("enabled: false", "enabled: true");
    let edited = format!("{t}\nMy local notes.\n");
    std::fs::write(&f, &edited).unwrap();
    // unchanged apps are not reported; changed one is kept non-interactively
    e.cmd()
        .args(["core", "sync"])
        .assert()
        .success()
        .stderr(predicate::str::contains("kept your version of: ripgrep"));
    assert_eq!(e.read(&f), edited);
    e.cmd()
        .args(["core", "sync", "--keep-all"])
        .assert()
        .success();
    assert_eq!(e.read(&f), edited);
    // replace: .bak written, enabled + pin restored onto the new core file
    e.cmd()
        .args(["core", "sync", "--replace-all", "--json"])
        .assert()
        .success();
    let now = e.read(&f);
    assert!(!now.contains("My local notes."));
    assert!(now.contains("\nenabled: true\n"));
    assert!(now.contains("pin: \"14.1.0\""));
    assert_eq!(e.read(f.with_extension("md.bak")), edited);
    // apart from enabled/pin, identical to the embedded core file
    let expect = orig
        .replace("enabled: false", "enabled: true")
        .replace("label: ripgrep\n", "label: ripgrep\npin: \"14.1.0\"\n");
    assert_eq!(now, expect);
}

#[test]
fn version_mismatch_notice_non_interactive() {
    let e = first_run();
    std::fs::write(e.dir().join(".core-version"), "0.0.0\n").unwrap();
    e.cmd()
        .args(["app", "validate"])
        .assert()
        .success()
        .stderr(predicate::str::contains("run `stackr core sync`"));
    e.cmd().args(["core", "sync"]).assert().success();
    assert!(
        e.read(e.dir().join(".core-version"))
            .starts_with(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn new_core_app_is_copied_disabled() {
    let e = first_run();
    std::fs::remove_dir_all(e.dir().join("apps/bun")).unwrap();
    e.cmd()
        .args(["core", "sync"])
        .assert()
        .success()
        .stderr(predicate::str::contains("new core app: bun"));
    assert!(e.read(e.app_file("bun")).contains("enabled: false"));
}

#[test]
fn app_diff_and_reset() {
    let e = first_run();
    let f = e.app_file("cargo");
    e.cmd()
        .args(["app", "diff", "cargo"])
        .assert()
        .success()
        .stderr(predicate::str::contains("identical"));
    // enabled/pin changes are ignored by diff
    std::fs::write(&f, e.read(&f).replace("enabled: false", "enabled: true")).unwrap();
    e.cmd()
        .args(["app", "diff", "cargo"])
        .assert()
        .success()
        .stderr(predicate::str::contains("identical"));
    std::fs::write(
        &f,
        e.read(&f).replace("rustup update stable", "rustup update"),
    )
    .unwrap();
    e.cmd()
        .args(["app", "diff", "cargo"])
        .assert()
        .success()
        .stdout(predicate::str::contains("-update: rustup update\n"))
        .stdout(predicate::str::contains("+update: rustup update stable\n"));
    e.cmd().args(["app", "reset", "cargo"]).assert().code(2); // needs confirmation
    e.cmd()
        .args(["app", "reset", "cargo", "--yes"])
        .assert()
        .success();
    assert!(e.read(&f).contains("rustup update stable"));
    assert!(e.read(&f).contains("enabled: true"));
    assert!(f.with_extension("md.bak").exists());
    // non-core apps
    e.fixture_app("mine", "stackr-fx-mine", "");
    e.cmd()
        .args(["app", "diff", "mine"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("not a core app"));
}

#[test]
fn skills_install_to_dir_and_default() {
    let e = Env::new();
    let target = e.tmp.path().join("skills-out");
    e.cmd()
        .args(["skills", "install", "--dir", target.to_str().unwrap()])
        .assert()
        .success();
    assert!(target.join("stackr-new-app/SKILL.md").exists());
    assert!(target.join("stackr-app-improve/SKILL.md").exists());
    assert!(!e.dir().exists() || !e.dir().join("skills-out").exists());
    e.cmd().args(["skills", "install"]).assert().success();
    assert!(
        e.home()
            .join(".claude/skills/stackr-new-app/SKILL.md")
            .exists()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn update_stackr_dry_run_plans_self_update() {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/repos/jasenmichael/stackr/releases/latest"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"tag_name": "v99.0.0", "assets": []})),
        )
        .mount(&s)
        .await;
    let uri = s.uri();
    tokio::task::spawn_blocking(move || {
        let e = Env::new();
        let out = e
            .cmd()
            .env("STACKR_GITHUB_API", &uri)
            .args(["update", "stackr", "--dry-run", "--json"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("-> 99.0.0"), "{err}");
        assert!(err.contains("core sync"));
        let plan: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(plan["method"], "release"); // target/debug isn't npm or ~/.cargo/bin
        e.cmd()
            .env("STACKR_GITHUB_API", &uri)
            .args(["update", "stackr", "ripgrep"])
            .assert()
            .code(2);
    })
    .await
    .unwrap();
}

#[test]
fn npm_package_name_matches_dist_config() {
    let dist = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist-workspace.toml"),
    )
    .unwrap();
    let get = |k: &str| {
        dist.lines()
            .find_map(|l| {
                let (key, v) = l.split_once('=')?;
                (key.trim() == k).then(|| v.trim().trim_matches('"').to_string())
            })
            .unwrap_or_default()
    };
    let name = format!("{}/{}", get("npm-scope"), get("npm-package"));
    assert_eq!(name, stackr_core::selfupdate::NPM_PACKAGE);
}

#[test]
fn reserved_ids_rejected_for_user_apps() {
    let e = Env::new();
    for id in ["stackr", "webui", "gui"] {
        e.write_app(
            id,
            &format!("schema: 1\nlabel: {id}\nenabled: false\ndescription: d\nexposes: [{id}x]\nsource: {{ type: script }}\nversion: v\ninstall: i\nuninstall: u\n"),
        );
        e.cmd()
            .args(["app", "validate", id])
            .assert()
            .failure()
            .stdout(predicate::str::contains("reserved"));
        e.cmd().args(["app", "new", id]).assert().failure();
    }
}

#[test]
fn core_sync_shows_env_line_changes() {
    let e = first_run();
    let f = e.app_file("ripgrep");
    let t = e
        .read(&f)
        .replacen("\n---", "\nenv: ['export STACKR_LOCAL=1']\n---", 1);
    std::fs::write(&f, t).unwrap();
    e.cmd()
        .args(["core", "sync"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "ripgrep: replacing changes its env.sh lines",
        ))
        .stderr(predicate::str::contains("- export STACKR_LOCAL=1"));
}
