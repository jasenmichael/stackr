//! Running commands (§6.1): streaming output, timeouts, injected env.

use crate::events::Stream;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Captured output of a short-lived command.
#[derive(Debug, Clone, Default)]
pub struct Captured {
    pub stdout: String,
    pub stderr: String,
    /// `None` when killed by a signal or timed out.
    pub code: Option<i32>,
    pub timed_out: bool,
}

impl Captured {
    pub fn success(&self) -> bool {
        self.code == Some(0) && !self.timed_out
    }
}

/// Environment for a command: PATH plus extra variables.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub path: String,
    pub vars: Vec<(String, String)>,
}

fn configure(cmd: &mut Command, cwd: Option<&Path>, env: &Env, own_group: bool) {
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    cmd.env("PATH", &env.path);
    for (k, v) in &env.vars {
        cmd.env(k, v);
    }
    // Own process group so a timeout can kill the whole tree. Interactive
    // commands stay in our group so they can read the terminal.
    #[cfg(unix)]
    if own_group {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(not(unix))]
    let _ = own_group;
}

fn kill_tree(child: &mut std::process::Child, group: bool) {
    #[cfg(unix)]
    if group {
        // SAFETY: plain libc call; negative pid targets the process group we created.
        let pid = child.id() as i32;
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.kill();
}

/// Wait with optional timeout. Returns (status, timed_out).
fn wait_timeout(
    child: &mut std::process::Child,
    timeout: Option<Duration>,
) -> std::io::Result<(Option<ExitStatus>, bool)> {
    let Some(t) = timeout else {
        return Ok((Some(child.wait()?), false));
    };
    let start = Instant::now();
    loop {
        if let Some(s) = child.try_wait()? {
            return Ok((Some(s), false));
        }
        if start.elapsed() >= t {
            kill_tree(child, true);
            let _ = child.wait();
            return Ok((None, true));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Run a program and capture its output, with stdin closed.
pub fn capture(
    program: &str,
    args: &[&str],
    cwd: Option<&Path>,
    env: &Env,
    timeout: Option<Duration>,
) -> std::io::Result<Captured> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure(&mut cmd, cwd, env, true);
    let mut child = cmd.spawn()?;
    let mut so = child.stdout.take();
    let mut se = child.stderr.take();
    let t_out = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(o) = so.as_mut() {
            let _ = o.read_to_end(&mut s);
        }
        s
    });
    let t_err = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(o) = se.as_mut() {
            let _ = o.read_to_end(&mut s);
        }
        s
    });
    let (status, timed_out) = wait_timeout(&mut child, timeout)?;
    let stdout = t_out.join().unwrap_or_default();
    let stderr = t_err.join().unwrap_or_default();
    Ok(Captured {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        code: status.and_then(|s| s.code()),
        timed_out,
    })
}

/// Shell invocation for a script: `<shell> -eo pipefail -c <script>` (bash/zsh/ksh),
/// `<shell> -e -c` for plain POSIX shells.
pub fn shell_args(shell: &str, script: &str) -> (String, Vec<String>) {
    let base = Path::new(shell)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut args = Vec::new();
    match base.as_str() {
        "sh" | "dash" => args.push("-e".to_string()),
        _ => {
            args.push("-eo".to_string());
            args.push("pipefail".to_string());
        }
    }
    args.push("-c".to_string());
    args.push(script.to_string());
    (shell.to_string(), args)
}

