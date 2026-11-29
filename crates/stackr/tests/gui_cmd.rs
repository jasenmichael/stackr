//! `stackr gui` launches stackr-gui, or says it would install one. No network, no real window.

mod common;
use common::Env;
use std::os::unix::fs::PermissionsExt;

fn fake_gui(dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let bin = dir.join("stackr-gui");
    std::fs::write(
        &bin,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$STACKR_GUI_LOG\"\n",
    )
    .unwrap();
    let mut perms = std::fs::metadata(&bin).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&bin, perms).unwrap();
    bin
}

#[test]
fn gui_launches_the_binary_and_passes_dir() {
    let e = Env::bare();
    let bin = fake_gui(&e.bin());
    let log = e.tmp.path().join("log");
    e.cmd()
        .env("STACKR_GUI", &bin)
        .env("STACKR_GUI_LOG", &log)
        .args(["--dir", "/tmp/stackr-gui-dir", "gui"])
        .assert()
        .success();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "--dir /tmp/stackr-gui-dir\n"
    );
    assert!(!e.dir().exists(), "gui does not create the stackr dir");
}

#[test]
fn gui_dry_run_does_not_launch() {
    let e = Env::bare();
    let bin = fake_gui(&e.bin());
    let log = e.tmp.path().join("log");
    e.cmd()
        .env("STACKR_GUI", &bin)
        .env("STACKR_GUI_LOG", &log)
        .args(["gui", "--dry-run"])
        .assert()
        .success()
        .stdout(predicates::str::contains(bin.to_str().unwrap()));
    assert!(!log.exists());
}

#[test]
fn other_commands_leave_a_present_gui_alone() {
    let e = Env::bare();
    let bin = fake_gui(&e.bin());
    e.cmd()
        .env_remove("STACKR_SKIP_GUI_INSTALL")
        .env("STACKR_GUI", &bin)
        .arg("dir")
        .assert()
        .success();
    assert!(!e.dir().exists());
}

#[test]
fn missing_stackr_gui_env_is_an_error() {
    let e = Env::bare();
    e.cmd()
        .env("STACKR_GUI", e.tmp.path().join("nope"))
        .args(["gui"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("STACKR_GUI is set but"));
    assert!(!e.dir().exists());
}
