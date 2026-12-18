//! M3b: external stacks (.agents/docs/spec-stacks.md).

mod common;
use common::Env;
use predicates::prelude::*;
use std::path::{Path, PathBuf};

fn stack_app(root: &Path, id: &str, extra: &str) {
    let d = root.join(id);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join(format!("{id}.md")),
        format!(
            r#"---
schema: 1
label: {id}
enabled: false
description: stack app {id}
exposes: [stackr-fx-{id}]
source: {{ type: script }}
version: stackr-fx-{id} --version
install: ./install.sh
uninstall: rm -f "$HOME/bin/stackr-fx-{id}"
{extra}---
# {id}
"#
        ),
    )
    .unwrap();
    let sh = d.join("install.sh");
    std::fs::write(&sh, format!(r#"#!/bin/sh
set -e
mkdir -p "$HOME/bin"
printf '#!/bin/sh\necho "{id} 1.0.0"\n' > "$HOME/bin/stackr-fx-{id}"
chmod +x "$HOME/bin/stackr-fx-{id}"
grep -q HOME/bin "$HOME/.bash_profile" || echo 'export PATH="$HOME/bin:$PATH"' >> "$HOME/.bash_profile"
"#)).unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(&sh)
        .status()
        .unwrap();
}

/// Serializes fixture git with the leak test that mutates process `GIT_*`.
static GIT_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Drop every `GIT_*` var so fixture git never inherits hook env (pre-push sets
/// `GIT_DIR` / `GIT_INDEX_FILE` / `GIT_WORK_TREE` and would redirect commits).
fn clear_leaked_git_env(cmd: &mut std::process::Command) {
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(key);
        }
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let _lock = GIT_ENV_LOCK.lock().unwrap();
    git_unlocked(dir, args)
}

fn git_unlocked(dir: &Path, args: &[&str]) -> String {
    let mut cmd = std::process::Command::new("git");
    clear_leaked_git_env(&mut cmd);
    let out = cmd
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Prove pre-push-style `GIT_*` poison cannot redirect fixture git into another path.
#[test]
fn git_helper_ignores_leaked_pre_push_git_env() {
    let _lock = GIT_ENV_LOCK.lock().unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let fixture = tmp.path().join("fixture");
    std::fs::create_dir_all(&fixture).unwrap();
    let poison_dir = tmp.path().join("poison.git");
    let poison_index = tmp.path().join("poison.index");
    let poison_wt = tmp.path().join("poison-wt");

    let keys = ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"];
    let prev: Vec<_> = keys.iter().map(|k| (*k, std::env::var_os(k))).collect();
    struct Restore(Vec<(&'static str, Option<std::ffi::OsString>)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            for (k, v) in self.0.drain(..) {
                // SAFETY: held under LOCK; only this test mutates these keys; restored here.
                unsafe {
                    match v {
                        Some(val) => std::env::set_var(k, val),
                        None => std::env::remove_var(k),
                    }
                }
            }
        }
    }
    let _restore = Restore(prev);
    // SAFETY: see Restore; serialized by LOCK.
    unsafe {
        std::env::set_var("GIT_DIR", &poison_dir);
        std::env::set_var("GIT_INDEX_FILE", &poison_index);
        std::env::set_var("GIT_WORK_TREE", &poison_wt);
    }

    // Control: unsanitized git inherits the poison and inits at GIT_DIR, not cwd.
    let unsanitized = std::process::Command::new("git")
        .args(["-c", "init.defaultBranch=main", "init"])
        .current_dir(&fixture)
        .output()
        .unwrap();
    assert!(
        unsanitized.status.success(),
        "git init under GIT_DIR poison: {}",
        String::from_utf8_lossy(&unsanitized.stderr)
    );
    assert!(
        poison_dir.is_dir(),
        "unsanitized git should create the poisoned GIT_DIR"
    );
    assert!(
        !fixture.join(".git").exists(),
        "unsanitized git must not init inside the fixture cwd"
    );
    std::fs::remove_dir_all(&poison_dir).unwrap();

    // Helper scrubs GIT_* — init/commit must land in the fixture only.
    git_unlocked(&fixture, &["init"]);
    std::fs::write(fixture.join("f"), "x").unwrap();
    git_unlocked(&fixture, &["add", "f"]);
    git_unlocked(&fixture, &["commit", "-m", "t"]);
    assert!(fixture.join(".git").is_dir());
    assert!(
        !poison_dir.exists(),
        "fixture git must not recreate the poisoned GIT_DIR"
    );
    assert!(!git_unlocked(&fixture, &["rev-parse", "HEAD"]).is_empty());
}

fn stack_json(e: &Env) -> serde_json::Value {
    serde_json::from_str(&e.read(e.dir().join("stacks.json"))).unwrap()
}

fn local_stack(e: &Env) -> PathBuf {
    let s = e.tmp.path().join("mystack");
    stack_app(&s, "one", "");
    stack_app(&s, "two", "depends: [one]\n");
    std::fs::write(
        s.join("stack.yml"),
        "name: my-stack\ndescription: test stack\ndefault: [two]\n",
    )
    .unwrap();
    std::fs::create_dir_all(s.join("docs")).unwrap(); // non-app dirs are ignored
    s
}

#[test]
fn add_local_dir_stack() {
    let e = Env::new();
    let s = local_stack(&e);
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicate::str::contains("added stack 'my-stack' (2 apps)"));
    assert!(e.read(e.app_file("one")).contains("enabled: false"));
    assert!(e.dir().join("apps/one/install.sh").exists());
    let j = stack_json(&e);
    assert_eq!(j["stacks"]["my-stack"]["kind"], "path");
    assert_eq!(
        j["stacks"]["my-stack"]["apps"],
        serde_json::json!(["one", "two"])
    );
    let l = e.json(&["stack", "list"]);
    assert_eq!(l["stacks"]["my-stack"]["description"], "test stack");
    e.cmd()
        .args(["stack", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("my-stack"));
    // re-adding is an error
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("already added"));
    e.cmd().args(["app", "validate"]).assert().success();
}

