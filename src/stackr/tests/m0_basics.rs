//! M0: dir resolution, first-run sync, list/info/app/schema.

mod common;
use common::Env;
use predicates::prelude::*;

#[test]
fn first_run_copies_core_apps_disabled_and_they_validate() {
    let e = Env::bare();
    e.cmd()
        .args(["app", "validate"])
        .assert()
        .success()
        .stderr(predicate::str::contains("first run: copied"));
    let apps = e.dir().join("apps");
    for id in [
        "node",
        "bun",
        "rustup",
        "cargo",
        "ripgrep",
        "claude-code",
        "nix",
        "docker",
        "python",
        "uv",
    ] {
        let f = e.read(apps.join(id).join(format!("{id}.md")));
        assert!(f.contains("\nenabled: false\n"), "{id} not disabled");
    }
    assert!(
        e.read(e.dir().join(".core-version"))
            .starts_with(env!("CARGO_PKG_VERSION"))
    );
    let v = e.json(&["app", "validate"]);
    for item in v.as_array().unwrap() {
        assert_eq!(item["valid"], true, "{item}");
    }
    // second run: no copy message
    e.cmd()
        .args(["app", "validate"])
        .assert()
        .success()
        .stderr(predicate::str::contains("first run").not());
}

#[test]
fn stackr_dir_precedence_flag_env_default() {
    let e = Env::bare();
    let flag_dir = e.tmp.path().join("flagdir");
    e.cmd()
        .args(["--dir", flag_dir.to_str().unwrap(), "app", "validate"])
        .assert()
        .success();
    assert!(flag_dir.join("apps").exists());
    assert!(!e.dir().exists());
    e.cmd().args(["app", "validate"]).assert().success();
    assert!(e.dir().join("apps").exists(), "STACKR_DIR env used");
    e.cmd()
        .env_remove("STACKR_DIR")
        .args(["app", "validate"])
        .assert()
        .success();
    assert!(e.home().join(".stackr/apps").exists(), "default ~/.stackr");
    // ~ expansion in env value
    e.cmd()
        .env("STACKR_DIR", "~/tilde-dir")
        .args(["app", "validate"])
        .assert()
        .success();
    assert!(e.home().join("tilde-dir/apps").exists());
}

#[test]
fn dir_prints_the_resolved_path_and_does_not_create_it() {
    let e = Env::bare();
    let out = e.cmd().arg("dir").output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        e.dir().to_str().unwrap()
    );
    assert!(!e.dir().exists());
    let flag = e.tmp.path().join("flagdir");
    let out = e
        .cmd()
        .args(["--dir", flag.to_str().unwrap(), "dir"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        flag.to_str().unwrap()
    );
    assert!(!flag.exists());
}

#[test]
fn cache_commands_parse_and_show_help() {
    let e = Env::bare();
    e.cmd()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("cache"));
    for subcommand in ["status", "verify", "prune"] {
        e.cmd()
            .args(["cache", subcommand, "--help"])
            .assert()
            .success();
    }
}

