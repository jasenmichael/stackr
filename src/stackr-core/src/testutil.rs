//! Test fixtures for core unit tests.
#![cfg(test)]

use crate::Stackr;
use std::path::PathBuf;

pub static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub struct Fx {
    pub tmp: tempfile::TempDir,
}

impl Fx {
    pub fn new() -> Fx {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("s/apps")).unwrap();
        std::fs::create_dir_all(tmp.path().join("bin")).unwrap();
        std::fs::write(
            tmp.path().join("s/.core-version"),
            format!("{}\n", crate::coresync::STACKR_VERSION),
        )
        .unwrap();
        Fx { tmp }
    }
    pub fn bin(&self) -> PathBuf {
        self.tmp.path().join("bin")
    }
    /// App exposing `fx-<id>`; `extra` appended to frontmatter.
    pub fn app(&self, id: &str, enabled: bool, extra: &str) {
        let d = self.tmp.path().join("s/apps").join(id);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join(format!("{id}.md")),
            format!(
                "---\nschema: 1\nlabel: {id}\nenabled: {enabled}\ndescription: d\nexposes: [fx-{id}]\nsource: {{ type: script }}\nversion: fx-{id}\ninstall: 'true'\nuninstall: 'true'\n{extra}---\n"
            ),
        )
        .unwrap();
    }
    /// Make `fx-<id>` resolvable on the test PATH.
    pub fn install(&self, id: &str) {
        let p = self.bin().join(format!("fx-{id}"));
        std::fs::write(&p, "#!/bin/sh\necho 1.0.0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    pub fn record(&self, id: &str) {
        let mut st = crate::state::State::load(&self.tmp.path().join("s/state.json")).unwrap();
        st.record_install(id, vec![]);
        st.save(&self.tmp.path().join("s/state.json")).unwrap();
    }
    pub fn open(&self) -> Stackr {
        let mut s = Stackr::open(self.tmp.path().join("s")).unwrap();
        s.set_path(format!("{}:/usr/bin:/bin", self.bin().display()));
        s
    }
}