#[test]
fn manifest_default_enable_and_install_non_interactive() {
    let e = Env::new();
    let s = local_stack(&e);
    e.cmd()
        .args([
            "stack",
            "add",
            s.to_str().unwrap(),
            "--enable",
            "default",
            "--install",
            "--yes",
        ])
        .assert()
        .success();
    // `two` is the default; `one` comes along as its dependency
    assert!(e.bin().join("stackr-fx-two").exists());
    assert!(e.bin().join("stackr-fx-one").exists());
    assert!(e.read(e.app_file("two")).contains("enabled: true"));
    assert_eq!(e.state()["apps"]["two"]["installed_by_stackr"], true);
}

#[test]
fn enable_list_without_install() {
    let e = Env::new();
    let s = local_stack(&e);
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap(), "--enable", "one"])
        .assert()
        .success();
    assert!(e.read(e.app_file("one")).contains("enabled: true"));
    assert!(e.read(e.app_file("two")).contains("enabled: false"));
    assert!(!e.bin().join("stackr-fx-one").exists());
}

#[test]
fn sync_new_changed_keep_replace() {
    let e = Env::new();
    let s = local_stack(&e);
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap(), "--enable", "one"])
        .assert()
        .success();
    e.cmd()
        .args(["app", "pin", "one", "1.0.0"])
        .assert()
        .success();
    // upstream: new app, changed app
    stack_app(&s, "three", "");
    let f = s.join("one/one.md");
    std::fs::write(
        &f,
        std::fs::read_to_string(&f)
            .unwrap()
            .replace("stack app one", "stack app one v2"),
    )
    .unwrap();
    // non-interactive: new copied, changed kept
    e.cmd()
        .args(["stack", "sync"])
        .assert()
        .success()
        .stderr(predicate::str::contains("new app from 'my-stack': three"))
        .stderr(predicate::str::contains("kept your version of: one"));
    assert!(!e.read(e.app_file("one")).contains("v2"));
    assert_eq!(
        stack_json(&e)["stacks"]["my-stack"]["apps"],
        serde_json::json!(["one", "three", "two"])
    );
    // --replace-all: replaced, enabled + pin preserved, .bak written
    let before = e.read(e.app_file("one"));
    e.cmd()
        .args(["stack", "sync", "my-stack", "--replace-all"])
        .assert()
        .success()
        .stderr(predicate::str::contains("replaced: one"));
    let now = e.read(e.app_file("one"));
    assert!(now.contains("v2"));
    assert!(now.contains("enabled: true"));
    assert!(now.contains("pin: \"1.0.0\""));
    assert_eq!(e.read(e.dir().join("apps/one/one.md.bak")), before);
    // up to date afterwards
    e.cmd()
        .args(["stack", "sync"])
        .assert()
        .success()
        .stderr(predicate::str::contains("up to date"));
    // removed upstream: left in place, ownership dropped
    std::fs::remove_dir_all(s.join("three")).unwrap();
    e.cmd()
        .args(["stack", "sync"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "no longer in stack 'my-stack' (left in place): three",
        ));
    assert!(e.app_file("three").exists());
}

