//! Running commands (§6.1): streaming output, timeouts, injected env.

use crate::events::Stream;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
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

/// Injectable boundary for short-lived command capture.
pub trait CommandRunner: Send + Sync + std::fmt::Debug {
    fn capture(
        &self,
        program: &Path,
        args: &[&str],
        cwd: Option<&Path>,
        env: &Env,
        timeout: Option<Duration>,
    ) -> std::io::Result<Captured>;
}

/// Real process-backed command runner.
#[derive(Debug, Default)]
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn capture(
        &self,
        program: &Path,
        args: &[&str],
        cwd: Option<&Path>,
        env: &Env,
        timeout: Option<Duration>,
    ) -> std::io::Result<Captured> {
        capture(&program.to_string_lossy(), args, cwd, env, timeout)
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

/// How a child process ended (or why we stopped waiting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Exited(i32),
    /// Killed by a signal we didn't send.
    Signaled,
    /// We killed it after the timeout.
    TimedOut,
    /// It was stopped (e.g. SIGTTIN: it tried to read the terminal from a
    /// background process group); we killed it instead of hanging.
    Stopped,
}

impl Outcome {
    pub fn code(self) -> Option<i32> {
        match self {
            Outcome::Exited(c) => Some(c),
            _ => None,
        }
    }
}

/// Non-blocking status check that also reports stopped children.
/// Once this returns `Some`, the child has been reaped (don't call `wait`).
fn poll_child(child: &mut std::process::Child) -> std::io::Result<Option<Outcome>> {
    #[cfg(unix)]
    {
        let mut st: libc::c_int = 0;
        // SAFETY: waitpid on our own child pid with a valid status pointer.
        let r =
            unsafe { libc::waitpid(child.id() as i32, &mut st, libc::WNOHANG | libc::WUNTRACED) };
        if r == 0 {
            return Ok(None);
        }
        if r < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if libc::WIFSTOPPED(st) {
            return Ok(Some(Outcome::Stopped));
        }
        if libc::WIFEXITED(st) {
            return Ok(Some(Outcome::Exited(libc::WEXITSTATUS(st))));
        }
        Ok(Some(Outcome::Signaled))
    }
    #[cfg(not(unix))]
    {
        Ok(child.try_wait()?.map(|s| match s.code() {
            Some(c) => Outcome::Exited(c),
            None => Outcome::Signaled,
        }))
    }
}

/// Kill (whole group when we own it) and reap.
fn kill_and_reap(child: &mut std::process::Child, group: bool) {
    kill_tree(child, group);
    #[cfg(unix)]
    {
        let mut st: libc::c_int = 0;
        // SAFETY: blocking waitpid on our own child after SIGKILL.
        unsafe {
            libc::waitpid(child.id() as i32, &mut st, 0);
        }
    }
    #[cfg(not(unix))]
    let _ = child.wait();
}

