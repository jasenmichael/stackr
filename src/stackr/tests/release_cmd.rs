mod common;

use common::Env;
use std::path::Path;
use std::process::Command;

const MANIFEST: &str = r#"
[workspace.package]
version = "0.0.1"

[workspace.dependencies]
stackr-core = { path = "stackr-core", version = "=0.0.1" }
"#;

const LOCK: &str = r#"
[[package]]
name = "stackr-cli"
version = "0.0.1"

[[package]]
name = "stackr-core"
version = "0.0.1"

[[package]]
name = "stackr-gui"
version = "0.0.1"

[[package]]
name = "stackr-mcp"
version = "0.0.1"

[[package]]
name = "stackr-mcp-server"
version = "0.0.1"

[[package]]
name = "stackr-services"
version = "0.0.1"
"#;

const VERSION: &str = "# Do not edit by hand.\n0.0.1\n";

const PACKAGE_JSON: &str =
    "{\n  \"name\": \"@jasenmichael/stackr\",\n  \"version\": \"0.0.1\"\n}\n";

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn repo_with(message: &str) -> (Env, std::path::PathBuf) {
    let e = Env::bare();
    let repo = e.tmp.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::write(repo.join("src/Cargo.toml"), MANIFEST).unwrap();
    std::fs::write(repo.join("src/Cargo.lock"), LOCK).unwrap();
    std::fs::write(repo.join("VERSION"), VERSION).unwrap();
    std::fs::create_dir_all(repo.join("src/npm")).unwrap();
    std::fs::write(repo.join("src/npm/package.json"), PACKAGE_JSON).unwrap();
    git(&repo, &["init", "-b", "main"]);
    git(&repo, &["config", "commit.gpgsign", "false"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    git(&repo, &["config", "user.name", "test"]);
    git(
        &repo,
        &["add", "VERSION", "src/Cargo.toml", "src/Cargo.lock", "src"],
    );
    git(&repo, &["commit", "-m", "chore: start"]);
    git(&repo, &["tag", "v0.0.1"]);
    std::fs::write(repo.join("note"), "x").unwrap();
    git(&repo, &["add", "note"]);
    git(&repo, &["commit", "-m", message]);
    (e, repo)
}

#[test]
fn feat_commit_sets_the_minor_and_a_second_look_stays_there() {
    let (e, repo) = repo_with("feat: add a window");
    let out = e
        .cmd()
        .current_dir(&repo)
        .args(["release"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "0.1.0");

    e.cmd()
        .current_dir(&repo)
        .args(["release", "--write"])
        .assert()
        .success()
        .stdout("0.1.0\n");
    let toml = std::fs::read_to_string(repo.join("src/Cargo.toml")).unwrap();
    assert!(toml.contains("version = \"0.1.0\"\n"));
    assert!(toml.contains("version = \"=0.1.0\" }"));
    let pkg = std::fs::read_to_string(repo.join("src/npm/package.json")).unwrap();
    assert!(pkg.contains("\"version\": \"0.1.0\""));
    let lock = std::fs::read_to_string(repo.join("src/Cargo.lock")).unwrap();
    assert!(lock.contains("name = \"stackr-gui\"\nversion = \"0.1.0\""));
    assert_eq!(
        std::fs::read_to_string(repo.join("VERSION")).unwrap(),
        "# Do not edit by hand.\n0.1.0\n"
    );

    let again = e
        .cmd()
        .current_dir(&repo)
        .args(["release"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(again.stdout).unwrap().trim(), "0.1.0");
}

#[test]
fn docs_commits_do_not_release() {
    let (e, repo) = repo_with("docs: readme");
    e.cmd()
        .current_dir(&repo)
        .args(["release"])
        .assert()
        .success()
        .stdout("none\n");
    let toml = std::fs::read_to_string(repo.join("src/Cargo.toml")).unwrap();
    assert!(toml.contains("version = \"0.0.1\""));
    assert_eq!(
        std::fs::read_to_string(repo.join("VERSION")).unwrap(),
        VERSION
    );
}

#[test]
fn github_squash_release_title_with_feat_bullets_publishes() {
    let msg = "release v0.5.0 (#23)\n\n* fix(webui): bind localhost\n* feat: add a window\n";
    let (e, repo) = repo_with(msg);
    e.cmd()
        .current_dir(&repo)
        .args(["release"])
        .assert()
        .success()
        .stdout("0.1.0\n");
}