#[test]
fn collisions_refuse_keep_replace() {
    let e = Env::new();
    e.fixture_app("one", "stackr-fx-mine", "");
    let mine = e.read(e.app_file("one"));
    let s = local_stack(&e);
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("one (your app)"))
        .stderr(predicate::str::contains("--on-conflict"));
    assert!(!e.dir().join("stacks.json").exists(), "nothing changed");
    assert!(!e.app_file("two").exists());
    assert_eq!(e.read(e.app_file("one")), mine);
    // keep: existing file untouched and not owned by the stack
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap(), "--on-conflict", "keep"])
        .assert()
        .success()
        .stderr(predicate::str::contains("skipped existing: one"));
    assert_eq!(e.read(e.app_file("one")), mine);
    assert_eq!(
        stack_json(&e)["stacks"]["my-stack"]["apps"],
        serde_json::json!(["two"])
    );
    // replace via sync: takes over with a backup
    e.cmd()
        .args(["stack", "sync", "--on-conflict", "replace"])
        .assert()
        .success()
        .stderr(predicate::str::contains("took over: one"));
    assert!(e.read(e.app_file("one")).contains("stack app one"));
    assert_eq!(e.read(e.dir().join("apps/one/one.md.bak")), mine);
    assert_eq!(
        stack_json(&e)["stacks"]["my-stack"]["apps"],
        serde_json::json!(["one", "two"])
    );
}

#[test]
fn collision_with_core_app_and_other_stack() {
    let e = Env::bare();
    e.cmd().args(["app", "validate"]).assert().success(); // first run copies core apps
    let s = e.tmp.path().join("s1");
    stack_app(&s, "ripgrep", "");
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("ripgrep (core app)"));
    e.cmd()
        .args([
            "stack",
            "add",
            s.to_str().unwrap(),
            "--on-conflict",
            "replace",
        ])
        .assert()
        .success();
    // core sync now skips it instead of overwriting
    e.cmd()
        .args(["core", "sync", "--replace-all"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "core app 'ripgrep' is owned by stack 's1'",
        ));
    assert!(e.read(e.app_file("ripgrep")).contains("stack app ripgrep"));
    // another stack providing the same id
    let s2 = e.tmp.path().join("s2");
    stack_app(&s2, "ripgrep", "");
    e.cmd()
        .args(["stack", "add", s2.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("from stack 's1'"));
}

