//! `source: nix` with a fake `nix` (no network, no real store).

mod common;
use common::Env;

const FAKE_NIX: &str = r#"#!/bin/sh
# Minimal nix profile for tests: install/remove under ~/.nix-profile/bin.
set -e
prof="$HOME/.nix-profile/bin"
log="$HOME/.fake-nix/log"
mkdir -p "$HOME/.fake-nix" "$prof"
# drop leading feature flags: nix --extra-experimental-features "…" profile …
while [ $# -gt 0 ]; do
  case "$1" in
    --extra-experimental-features) shift 2 ;;
    *) break ;;
  esac
done
cmd="$1"; shift || true
sub="$1"; shift || true
case "$cmd $sub" in
  "profile add"|"profile install")
    flake="$1"
    pkg="${flake#nixpkgs#}"
    printf '#!/bin/sh\necho "%s 2.1.0"\n' "$pkg" > "$prof/$pkg"
    chmod +x "$prof/$pkg"
    echo "add $pkg" >> "$log"
    ;;
  "profile remove")
    # --regex NAME
    while [ $# -gt 0 ]; do
      case "$1" in
        --regex) name="$2"; shift 2 ;;
        *) shift ;;
      esac
    done
    name="${name:-}"
    rm -f "$prof/$name"
    echo "rm $name" >> "$log"
    ;;
  *)
    echo "fake nix: $cmd $sub $*" >&2
    exit 1
    ;;
esac
"#;

fn fake_nix(e: &Env) {
    std::fs::create_dir_all(e.bin()).unwrap();
    let f = e.bin().join("nix");
    std::fs::write(&f, FAKE_NIX).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Fresh-shell PATH includes nix profile + fake nix bin (same as nix.sh would).
    let prof = e.home().join(".bash_profile");
    let t = e.read(&prof);
    std::fs::write(
        &prof,
        format!("{t}export PATH=\"$HOME/bin:$HOME/.nix-profile/bin:$PATH\"\n"),
    )
    .unwrap();
}

fn cmd(e: &Env) -> assert_cmd::Command {
    let mut c = e.cmd();
    c.env(
        "PATH",
        format!(
            "{}:{}:/usr/local/bin:/usr/bin:/bin",
            e.bin().display(),
            e.home().join(".nix-profile/bin").display()
        ),
    );
    c
}

fn nix_app(e: &Env, id: &str, extra: &str) {
    e.write_app(
        id,
        &format!(
            "schema: 1\nlabel: {id}\nenabled: false\ndescription: d\nexposes: [{id}]\nsource: {{ type: nix, package: {id} }}\n{extra}"
        ),
    );
}

#[test]
fn nix_source_installs_into_profile_and_path_refresh_finds_it() {
    let e = Env::new();
    fake_nix(&e);
    nix_app(&e, "fxtool", "");
    cmd(&e)
        .args(["install", "fxtool", "--yes"])
        .assert()
        .success();
    let st = e.state();
    assert_eq!(st["apps"]["fxtool"]["installed_by_stackr"], true, "{st}");
    // nix source adds no env lines; profile is already on PATH via test bash_profile.
    let l = e.json(&["list", "--installed"]);
    let tool = l
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "fxtool")
        .unwrap()
        .clone();
    assert_eq!(tool["version"], "2.1.0", "{l}");
    nix_app(&e, "fxother", "pin: \"1.4\"\n");
    cmd(&e)
        .args(["install", "fxother", "--yes"])
        .assert()
        .success();
    let log = e.read(e.home().join(".fake-nix/log"));
    assert!(log.contains("add fxtool\n"), "{log}");
    assert!(log.contains("add fxother\n"), "{log}");
    cmd(&e)
        .args(["update", "fxtool", "--yes"])
        .assert()
        .success();
    cmd(&e)
        .args(["uninstall", "fxtool", "fxother", "--yes"])
        .assert()
        .success();
    let log = e.read(e.home().join(".fake-nix/log"));
    assert!(
        log.contains("rm fxtool\n") && log.contains("rm fxother\n"),
        "{log}"
    );
    let l = e.json(&["list", "--installed"]);
    assert_eq!(l, serde_json::json!([]), "{l}");
}

#[test]
fn env_lines_in_dependency_order_and_post_install_sees_new_path() {
    let e = Env::new();
    fake_nix(&e);
    e.write_app(
        "base",
        "schema: 1\nlabel: base\nenabled: false\ndescription: d\nexposes: [stackr-fx-base]\n\
         source: { type: script }\nversion: echo 1.0.0\n\
         install: mkdir -p \"$HOME/basebin\" && printf '#!/bin/sh\\necho 1.0.0\\n' > \"$HOME/basebin/stackr-fx-base\" && chmod +x \"$HOME/basebin/stackr-fx-base\"\n\
         uninstall: rm -rf \"$HOME/basebin\"\n\
         env: ['export PATH=\"$HOME/basebin:$PATH\"']\n",
    );
    nix_app(
        &e,
        "fxtool",
        "depends: [base]\npost_install: fxtool && stackr-fx-base > \"$HOME/post.out\"\n",
    );
    cmd(&e)
        .args(["install", "fxtool", "--yes"])
        .assert()
        .success();
    assert_eq!(e.read(e.home().join("post.out")).trim(), "1.0.0");
    let env_sh = e.read(e.dir().join("env.sh"));
    assert!(env_sh.contains("# base"), "{env_sh}");
    assert!(env_sh.contains("basebin"), "{env_sh}");
    // nix source adds no implicit env block for fxtool
    assert!(!env_sh.contains("# fxtool"), "{env_sh}");
    cmd(&e)
        .args(["uninstall", "fxtool", "--yes"])
        .assert()
        .success();
    let env_sh = e.read(e.dir().join("env.sh"));
    assert!(env_sh.contains("basebin"), "{env_sh}");
}

#[test]
fn nix_source_depends_on_nix_when_present() {
    let e = Env::new();
    fake_nix(&e);
    e.fixture_app("nix", "stackr-fx-nix", "");
    nix_app(&e, "fxtool", "");
    let p = e.json(&["install", "fxtool", "--dry-run"]);
    let steps: Vec<String> = p["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["app"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(steps.len(), 2, "{p}");
    assert_eq!(steps[0], "nix", "{p}");
    assert_eq!(steps[1], "fxtool", "{p}");
}

#[tokio::test(flavor = "multi_thread")]
async fn nixhub_check() {
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/resolve"))
        .and(query_param("name", "fxtool"))
        .and(query_param("version", "latest"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"name": "fxtool", "version": "2.3.0"})),
        )
        .mount(&s)
        .await;
    let uri = s.uri();
    tokio::task::spawn_blocking(move || {
        let e = Env::new();
        fake_nix(&e);
        nix_app(&e, "fxtool", "");
        cmd(&e)
            .args(["install", "fxtool", "--yes"])
            .assert()
            .success();
        let out = e
            .cmd()
            .env("STACKR_NIXHUB_API", &uri)
            .args(["check", "fxtool", "--json"])
            .output()
            .unwrap();
        let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(r[0]["latest"], "2.3.0", "{r}");
        assert_eq!(r[0]["status"], "update-available", "{r}");
    })
    .await
    .unwrap();
}