#[test]
fn cache_status_supports_json_without_creating_stackr_dir() {
    let e = Env::bare();
    let cache = e.tmp.path().join("cache");
    let out = e
        .cmd()
        .env("STACKR_CACHE_DIR", &cache)
        .args(["cache", "status", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let status: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(status["root"], cache.to_string_lossy().as_ref());
    assert_eq!(status["blobs"], 0);
    assert!(!e.dir().exists());
}

#[test]
fn host_scan_prints_json_and_doctor_starts_with_host_summary() {
    let e = Env::new();
    let host = e.json(&["host", "scan"]);
    assert_eq!(host["os"], std::env::consts::OS);
    assert_eq!(host["arch"], std::env::consts::ARCH);
    assert!(
        host["machine_key"]
            .as_str()
            .is_some_and(|key| key.len() == 64)
    );
    assert!(e.dir().join("cache/host.json").is_file());

    e.cmd()
        .arg("doctor")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("host: "));
}

#[test]
fn init_yes_writes_detected_user_managers_without_bootstrapping() {
    use std::os::unix::fs::PermissionsExt;

    let e = Env::new();
    std::fs::write(
        e.dir().join("stackr.yml"),
        "shell: zsh\n# keep this comment\nskills:\n  - example/skills\n",
    )
    .unwrap();
    std::fs::create_dir_all(e.bin()).unwrap();
    for manager in ["npm", "apt-get"] {
        let path = e.bin().join(manager);
        std::fs::write(&path, "#!/bin/sh\nexit 99\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    e.cmd()
        .env("PATH", e.bin())
        .args(["init", "--yes"])
        .assert()
        .success();

    let text = e.read(e.dir().join("stackr.yml"));
    assert!(text.contains("shell: zsh\n# keep this comment\n"));
    assert!(text.contains("skills:\n  - example/skills\n"));
    assert!(text.contains(
        "providers:\n  enabled: [npm]\n  prefer: [npm]\n  allow_sudo: []\n  min_trust: community\n"
    ));
    assert!(!text.contains("nix"));
    assert!(!text.contains("apt"));
    assert!(
        !e.dir().join("state.json").exists(),
        "init --yes must not install or adopt a manager"
    );
}

#[test]
fn init_bootstrap_nix_uses_the_core_nix_install_plan() {
    let e = Env::bare();
    e.cmd().args(["app", "validate"]).assert().success();
    let _ = std::fs::remove_file(e.dir().join("cache/host.json"));
    std::fs::create_dir_all(e.bin()).unwrap();

    let output = e
        .cmd()
        .env("PATH", e.bin())
        .args(["init", "--bootstrap", "nix", "--yes", "--dry-run", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["steps"][0]["app"], "nix");
    let command = plan["steps"][0]["command"]["script"].as_str().unwrap();
    assert!(command.contains("installer_sha256="));
    assert!(!command.contains("curl | sh"));
    assert!(
        !e.dir().join("stackr.yml").exists(),
        "dry-run must not write provider preferences"
    );
}

#[test]
fn init_rejects_other_bootstrap_managers_without_writing_config() {
    let e = Env::new();
    e.cmd()
        .args(["init", "--bootstrap", "apt", "--yes"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("supported: nix"));
    assert!(!e.dir().join("stackr.yml").exists());
}

#[test]
fn list_json_shape_and_filters() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    e.fixture_app("beta", "stackr-fx-beta", "");
    let txt = e
        .read(e.app_file("beta"))
        .replace("enabled: false", "enabled: true");
    std::fs::write(e.app_file("beta"), txt).unwrap();
    let all = e.json(&["list"]);
    let arr = all.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    for k in [
        "id",
        "label",
        "enabled",
        "installed",
        "version",
        "pin",
        "latest",
        "notes",
        "valid",
    ] {
        assert!(arr[0].get(k).is_some(), "missing {k}");
    }
    let en = e.json(&["list", "--enabled"]);
    assert_eq!(en.as_array().unwrap().len(), 1);
    assert_eq!(en[0]["id"], "beta");
    let dis = e.json(&["list", "--disabled"]);
    assert_eq!(dis[0]["id"], "alpha");
    assert_eq!(
        e.json(&["list", "--installed"]).as_array().unwrap().len(),
        0
    );
}

#[test]
fn info_shows_resolved_commands_and_body() {
    let e = Env::new();
    e.write_app("rg2", "schema: 1\nlabel: RG\nenabled: false\ndescription: d\nexposes: [stackr-fx-rg]\nsource: { type: cargo, package: ripgrep }\n");
    e.cmd()
        .args(["info", "rg2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("cargo install --locked ripgrep"))
        .stdout(predicate::str::contains("crates:ripgrep"))
        .stdout(predicate::str::contains("body"));
    let j = e.json(&["info", "rg2"]);
    assert_eq!(
        j["resolved"]["uninstall"]["script"],
        "cargo uninstall ripgrep"
    );
}

#[test]
fn schema_two_sources_follow_provider_preference_without_implicit_fallback() {
    let e = Env::new();
    e.write_app(
        "multi",
        "schema: 2\nlabel: Multi\nenabled: false\ndescription: d\nexposes: [multi]\nsources:\n  appimage: { url: \"https://example.com/multi.AppImage\", bin: multi }\n  github-release: { repo: acme/multi, asset: \"multi-*.tgz\", bin: multi }\n",
    );
    std::fs::write(
        e.dir().join("stackr.yml"),
        "providers:\n  enabled: [appimage, github-release]\n  prefer: [github-release]\n  allow_sudo: []\n  min_trust: community\n",
    )
    .unwrap();
    let info = e.json(&["info", "multi"]);
    assert_eq!(info["resolved"]["install"]["kind"], "github-install");

    std::fs::write(
        e.dir().join("stackr.yml"),
        "providers:\n  enabled: [npm]\n  prefer: [npm]\n  allow_sudo: []\n  min_trust: community\n",
    )
    .unwrap();
    e.cmd()
        .args(["info", "multi"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no declared source is enabled"));
}

#[test]
fn override_command_persists_provider_choice_and_shows_status() {
    let e = Env::new();
    e.write_app(
        "multi",
        "schema: 2\nlabel: Multi\nenabled: false\ndescription: d\nexposes: [multi]\nsources:\n  appimage: { url: \"https://example.com/multi.AppImage\", bin: multi }\n  github-release: { repo: acme/multi, asset: \"multi-*.tgz\", bin: multi }\n",
    );
    std::fs::write(
        e.dir().join("stackr.yml"),
        "providers:\n  enabled: [appimage, github-release]\n  prefer: [appimage]\n  allow_sudo: []\n  min_trust: community\n",
    )
    .unwrap();

    e.cmd()
        .args([
            "override",
            "multi",
            "--mode",
            "provider",
            "--provider",
            "github-release",
            "--reason",
            "local policy",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "multi: override provider (github-release)",
        ));

    let path = e.dir().join("config/apps/multi.yml");
    let config = e.read(&path);
    assert!(config.contains("mode: provider"), "{config}");
    assert!(config.contains("provider: github-release"), "{config}");
    assert!(!config.contains("shell"), "{config}");

    let info = e.json(&["info", "multi"]);
    assert_eq!(info["override"]["mode"], "provider");
    assert_eq!(info["override"]["provider"], "github-release");
    assert_eq!(info["resolved"]["install"]["kind"], "github-install");

    let status = e.json(&["list"]);
    assert_eq!(status[0]["override"]["mode"], "provider");
    assert!(
        status[0]["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note == "override: provider (github-release)")
    );

    e.cmd()
        .args(["info", "multi"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "override:  provider (github-release)",
        ));
}

#[test]
fn override_command_validates_mode_fields() {
    let e = Env::new();
    e.fixture_app("tool", "stackr-fx-tool", "");

    e.cmd()
        .args(["override", "tool", "--mode", "provider"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("requires provider"));
    e.cmd()
        .args([
            "override",
            "tool",
            "--mode",
            "local",
            "--path",
            "~/src/tool",
            "--provider",
            "npm",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("does not allow provider"));
    e.cmd()
        .args([
            "override",
            "tool",
            "--mode",
            "provider",
            "--provider",
            "npm",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not declared"));
    assert!(!e.dir().join("config/apps/tool.yml").exists());
}

#[test]
fn unknown_id_suggests() {
    let e = Env::new();
    e.fixture_app("ripgrep", "stackr-fx-rg", "");
    e.cmd()
        .args(["info", "ripgrp"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("did you mean 'ripgrep'"));
}

#[test]
fn app_new_validate_path() {
    let e = Env::new();
    e.cmd().args(["app", "new", "mytool"]).assert().success();
    let f = e.app_file("mytool");
    assert!(e.read(&f).contains("enabled: false"));
    e.cmd()
        .args(["app", "validate", "mytool"])
        .assert()
        .success();
    e.cmd()
        .args(["app", "path", "mytool"])
        .assert()
        .success()
        .stdout(predicate::str::contains("mytool.md"));
    e.cmd().args(["app", "new", "mytool"]).assert().code(1);
    e.cmd().args(["app", "new", "Bad"]).assert().code(1);
    e.cmd().args(["app", "new", "stackr"]).assert().code(1);
}

#[test]
fn app_validate_reports_errors_json() {
    let e = Env::new();
    e.write_app("broken", "schema: 1\nlabel: B\nenabled: false\ndescription: d\nsource: { type: script }\nversion_regex: '('\n");
    e.write_app("dep", "schema: 1\nlabel: D\nenabled: false\ndescription: d\nexposes: [x]\nsource: { type: npm, package: x }\ndepends: [ghost]\n");
    let out = e
        .cmd()
        .args(["app", "validate", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let errs = |id: &str| -> String {
        v.as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()["errors"]
            .to_string()
    };
    assert!(errs("broken").contains("install is required"));
    assert!(errs("broken").contains("does not compile"));
    assert!(errs("dep").contains("unknown app 'ghost'"));
}

#[test]
fn schema_prints_json_schema() {
    let e = Env::new();
    let out = e.cmd().arg("schema").output().unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v.to_string().contains("exposes"));
}

#[test]
fn app_pin_line_edit() {
    let e = Env::new();
    e.fixture_app("alpha", "stackr-fx-alpha", "");
    let before = e.read(e.app_file("alpha"));
    e.cmd()
        .args(["app", "pin", "alpha", "1.2.3"])
        .assert()
        .success();
    let pinned = e.read(e.app_file("alpha"));
    assert_eq!(
        pinned,
        before.replace("label: alpha\n", "label: alpha\npin: \"1.2.3\"\n")
    );
    e.cmd()
        .args(["app", "pin", "alpha", "--clear"])
        .assert()
        .success();
    assert_eq!(e.read(e.app_file("alpha")), before);
}

#[test]
fn apply_empty_desired_state_is_noop() {
    let e = Env::new();
    e.cmd()
        .args(["apply"])
        .assert()
        .success()
        .stderr(predicate::str::contains("nothing to apply"));
}

#[test]
fn install_package_dry_run_reports_when_unresolved() {
    let e = Env::new();
    // Offline registries: nothing resolves.
    e.cmd()
        .args([
            "--dry-run",
            "install-package",
            "definitely-not-a-real-pkg-zzzz",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no provider"));
}

#[test]
fn search_includes_custom_recipe_matches() {
    let e = Env::new();
    e.write_app(
        "my-custom-tool",
        r#"schema: 1
label: My Custom Tool
enabled: false
description: unique-custom-needle-xyz
exposes: [my-custom-tool]
source: { type: script }
install: "true"
uninstall: "true"
"#,
    );
    let v = e.json(&["search", "unique-custom-needle-xyz"]);
    let arr = v.as_array().expect("array");
    assert!(
        arr.iter().any(|h| {
            h["kind"] == "recipe" && h["name"] == "my-custom-tool" && h["provider"] == "recipe"
        }),
        "{v}"
    );
}

#[test]
fn providers_prefer_show_and_set_order() {
    let e = Env::new();
    e.cmd()
        .args(["providers", "prefer"])
        .assert()
        .success()
        .stdout(predicate::str::contains("providers.prefer: (empty"));
    e.cmd()
        .args(["providers", "prefer", "npm", "cargo", "nix"])
        .assert()
        .success();
    let listed = e.json(&["providers", "prefer"]);
    assert_eq!(listed, serde_json::json!(["npm", "cargo", "nix"]));
    let yml = e.read(e.dir().join("stackr.yml"));
    assert!(yml.contains("prefer: [npm, cargo, nix]"), "{yml}");
}

#[test]
fn packages_list_add_remove_round_trip() {
    let e = Env::new();
    e.cmd()
        .args(["packages", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("packages: (empty)"));
    e.cmd()
        .args(["packages", "add", "ripgrep"])
        .assert()
        .success();
    e.cmd().args(["packages", "add", "jq"]).assert().success();
    let yml = e.read(e.dir().join("stackr.yml"));
    assert!(yml.contains("packages:\n  - ripgrep\n  - jq\n"), "{yml}");
    let listed = e.json(&["packages", "list"]);
    assert_eq!(listed, serde_json::json!(["ripgrep", "jq"]));
    e.cmd()
        .args(["packages", "remove", "ripgrep"])
        .assert()
        .success();
    let listed = e.json(&["packages", "list"]);
    assert_eq!(listed, serde_json::json!(["jq"]));
}