#[test]
fn git_remote_with_ref_and_subdir() {
    let e = Env::new();
    let repo = e.tmp.path().join("repo");
    stack_app(&repo.join("stacks/dev"), "gitapp", "");
    std::fs::write(repo.join("README.md"), "not a stack root\n").unwrap();
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "v1"]);
    git(&repo, &["tag", "v1"]);
    let v1 = git(&repo, &["rev-parse", "HEAD"]);
    let f = repo.join("stacks/dev/gitapp/gitapp.md");
    std::fs::write(
        &f,
        std::fs::read_to_string(&f)
            .unwrap()
            .replace("stack app gitapp", "stack app gitapp v2"),
    )
    .unwrap();
    stack_app(&repo.join("stacks/dev"), "later", "");
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "v2"]);
    let url = format!("file://{}", repo.display());

    // tag + subdir via the URL fragment
    e.cmd()
        .args(["stack", "add", &format!("{url}#v1:stacks/dev")])
        .assert()
        .success()
        .stderr(predicate::str::contains("added stack 'dev' (1 apps)"));
    let j = stack_json(&e);
    assert_eq!(j["stacks"]["dev"]["kind"], "git");
    assert_eq!(j["stacks"]["dev"]["ref"], "v1");
    assert_eq!(j["stacks"]["dev"]["subdir"], "stacks/dev");
    assert_eq!(j["stacks"]["dev"]["commit"], v1);
    assert!(!e.read(e.app_file("gitapp")).contains("v2"));
    assert!(!e.app_file("later").exists());
    assert!(!e.dir().join("apps/.git").exists());

    // branch + subdir via flags, under another name; a commit hash ref also works
    e.cmd()
        .args([
            "stack",
            "add",
            &url,
            "--ref",
            &v1,
            "--subdir",
            "stacks/dev",
            "--name",
            "pinned",
            "--on-conflict",
            "keep",
        ])
        .assert()
        .success();
    assert_eq!(stack_json(&e)["stacks"]["pinned"]["commit"], v1);
    e.cmd()
        .args(["stack", "remove", "pinned"])
        .assert()
        .success();
    e.cmd()
        .args([
            "stack",
            "add",
            &url,
            "--ref",
            "main",
            "--subdir",
            "stacks/dev",
            "--name",
            "head",
            "--on-conflict",
            "replace",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("took over: gitapp"));
    assert!(e.read(e.app_file("gitapp")).contains("v2"));
    assert!(e.app_file("later").exists());

    // bad ref is a clear error
    e.cmd()
        .args([
            "stack",
            "add",
            &format!("{url}#nope:stacks/dev"),
            "--name",
            "bad",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("ref 'nope' not found"));
    // missing git source
    e.cmd()
        .args(["stack", "add", "file:///nonexistent/repo.git"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("git clone failed"));
}

#[test]
fn remove_with_purge_files_keeps_enabled() {
    let e = Env::new();
    let s = local_stack(&e);
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap(), "--enable", "one"])
        .assert()
        .success();
    e.cmd()
        .args(["stack", "remove", "my-stack", "--purge-files"])
        .assert()
        .success()
        .stderr(predicate::str::contains("deleted app files: two"))
        .stderr(predicate::str::contains("kept (enabled or installed): one"));
    assert!(e.app_file("one").exists());
    assert!(!e.dir().join("apps/two").exists());
    assert!(stack_json(&e)["stacks"].get("my-stack").is_none());
    e.cmd()
        .args(["stack", "remove", "my-stack"])
        .assert()
        .code(1);
}

#[test]
fn apps_dir_as_git_repo_stays_clean() {
    let e = Env::new();
    e.fixture_app("mine", "stackr-fx-mine", "");
    let apps = e.dir().join("apps");
    std::fs::write(apps.join(".gitignore"), "# user's own ignore\n").unwrap();
    git(&apps, &["init", "-q"]);
    git(&apps, &["add", "-A"]);
    git(&apps, &["commit", "-q", "-m", "init"]);
    let s = local_stack(&e);
    e.cmd()
        .args(["stack", "add", s.to_str().unwrap()])
        .assert()
        .success();
    git(&apps, &["add", "-A"]);
    git(&apps, &["commit", "-q", "-m", "stack"]);
    // install + uninstall + checks + doctor: only enabled lines may change
    e.cmd()
        .args(["install", "mine", "one", "--yes"])
        .assert()
        .success();
    e.cmd().args(["check"]).assert().success();
    e.cmd().args(["doctor"]).assert().success();
    let status = git(&apps, &["status", "--porcelain"]);
    let mut lines: Vec<&str> = status.lines().map(str::trim).collect();
    lines.sort();
    assert_eq!(lines, vec!["M mine/mine.md", "M one/one.md"], "{status}");
    let diff = git(&apps, &["diff", "--unified=0", "--no-color"]);
    let changed: Vec<&str> = diff
        .lines()
        .filter(|l| {
            (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
        })
        .collect();
    assert_eq!(
        changed,
        vec![
            "-enabled: false",
            "+enabled: true",
            "-enabled: false",
            "+enabled: true"
        ]
    );
    git(&apps, &["commit", "-qam", "enable"]);
    // a replace writes its backup outside apps/
    let f = s.join("two/two.md");
    std::fs::write(
        &f,
        std::fs::read_to_string(&f)
            .unwrap()
            .replace("stack app two", "stack app two v2"),
    )
    .unwrap();
    e.cmd()
        .args(["stack", "sync", "--replace-all"])
        .assert()
        .success();
    let status = git(&apps, &["status", "--porcelain"]);
    assert_eq!(status, "M two/two.md");
    let backups: Vec<_> = std::fs::read_dir(e.dir().join("backups"))
        .unwrap()
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(e.read(apps.join(".gitignore")), "# user's own ignore\n");
    for f in [".lock", "logs", "cache", "state.json", "stacks.json"] {
        assert!(!apps.join(f).exists(), "{f} must live outside apps/");
    }
}
