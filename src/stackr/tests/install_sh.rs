//! scripts/install.sh against a fixture release dir (file:// URLs, no network).
//! `minisign` is a shim here: the crypto itself is covered by the self-update tests;
//! these check that install.sh asks for the signature, honours the verdict and the
//! signed SHA256SUMS, and falls back to the .sha256 file only without minisign.
#![cfg(unix)]

use sha2::Digest;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEY: &str = "RWTESTKEYTESTKEYTESTKEYTESTKEYTESTKEYTESTKEYTESTKEY0000";
const TAG: &str = "v1.0.0";
const SOURCE_SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        _ => "linux",
    };
    format!("{}-{os}", std::env::consts::ARCH)
}

fn archive() -> String {
    format!("stackr-{}.tar.gz", target())
}

#[test]
fn install_sh_cli_archive_name_is_short() {
    let name = archive();
    assert!(
        name.ends_with("-linux.tar.gz") || name.ends_with("-darwin.tar.gz"),
        "{name}"
    );
    assert!(!name.contains("musl"), "{name}");
    assert!(!name.contains("unknown"), "{name}");
    assert!(!name.contains("stackr-cli"), "{name}");
    let src = std::fs::read_to_string(repo().join("scripts/install.sh")).unwrap();
    assert!(src.contains(r#"archive="stackr-$target.tar.gz""#));
    assert!(!src.contains("unknown-linux-musl"));
}

fn sha256(b: &[u8]) -> String {
    sha2::Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

fn tar_gz(path: &str, data: &[u8]) -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let mut h = tar::Header::new_gnu();
    h.set_size(data.len() as u64);
    h.set_mode(0o755);
    h.set_cksum();
    b.append_data(&mut h, path, data).unwrap();
    b.into_inner().unwrap().finish().unwrap()
}

struct Fixture {
    t: tempfile::TempDir,
}

impl Fixture {
    /// A release dir with the archive, its .sha256, SHA256SUMS and a "good" .minisig.
    fn new() -> Fixture {
        let t = tempfile::tempdir().unwrap();
        let f = Fixture { t };
        let rel = f.rel();
        std::fs::create_dir_all(&rel).unwrap();
        let bin = b"#!/bin/sh\necho stackr-test\n";
        let a = tar_gz(&format!("stackr-{}/stackr", target()), bin);
        std::fs::write(rel.join(archive()), &a).unwrap();
        std::fs::write(
            rel.join(format!("{}.sha256", archive())),
            format!("{}  {}\n", sha256(&a), archive()),
        )
        .unwrap();
        let gui_name = format!(
            "stackr-gui-{}-unknown-linux-gnu.tar.gz",
            std::env::consts::ARCH
        );
        let gui = tar_gz("stackr-gui", b"#!/bin/sh\necho gui-test\n");
        std::fs::write(rel.join(&gui_name), &gui).unwrap();
        std::fs::write(
            rel.join(format!("{gui_name}.sha256")),
            format!("{}  {gui_name}\n", sha256(&gui)),
        )
        .unwrap();
        f.write_sums(&format!(
            "{}  install.sh\n{}  {}\n{}  {}\n",
            "b".repeat(64),
            sha256(&a),
            archive(),
            sha256(&gui),
            gui_name
        ));
        f.write_sig("GOOD", &format!("stackr-release {TAG}"));
        std::fs::create_dir_all(f.shims()).unwrap();
        f
    }
    fn rel(&self) -> PathBuf {
        self.t.path().join("releases/download").join(TAG)
    }
    fn shims(&self) -> PathBuf {
        self.t.path().join("shims")
    }
    fn bin(&self) -> PathBuf {
        self.t.path().join("bin")
    }
    fn write_sums(&self, s: &str) {
        std::fs::write(self.rel().join("SHA256SUMS"), s).unwrap();
    }
    fn write_sig(&self, verdict: &str, comment: &str) {
        std::fs::write(
            self.rel().join("SHA256SUMS.minisig"),
            format!("{verdict}\n{comment}\n"),
        )
        .unwrap();
    }
    /// A fake `minisign -V -Q -P <key> -m <file> -x <sig>`: succeeds when the key is
    /// KEY and the sig file says GOOD, printing the "trusted comment" (sig line 2).
    fn shim_minisign(&self) {
        let p = self.shims().join("minisign");
        std::fs::write(
            &p,
            format!(
                r#"#!/bin/sh
pk= sig=
while [ $# -gt 0 ]; do
  case "$1" in
    -P) pk="$2"; shift ;;
    -x) sig="$2"; shift ;;
  esac
  shift
done
[ "$pk" = "{KEY}" ] || exit 1
[ "$(sed -n 1p "$sig")" = GOOD ] || exit 1
sed -n 2p "$sig"
"#
            ),
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn shim(&self, name: &str, body: &str) {
        let p = self.shims().join(name);
        std::fs::write(&p, body).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn shim_git(&self) {
        self.shim(
            "git",
            &format!(
                r#"#!/bin/sh
[ "${{GIT_ALLOW_PROTOCOL:-}}" = https ] || exit 97
printf '%s\n' "$@" >> "$STACKR_TEST_LOG/git"
case "$1" in
  clone)
    for arg do checkout="$arg"; done
    mkdir -p "$checkout/src/stackr"
    ;;
  -C)
    if [ "$3" = rev-parse ]; then printf '%s\n' "{SOURCE_SHA}"; fi
    ;;
esac
"#
            ),
        );
    }
    fn shim_cargo(&self) {
        self.shim(
            "cargo",
            r#"#!/bin/sh
printf '%s\n' "$@" > "$STACKR_TEST_LOG/cargo"
root=
while [ $# -gt 0 ]; do
  if [ "$1" = --root ]; then root="$2"; shift; fi
  shift
done
mkdir -p "$root/bin"
printf '#!/bin/sh\necho stackr-source-test\n' > "$root/bin/stackr"
chmod 755 "$root/bin/stackr"
"#,
        );
    }
    fn shim_curl_must_not_run(&self) {
        self.shim(
            "curl",
            r#"#!/bin/sh
printf 'called\n' > "$STACKR_TEST_LOG/curl"
exit 99
"#,
        );
    }
    /// install.sh with `key` stamped in (as scripts/build-install-sh.sh does).
    fn script(&self, key: Option<&str>) -> PathBuf {
        let src = std::fs::read_to_string(repo().join("scripts/install.sh")).unwrap();
        let s = match key {
            Some(k) => src.replace("@STACKR_MINISIGN_PUBKEY@", k),
            None => src,
        };
        let p = self.t.path().join("install.sh");
        std::fs::write(&p, s).unwrap();
        p
    }
    /// PATH: the shims dir, then a dir with only the tools install.sh needs (so a
    /// real minisign on the host can't leak in).
    fn path(&self) -> String {
        let tools = self.t.path().join("tools");
        if !tools.exists() {
            std::fs::create_dir_all(&tools).unwrap();
            for name in [
                "sh",
                "curl",
                "wget",
                "sha256sum",
                "shasum",
                "uname",
                "sysctl",
                "mktemp",
                "rm",
                "cut",
                "tr",
                "awk",
                "sed",
                "tar",
                "gzip",
                "mkdir",
                "cp",
                "chmod",
                "mv",
                "cat",
                "dirname",
                "basename",
                "head",
                "perl",
            ] {
                if let Ok(p) = which(name) {
                    std::os::unix::fs::symlink(p, tools.join(name)).unwrap();
                }
            }
        }
        format!("{}:{}", self.shims().display(), tools.display())
    }
    fn run(&self, key: Option<&str>) -> Output {
        self.run_version(key, Some(TAG))
    }
    fn run_source(
        &self,
        source: &str,
        repo_url: Option<&str>,
        branch: Option<&str>,
        source_ref: Option<&str>,
    ) -> Output {
        let script = self.script(None);
        let log = self.t.path().join("source-log");
        std::fs::create_dir_all(&log).unwrap();
        let mut c = Command::new("/bin/sh");
        c.env_clear();
        c.arg(&script)
            .env("PATH", self.path())
            .env("HOME", self.t.path())
            .env("STACKR_SOURCE", source)
            .env("STACKR_INSTALL_DIR", self.bin())
            .env("STACKR_TEST_LOG", log);
        if let Some(repo_url) = repo_url {
            c.env("STACKR_REPO", repo_url);
        }
        if let Some(branch) = branch {
            c.env("STACKR_BRANCH", branch);
        }
        if let Some(source_ref) = source_ref {
            c.env("STACKR_REF", source_ref);
        }
        c.output().unwrap()
    }
    /// Run with STACKR_VERSION = `version` (None = latest). For latest, the release
    /// dir is mirrored to releases/latest/download (the tag can't be resolved from a
    /// file:// base, so install.sh falls back to the latest/download URLs).
    fn run_version(&self, key: Option<&str>, version: Option<&str>) -> Output {
        let script = self.script(key);
        if version.is_none() {
            let latest = self.t.path().join("releases/latest/download");
            std::fs::create_dir_all(&latest).unwrap();
            for e in std::fs::read_dir(self.rel()).unwrap() {
                let e = e.unwrap();
                std::fs::copy(e.path(), latest.join(e.file_name())).unwrap();
            }
        }
        let mut c = Command::new("/bin/sh");
        c.env_clear();
        if let Some(v) = version {
            c.env("STACKR_VERSION", v);
        }
        c.arg(&script)
            .env("PATH", self.path())
            .env("HOME", self.t.path())
            .env("STACKR_INSTALL_DIR", self.bin())
            .env(
                "STACKR_INSTALL_BASE_URL",
                format!("file://{}/releases", self.t.path().display()),
            )
            .output()
            .unwrap()
    }
    fn installed(&self) -> bool {
        self.bin().join("stackr").is_file()
    }
}

fn which(name: &str) -> Result<PathBuf, ()> {
    let path = std::env::var_os("PATH").ok_or(())?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
        .ok_or(())
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn source_install_clones_selected_repo_and_branch_and_installs_cli() {
    let f = Fixture::new();
    f.shim_git();
    f.shim_cargo();
    f.shim_curl_must_not_run();

    let o = f.run_source(
        "1",
        Some("https://example.test/stackr.git"),
        Some("feature/source"),
        None,
    );

    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(
        std::fs::read_to_string(f.bin().join("stackr")).unwrap(),
        "#!/bin/sh\necho stackr-source-test\n"
    );
    let log = f.t.path().join("source-log");
    let git = std::fs::read_to_string(log.join("git")).unwrap();
    assert!(git.contains("https://example.test/stackr.git"), "{git}");
    assert!(git.contains("feature/source"), "{git}");
    assert!(stderr(&o).contains(SOURCE_SHA), "{}", stderr(&o));
    assert!(stderr(&o).contains("warning: unsigned"), "{}", stderr(&o));
    let cargo = std::fs::read_to_string(log.join("cargo")).unwrap();
    assert!(cargo.contains("install\n"), "{cargo}");
    assert!(cargo.contains("--locked\n"), "{cargo}");
    assert!(cargo.contains("/src/stackr\n"), "{cargo}");
    assert!(
        !log.join("curl").exists(),
        "source mode downloaded a release"
    );
    assert!(
        !f.bin().join("stackr-gui").exists(),
        "source mode installed the release GUI"
    );
}

#[test]
fn source_install_accepts_truthy_values_and_defaults_repo_and_branch() {
    for source in ["1", "true", "yes"] {
        let f = Fixture::new();
        f.shim_git();
        f.shim_cargo();
        f.shim_curl_must_not_run();

        let o = f.run_source(source, None, None, None);

        assert!(o.status.success(), "{source}: {}", stderr(&o));
        let git = std::fs::read_to_string(f.t.path().join("source-log").join("git")).unwrap();
        assert!(
            git.contains("https://github.com/jasenmichael/stackr.git"),
            "{source}: {git}"
        );
        assert!(git.contains("main"), "{source}: {git}");
    }
}

#[test]
fn source_install_checks_out_commit_pin_and_prints_resolved_sha() {
    let f = Fixture::new();
    f.shim_git();
    f.shim_cargo();

    let o = f.run_source(
        "1",
        Some("https://example.test/stackr.git"),
        None,
        Some(SOURCE_SHA),
    );

    assert!(o.status.success(), "{}", stderr(&o));
    let git = std::fs::read_to_string(f.t.path().join("source-log").join("git")).unwrap();
    assert!(git.contains("fetch\n"), "{git}");
    assert!(git.contains("checkout\n"), "{git}");
    assert!(git.contains(SOURCE_SHA), "{git}");
    assert!(
        stderr(&o).contains(&format!("resolved source commit: {SOURCE_SHA}")),
        "{}",
        stderr(&o)
    );
}

#[test]
fn source_install_rejects_non_https_repositories() {
    for repo_url in [
        "http://example.test/stackr.git",
        "ssh://git@example.test/stackr.git",
        "git@example.test:stackr.git",
        "file:///tmp/stackr",
        "/tmp/stackr",
    ] {
        let f = Fixture::new();
        f.shim_git();
        f.shim_cargo();

        let o = f.run_source("1", Some(repo_url), None, None);

        assert!(!o.status.success(), "{repo_url}");
        assert!(stderr(&o).contains("HTTPS"), "{repo_url}: {}", stderr(&o));
        assert!(
            !f.t.path().join("source-log").join("git").exists(),
            "{repo_url}: git ran"
        );
    }
}

#[test]
fn source_install_rejects_non_commit_refs() {
    let f = Fixture::new();
    f.shim_git();
    f.shim_cargo();

    let o = f.run_source("1", None, None, Some("main"));

    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("STACKR_REF must be a full commit SHA"),
        "{}",
        stderr(&o)
    );
    assert!(!f.t.path().join("source-log").join("git").exists());
}

#[test]
fn source_install_reports_missing_git_and_cargo() {
    let f = Fixture::new();
    f.shim_curl_must_not_run();
    let o = f.run_source("1", None, None, None);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("need git"), "{}", stderr(&o));

    f.shim_git();
    let o = f.run_source("1", None, None, None);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("need cargo"), "{}", stderr(&o));
}

#[test]
fn signed_release_installs_with_minisign() {
    let f = Fixture::new();
    f.shim_minisign();
    let o = f.run(Some(KEY));
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("minisign signature ok"),
        "{}",
        stderr(&o)
    );
    assert!(f.installed());
    if cfg!(target_os = "linux") {
        let gui = f.bin().join("stackr-gui");
        assert!(gui.is_file(), "window installed next to the cli");
        assert_eq!(std::fs::read(&gui).unwrap(), b"#!/bin/sh\necho gui-test\n");
    }
}

