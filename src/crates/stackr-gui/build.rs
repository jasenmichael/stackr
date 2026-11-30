//! Link names gpui asks for (`libxkbcommon.so`) when the system only shipped the
//! versioned files (`libxkbcommon.so.0`). No sudo, no extra packages.
fn main() {
    let Ok(out) = std::env::var("OUT_DIR") else {
        return;
    };
    let pairs = [
        (
            "/usr/lib/x86_64-linux-gnu/libxkbcommon.so.0",
            "libxkbcommon.so",
        ),
        (
            "/usr/lib/x86_64-linux-gnu/libxkbcommon-x11.so.0",
            "libxkbcommon-x11.so",
        ),
        (
            "/usr/lib/aarch64-linux-gnu/libxkbcommon.so.0",
            "libxkbcommon.so",
        ),
        (
            "/usr/lib/aarch64-linux-gnu/libxkbcommon-x11.so.0",
            "libxkbcommon-x11.so",
        ),
    ];
    let mut any = false;
    for (src, name) in pairs {
        if !std::path::Path::new(src).exists() {
            continue;
        }
        let dest = std::path::Path::new(&out).join(name);
        let _ = std::fs::remove_file(&dest);
        if std::os::unix::fs::symlink(src, &dest).is_ok() {
            any = true;
        }
    }
    if any {
        println!("cargo:rustc-link-search=native={out}");
    }
}