/// Run a shell script, streaming lines to `on_line`. Returns the exit code (None = signal).
pub fn run_streaming(
    shell: &str,
    script: &str,
    cwd: &Path,
    env: &Env,
    interactive: bool,
    timeout: Option<Duration>,
    mut on_line: impl FnMut(Stream, &str),
) -> std::io::Result<(Option<i32>, bool)> {
    let (prog, args) = shell_args(shell, script);
    let mut cmd = Command::new(prog);
    cmd.args(&args)
        .stdin(if interactive {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure(&mut cmd, Some(cwd), env, !interactive);
    let mut child = cmd.spawn()?;
    let (tx, rx) = mpsc::channel::<(Stream, String)>();
    let mut handles = Vec::new();
    if let Some(o) = child.stdout.take() {
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || pump(o, Stream::Stdout, tx)));
    }
    if let Some(e) = child.stderr.take() {
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || pump(e, Stream::Stderr, tx)));
    }
    drop(tx);
    let start = Instant::now();
    let mut result: Option<(Option<i32>, bool)> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok((s, l)) => on_line(s, &l),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if result.is_none() {
            if let Some(st) = child.try_wait()? {
                result = Some((st.code(), false));
            } else if timeout.is_some_and(|t| start.elapsed() >= t) {
                kill_tree(&mut child, !interactive);
                let _ = child.wait();
                result = Some((None, true));
            }
        }
    }
    for h in handles {
        let _ = h.join();
    }
    match result {
        Some(r) => Ok(r),
        None => Ok((child.wait()?.code(), false)),
    }
}

fn pump(r: impl Read, s: Stream, tx: mpsc::Sender<(Stream, String)>) {
    let mut br = BufReader::new(r);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match br.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buf);
                let line = line.trim_end_matches(['\n', '\r']).to_string();
                if tx.send((s, line)).is_err() {
                    break;
                }
            }
        }
    }
}

/// Variables injected into every app command (§6.2).
pub fn app_env(
    stackr_dir: &Path,
    app_id: &str,
    app_dir: &Path,
    pin: Option<&str>,
    target_version: Option<&str>,
) -> Vec<(String, String)> {
    let p = crate::platform::Platform::current();
    let mut v = vec![
        ("STACKR_DIR".to_string(), stackr_dir.display().to_string()),
        ("STACKR_APP_ID".to_string(), app_id.to_string()),
        ("STACKR_APP_DIR".to_string(), app_dir.display().to_string()),
        ("STACKR_OS".to_string(), p.os.to_string()),
        ("STACKR_ARCH".to_string(), p.arch.to_string()),
    ];
    if let Some(pin) = pin {
        v.push(("STACKR_PIN".to_string(), pin.to_string()));
    }
    if let Some(t) = target_version {
        v.push(("STACKR_TARGET_VERSION".to_string(), t.to_string()));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            path: std::env::var("PATH").unwrap_or_default(),
            vars: vec![("STACKR_TEST_VAR".into(), "hello".into())],
        }
    }

    #[test]
    fn capture_and_env() {
        let c = capture(
            "bash",
            &["-c", "echo $STACKR_TEST_VAR; echo err >&2; exit 3"],
            None,
            &env(),
            None,
        )
        .unwrap();
        assert_eq!(c.stdout, "hello\n");
        assert_eq!(c.stderr, "err\n");
        assert_eq!(c.code, Some(3));
    }

    #[test]
    fn capture_timeout_kills_tree() {
        let t = Instant::now();
        let c = capture(
            "bash",
            &["-c", "sleep 30 & sleep 30"],
            None,
            &env(),
            Some(Duration::from_millis(300)),
        )
        .unwrap();
        assert!(c.timed_out);
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn streaming_with_pipefail_and_cwd() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("f.txt"), "x").unwrap();
        let mut lines = Vec::new();
        let (code, _) = run_streaming(
            "bash",
            "cat f.txt; echo; echo two >&2",
            d.path(),
            &env(),
            false,
            None,
            |s, l| lines.push((s, l.to_string())),
        )
        .unwrap();
        assert_eq!(code, Some(0));
        assert!(lines.contains(&(Stream::Stdout, "x".into())));
        assert!(lines.contains(&(Stream::Stderr, "two".into())));
        let (code, _) = run_streaming(
            "bash",
            "false | true",
            d.path(),
            &env(),
            false,
            None,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(code, Some(1), "pipefail");
        let (code, _) = run_streaming(
            "bash",
            "false\necho after",
            d.path(),
            &env(),
            false,
            None,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(code, Some(1), "-e");
    }
}