#[test]
fn bad_signature_is_refused() {
    let f = Fixture::new();
    f.shim_minisign();
    f.write_sig("BAD", &format!("stackr-release {TAG}"));
    let o = f.run(Some(KEY));
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("signature verification FAILED"),
        "{}",
        stderr(&o)
    );
    assert!(!f.installed());
}

#[test]
fn wrong_key_is_refused() {
    let f = Fixture::new();
    f.shim_minisign();
    let o = f.run(Some(
        "RWOTHERKEYOTHERKEYOTHERKEYOTHERKEYOTHERKEYOTHERKEY00000",
    ));
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("signature verification FAILED"),
        "{}",
        stderr(&o)
    );
    assert!(!f.installed());
}

#[test]
fn missing_signature_is_refused_when_minisign_exists() {
    let f = Fixture::new();
    f.shim_minisign();
    std::fs::remove_file(f.rel().join("SHA256SUMS.minisig")).unwrap();
    let o = f.run(Some(KEY));
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("no SHA256SUMS.minisig"),
        "{}",
        stderr(&o)
    );
    assert!(!f.installed());
}

#[test]
fn signature_for_another_tag_is_refused() {
    let f = Fixture::new();
    f.shim_minisign();
    f.write_sig("GOOD", "stackr-release v0.0.1");
    let o = f.run(Some(KEY));
    assert!(!o.status.success());
    assert!(stderr(&o).contains("was signed for"), "{}", stderr(&o));
    assert!(!f.installed());
}

