//! `source: devbox` with a fake `devbox` (no Nix, no network).

mod common;
use common::Env;

const FAKE_DEVBOX: &str = r#"#!/bin/sh
# Like Devbox 0.23: add/rm only edit the manifest; `shellenv --recompute` builds the profile.
d="$HOME/.fake-devbox"; prof="$d/bin"
case "$1 $2" in
  "version ") echo 0.23.0 ;;
  "global add") mkdir -p "$d"; echo "${3%@*}" >> "$d/manifest"; echo "$3" >> "$d/log" ;;
  "global update") echo "update $3" >> "$d/log" ;;
  "global rm") grep -vx "$3" "$d/manifest" > "$d/m.tmp"; mv "$d/m.tmp" "$d/manifest"; echo "rm $3" >> "$d/log" ;;
  "global shellenv")
    if [ "$3" = --recompute ]; then
      rm -rf "$prof"; mkdir -p "$prof"
      while read -r pkg; do
        printf '#!/bin/sh\necho "%s 2.1.0"\n' "$pkg" > "$prof/$pkg"; chmod +x "$prof/$pkg"
      done < "$d/manifest"
    fi
    echo "export PATH=\"$prof:\$PATH\"" ;;
  *) echo "fake devbox: $*" >&2; exit 1 ;;
esac
"#;

/// A fake `devbox` in ~/bin, ahead of any real one on PATH (also in fresh login
/// shells). It keeps a "global profile" in ~/.fake-devbox/bin.
fn fake_devbox(e: &Env) {
    std::fs::create_dir_all(e.bin()).unwrap();
    let f = e.bin().join("devbox");
    std::fs::write(&f, FAKE_DEVBOX).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    let prof = e.home().join(".bash_profile");
    let t = e.read(&prof);
    std::fs::write(&prof, format!("{t}export PATH=\"$HOME/bin:$PATH\"\n")).unwrap();
}

/// `stackr` with the fake devbox first on PATH.
fn cmd(e: &Env) -> assert_cmd::Command {
    let mut c = e.cmd();
    c.env(
        "PATH",
        format!("{}:/usr/local/bin:/usr/bin:/bin", e.bin().display()),
    );
    c
}

fn devbox_app(e: &Env, id: &str, extra: &str) {
    e.write_app(
        id,
        &format!(
            "schema: 1\nlabel: {id}\nenabled: false\ndescription: d\nexposes: [{id}]\nsource: {{ type: devbox, package: {id} }}\n{extra}"
        ),
    );
}

#[test]
fn devbox_source_installs_into_global_profile_and_path_refresh_finds_it() {
    let e = Env::new();
    fake_devbox(&e);
    devbox_app(&e, "fxtool", "");
    cmd(&e)
        .args(["install", "fxtool", "--yes"])
        .assert()
        .success();
    let st = e.state();
    assert_eq!(st["apps"]["fxtool"]["installed_by_stackr"], true, "{st}");
    // the shellenv line lives in env.sh; each rc file only sources env.sh, once
    let env_sh = e.read(e.dir().join("env.sh"));
    assert_eq!(
        env_sh.matches("devbox global shellenv").count(),
        1,
        "{env_sh}"
    );
    for rc in [".bash_profile", ".bashrc", ".profile"] {
        let s = e.read(e.home().join(rc));
        assert_eq!(s.matches("# added by stackr").count(), 1, "{rc}: {s}");
        assert!(!s.contains("devbox global shellenv"), "{rc}: {s}");
    }
    let l = e.json(&["list", "--installed"]);
    let tool = l
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "fxtool")
        .unwrap()
        .clone();
    assert_eq!(tool["version"], "2.1.0", "{l}");
    // a second devbox app doesn't add the line again
    devbox_app(&e, "fxother", "pin: \"1.4\"\n");
    cmd(&e)
        .args(["install", "fxother", "--yes"])
        .assert()
        .success();
    let env_sh = e.read(e.dir().join("env.sh"));
    assert_eq!(env_sh.matches("devbox global shellenv").count(), 1);
    let prof = e.read(e.home().join(".bash_profile"));
    assert_eq!(prof.matches("# added by stackr").count(), 1);
    let log = e.read(e.home().join(".fake-devbox/log"));
    assert!(log.contains("fxtool\n"), "{log}");
    assert!(log.contains("fxother@1.4\n"), "{log}");
    // update without a pin = devbox global update
    cmd(&e)
        .args(["update", "fxtool", "--yes"])
        .assert()
        .success();
    // uninstall
    cmd(&e)
        .args(["uninstall", "fxtool", "fxother", "--yes"])
        .assert()
        .success();
    let log = e.read(e.home().join(".fake-devbox/log"));
    assert!(
        log.contains("rm fxtool\n") && log.contains("rm fxother\n"),
        "{log}"
    );
    let l = e.json(&["list", "--installed"]);
    assert_eq!(l, serde_json::json!([]), "{l}");
    // nothing installed by stackr needs shell setup any more
    assert!(!e.dir().join("env.sh").exists());
}

#[test]
fn env_lines_in_dependency_order_and_post_install_sees_new_path() {
    let e = Env::new();
    fake_devbox(&e);
    // `base` exposes a tool from a dir that only its env line puts on PATH
    e.write_app(
        "base",
        "schema: 1\nlabel: base\nenabled: false\ndescription: d\nexposes: [stackr-fx-base]\n\
         source: { type: script }\nversion: echo 1.0.0\n\
         install: mkdir -p \"$HOME/basebin\" && printf '#!/bin/sh\\necho 1.0.0\\n' > \"$HOME/basebin/stackr-fx-base\" && chmod +x \"$HOME/basebin/stackr-fx-base\"\n\
         uninstall: rm -rf \"$HOME/basebin\"\n\
         env: ['export PATH=\"$HOME/basebin:$PATH\"']\n",
    );
    // post_install runs only after PATH includes what the install added
    devbox_app(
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
    let (b, f) = (
        env_sh.find("# base").unwrap(),
        env_sh.find("# fxtool").unwrap(),
    );
    assert!(b < f, "dependencies first: {env_sh}");
    cmd(&e)
        .args(["uninstall", "fxtool", "--yes"])
        .assert()
        .success();
    let env_sh = e.read(e.dir().join("env.sh"));
    assert!(!env_sh.contains("devbox global shellenv"), "{env_sh}");
    assert!(env_sh.contains("basebin"), "{env_sh}");
}

#[test]
fn devbox_source_depends_on_devbox_and_nix_when_present() {
    let e = Env::new();
    fake_devbox(&e);
    // fixture ids `devbox` and `nix` expose fake names, so they plan as not installed
    e.fixture_app("devbox", "stackr-fx-devbox", "");
    e.fixture_app("nix", "stackr-fx-nix", "");
    devbox_app(&e, "fxtool", "");
    let p = e.json(&["install", "fxtool", "--dry-run"]);
    let steps: Vec<String> = p["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["app"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(steps.len(), 3, "{p}");
    assert_eq!(steps[2], "fxtool", "{p}");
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
        fake_devbox(&e);
        devbox_app(&e, "fxtool", "");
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