/// Wait with an optional timeout; stopped children are killed.
fn wait_timeout(
    child: &mut std::process::Child,
    timeout: Option<Duration>,
    group: bool,
) -> std::io::Result<Outcome> {
    let start = Instant::now();
    loop {
        match poll_child(child)? {
            Some(Outcome::Stopped) => {
                kill_and_reap(child, group);
                return Ok(Outcome::Stopped);
            }
            Some(o) => return Ok(o),
            None => {}
        }
        if timeout.is_some_and(|t| start.elapsed() >= t) {
            kill_and_reap(child, group);
            return Ok(Outcome::TimedOut);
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
    let outcome = wait_timeout(&mut child, timeout, true)?;
    let stdout = t_out.join().unwrap_or_default();
    let stderr = t_err.join().unwrap_or_default();
    Ok(Captured {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        code: outcome.code(),
        timed_out: matches!(outcome, Outcome::TimedOut | Outcome::Stopped),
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

/// How long to keep reading output after the command exited, in case a
/// background process it started still holds the pipes open.
const DRAIN_AFTER_EXIT: Duration = Duration::from_secs(2);

/// Run a shell script, streaming lines to `on_line`.
///
/// Never hangs: a `timeout` kills the process group; a non-interactive child that
/// gets stopped (SIGTTIN, e.g. a password prompt reading the terminal) is killed
/// and reported as [`Outcome::Stopped`]; daemons that inherit the pipes are
/// ignored after the command itself exits.
pub fn run_streaming(
    shell: &str,
    script: &str,
    cwd: &Path,
    env: &Env,
    interactive: bool,
    timeout: Option<Duration>,
    mut on_line: impl FnMut(Stream, &str),
) -> std::io::Result<Outcome> {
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
    if let Some(o) = child.stdout.take() {
        let tx = tx.clone();
        std::thread::spawn(move || pump(o, Stream::Stdout, tx));
    }
    if let Some(e) = child.stderr.take() {
        let tx = tx.clone();
        std::thread::spawn(move || pump(e, Stream::Stderr, tx));
    }
    drop(tx);
    let start = Instant::now();
    let mut result: Option<(Outcome, Instant)> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok((s, l)) => on_line(s, &l),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        match result {
            None => {
                let polled = match poll_child(&mut child)? {
                    Some(Outcome::Stopped) if !interactive => {
                        kill_and_reap(&mut child, true);
                        Some(Outcome::Stopped)
                    }
                    // interactive Ctrl-Z: that's the user's job control, keep waiting
                    Some(Outcome::Stopped) => None,
                    other => other,
                };
                if let Some(o) = polled {
                    result = Some((o, Instant::now()));
                } else if timeout.is_some_and(|t| start.elapsed() >= t) {
                    kill_and_reap(&mut child, !interactive);
                    result = Some((Outcome::TimedOut, Instant::now()));
                }
            }
            Some((_, at)) if at.elapsed() >= DRAIN_AFTER_EXIT => break,
            Some(_) => {}
        }
    }
    match result {
        Some((o, _)) => Ok(o),
        None => {
            // pipes closed before we saw the exit: wait for it
            Ok(wait_timeout(
                &mut child,
                timeout.map(|t| t.saturating_sub(start.elapsed())),
                !interactive,
            )?)
        }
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
        let code = run_streaming(
            "bash",
            "cat f.txt; echo; echo two >&2",
            d.path(),
            &env(),
            false,
            None,
            |s, l| lines.push((s, l.to_string())),
        )
        .unwrap();
        assert_eq!(code.code(), Some(0));
        assert!(lines.contains(&(Stream::Stdout, "x".into())));
        assert!(lines.contains(&(Stream::Stderr, "two".into())));
        let code = run_streaming(
            "bash",
            "false | true",
            d.path(),
            &env(),
            false,
            None,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(code.code(), Some(1), "pipefail");
        let code = run_streaming(
            "bash",
            "false\necho after",
            d.path(),
            &env(),
            false,
            None,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(code.code(), Some(1), "-e");
    }

    #[test]
    fn streaming_timeout_kills_tree() {
        let d = tempfile::tempdir().unwrap();
        let t = Instant::now();
        let o = run_streaming(
            "bash",
            "sleep 30 & sleep 30",
            d.path(),
            &env(),
            false,
            Some(Duration::from_millis(300)),
            |_, _| {},
        )
        .unwrap();
        assert_eq!(o, Outcome::TimedOut);
        assert!(t.elapsed() < Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[test]
    fn stopped_child_is_killed_not_waited_for() {
        let d = tempfile::tempdir().unwrap();
        let t = Instant::now();
        let o = run_streaming(
            "bash",
            "kill -TTIN $$; echo never",
            d.path(),
            &env(),
            false,
            None,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(o, Outcome::Stopped);
        assert!(t.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn daemon_holding_pipes_does_not_hang() {
        let d = tempfile::tempdir().unwrap();
        let t = Instant::now();
        let o = run_streaming(
            "bash",
            "(sleep 20 &) ; echo started",
            d.path(),
            &env(),
            false,
            None,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(o, Outcome::Exited(0));
        assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
    }
}