#[test]
fn signed_checksum_mismatch_is_refused() {
    let f = Fixture::new();
    f.shim_minisign();
    f.write_sums(&format!("{}  {}\n", "0".repeat(64), archive()));
    let o = f.run(Some(KEY));
    assert!(!o.status.success());
    assert!(stderr(&o).contains("sha256 mismatch"), "{}", stderr(&o));
    assert!(!f.installed());
}

#[test]
fn without_minisign_falls_back_to_sha256_with_a_warning() {
    let f = Fixture::new();
    let o = f.run(Some(KEY));
    assert!(o.status.success(), "{}", stderr(&o));
    let e = stderr(&o);
    assert!(e.contains("warning: minisign not found"), "{e}");
    assert!(e.contains("sha256 ok"), "{e}");
    assert!(f.installed());
}

#[test]
fn fallback_still_checks_the_sha256() {
    let f = Fixture::new();
    std::fs::write(
        f.rel().join(format!("{}.sha256", archive())),
        format!("{}  {}\n", "0".repeat(64), archive()),
    )
    .unwrap();
    let o = f.run(Some(KEY));
    assert!(!o.status.success());
    assert!(stderr(&o).contains("sha256 mismatch"), "{}", stderr(&o));
    assert!(!f.installed());
}

#[test]
fn unstamped_script_warns_and_uses_sha256() {
    let f = Fixture::new();
    f.shim_minisign();
    let o = f.run(None);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("no embedded release key"),
        "{}",
        stderr(&o)
    );
}

