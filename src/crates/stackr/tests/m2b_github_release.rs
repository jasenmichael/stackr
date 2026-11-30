//! M2b: github-release source end-to-end against a mocked GitHub.

mod common;
use common::Env;
use predicates::prelude::*;
use sha2::Digest;

fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (name, data) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        b.append_data(&mut h, name, *data).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}

fn hex(b: &[u8]) -> String {
    sha2::Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

const APP: &str = r#"schema: 1
label: ghtool
enabled: false
description: d
exposes: [stackr-fx-gh]
source:
  type: github-release
  repo: o/ghtool
  asset: "ghtool-{os}-{arch}.tar.gz"
  bin: stackr-fx-gh
"#;

#[tokio::test(flavor = "multi_thread")]
async fn install_update_uninstall_github_release() {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let s = MockServer::start().await;
    let os = if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let arch = std::env::consts::ARCH;
    let asset = format!("ghtool-{os}-{arch}.tar.gz");
    let v1 = tar_gz(&[("ghtool/stackr-fx-gh", b"#!/bin/sh\necho ghtool 1.0.0\n")]);
    let v2 = tar_gz(&[("ghtool/stackr-fx-gh", b"#!/bin/sh\necho ghtool 2.0.0\n")]);
    let rel = |tag: &str, file: &str| {
        serde_json::json!({
            "tag_name": tag,
            "assets": [
                {"name": asset, "browser_download_url": format!("{}/dl/{file}", s.uri())},
                {"name": format!("{asset}.sha256"), "browser_download_url": format!("{}/dl/{file}.sha256", s.uri())},
            ]
        })
    };
    Mock::given(method("GET"))
        .and(path("/repos/o/ghtool/releases/tags/v1.0.0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(rel("v1.0.0", "v1")))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/repos/o/ghtool/releases/latest"))
        .respond_with(ResponseTemplate::new(200).set_body_json(rel("v2.0.0", "v2")))
        .mount(&s)
        .await;
    for (name, data) in [("v1", &v1), ("v2", &v2)] {
        Mock::given(method("GET"))
            .and(path(format!("/dl/{name}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(data.clone()))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("/dl/{name}.sha256")))
            .respond_with(
                ResponseTemplate::new(200).set_body_string(format!("{}  {asset}\n", hex(data))),
            )
            .mount(&s)
            .await;
    }
    let uri = s.uri();
    tokio::task::spawn_blocking(move || {
        let e = Env::new();
        std::fs::write(
            e.home().join(".bash_profile"),
            "export PATH=\"$HOME/.local/bin:$PATH\"\n",
        )
        .unwrap();
        e.write_app("ghtool", &format!("{APP}pin: \"1.0.0\"\n"));
        let cmd = |e: &Env| {
            let mut c = e.cmd();
            c.env("STACKR_GITHUB_API", &uri);
            c
        };
        cmd(&e)
            .args(["install", "ghtool", "--yes"])
            .assert()
            .success()
            .stdout(predicate::str::contains("sha256 verified"));
        let bin = e.home().join(".local/bin/stackr-fx-gh");
        assert!(bin.exists());
        let st = e.state();
        assert_eq!(st["apps"]["ghtool"]["files"][0], bin.display().to_string());
        let l = e.json(&["list", "--installed"]);
        assert_eq!(l[0]["version"], "1.0.0");
        // pinned: no update; --ignore-pin goes to latest
        cmd(&e)
            .args(["update", "--yes"])
            .assert()
            .success()
            .stderr(predicate::str::contains("up to date"));
        cmd(&e)
            .args(["update", "--yes", "--ignore-pin"])
            .assert()
            .success();
        assert_eq!(e.json(&["list", "--installed"])[0]["version"], "2.0.0");
        cmd(&e)
            .args(["uninstall", "ghtool", "--yes"])
            .assert()
            .success();
        assert!(!bin.exists());
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn local_bin_not_on_path_is_reported() {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let s = MockServer::start().await;
    let os = if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let asset = format!("ghtool-{os}-{}.tar.gz", std::env::consts::ARCH);
    Mock::given(method("GET"))
        .and(path("/repos/o/ghtool/releases/latest"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "tag_name": "v1.0.0",
            "assets": [{"name": asset, "browser_download_url": format!("{}/dl/a", s.uri())}]
        })))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/dl/a"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(tar_gz(&[("stackr-fx-gh", b"#!/bin/sh\necho 1.0.0\n")])),
        )
        .mount(&s)
        .await;
    let uri = s.uri();
    tokio::task::spawn_blocking(move || {
        let e = Env::new();
        e.write_app("ghtool", APP);
        e.cmd()
            .env("STACKR_GITHUB_API", &uri)
            .args(["install", "ghtool", "--yes"])
            .assert()
            .code(3)
            .stdout(predicate::str::contains("no checksum published"))
            .stderr(predicate::str::contains(
                "'stackr-fx-gh' is not on PATH in a new shell",
            ));
    })
    .await
    .unwrap();
}