/// The release build of install.sh fails loudly while minisign.pub is the placeholder,
/// and stamps the key in once it's real.
#[test]
fn build_install_sh_requires_a_real_key() {
    let t = tempfile::tempdir().unwrap();
    let out = t.path().join("install.sh");
    let o = Command::new("sh")
        .arg("scripts/build-install-sh.sh")
        .arg(&out)
        .current_dir(repo())
        .output()
        .unwrap();
    let pubkey = std::fs::read_to_string(repo().join("src/stackr-core/minisign.pub")).unwrap();
    if pubkey.contains("PLACEHOLDER") {
        assert!(!o.status.success());
        assert!(
            stderr(&o).contains("still the placeholder"),
            "{}",
            stderr(&o)
        );
    } else {
        assert!(o.status.success(), "{}", stderr(&o));
        let s = std::fs::read_to_string(&out).unwrap();
        assert!(!s.contains("@STACKR_MINISIGN_PUBKEY@"));
    }
}

#[test]
fn latest_requires_a_stackr_release_signature() {
    let f = Fixture::new();
    f.shim_minisign();
    let o = f.run_version(Some(KEY), None);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(f.installed());

    let f = Fixture::new();
    f.shim_minisign();
    f.write_sig("GOOD", "timestamp:1700000000 file:SHA256SUMS");
    let o = f.run_version(Some(KEY), None);
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("not a stackr release"),
        "{}",
        stderr(&o)
    );
    assert!(!f.installed());
}

#[test]
fn file_urls_and_plain_http_only_with_a_custom_base() {
    let s = std::fs::read_to_string(repo().join("scripts/install.sh")).unwrap();
    // file:// only when STACKR_INSTALL_BASE_URL is set; wget never follows to http.
    assert!(s.contains("protos='=https'"));
    assert!(s.contains("--https-only"));
    let plain = s
        .lines()
        .filter(|l| l.contains("--proto"))
        .all(|l| l.contains("\"$protos\""));
    assert!(plain, "every curl call must use $protos");
}
