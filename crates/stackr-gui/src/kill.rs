//! Stop a running `stackr` and everything it started.
//!
//! The CLI runs each step in its own process group (so a step timeout can kill that tree),
//! so signalling stackr's group does not reach the step. Instead: freeze stackr with
//! SIGSTOP so it cannot start the next step, find every descendant through `/proc`, send
//! SIGTERM to each one and to its process group, SIGKILL stackr, then SIGKILL whatever is
//! still alive after a grace period. The CLI's lock is an flock, so the kernel releases it
//! when stackr exits. Signals go through `kill(1)`: the GUI adds no libc dependency.
//! Linux only, like the window.

use std::collections::BTreeSet;
use std::process::Command;
use std::time::Duration;

/// One `/proc/<pid>/stat` row: pid, parent pid, process group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub pgrp: u32,
}

/// Parse `/proc/<pid>/stat`. The command name is in parentheses and may contain spaces,
/// so fields are read after the last `)`.
pub fn parse_stat(text: &str) -> Option<Proc> {
    let pid = text.split_whitespace().next()?.parse().ok()?;
    let rest = &text[text.rfind(')')? + 1..];
    let mut f = rest.split_whitespace();
    let _state = f.next()?;
    let ppid = f.next()?.parse().ok()?;
    let pgrp = f.next()?.parse().ok()?;
    Some(Proc { pid, ppid, pgrp })
}

fn table() -> Vec<Proc> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .chars()
                .all(|c| c.is_ascii_digit())
        })
        .filter_map(|e| std::fs::read_to_string(e.path().join("stat")).ok())
        .filter_map(|t| parse_stat(&t))
        .collect()
}

/// Every process below `root` (not `root` itself), parents before children.
pub fn descendants(table: &[Proc], root: u32) -> Vec<Proc> {
    let mut out = Vec::new();
    let mut frontier = vec![root];
    let mut seen = BTreeSet::from([root]);
    while let Some(p) = frontier.pop() {
        for child in table.iter().filter(|c| c.ppid == p) {
            if seen.insert(child.pid) {
                out.push(*child);
                frontier.push(child.pid);
            }
        }
    }
    out
}

/// `kill` arguments for one signal: each pid, plus `-<pgrp>` for every group that is
/// not the window's own.
pub fn kill_targets(procs: &[Proc], own_pgrp: u32) -> Vec<String> {
    let mut groups = BTreeSet::new();
    let mut args = Vec::new();
    for p in procs {
        args.push(p.pid.to_string());
        if p.pgrp != own_pgrp && p.pgrp > 1 {
            groups.insert(p.pgrp);
        }
    }
    args.extend(groups.into_iter().map(|g| format!("-{g}")));
    args
}

fn signal(sig: &str, targets: &[String]) {
    if targets.is_empty() {
        return;
    }
    // Some targets may already be gone; kill(1) still signals the rest.
    let _ = Command::new("kill")
        .arg(format!("-{sig}"))
        .arg("--")
        .args(targets)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

fn own_pgrp() -> u32 {
    std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|t| parse_stat(&t))
        .map_or(0, |p| p.pgrp)
}

/// Stop `root` and its whole tree. Blocks for the grace period; call it off the UI thread.
pub fn stop_tree(root: u32) {
    let own = own_pgrp();
    let root_s = root.to_string();
    signal("STOP", std::slice::from_ref(&root_s));
    let kids = descendants(&table(), root);
    signal("TERM", &kill_targets(&kids, own));
    signal("KILL", &[root_s]);
    std::thread::sleep(Duration::from_millis(1500));
    let alive: Vec<Proc> = {
        let now = table();
        kids.into_iter()
            .filter(|k| now.iter().any(|p| p.pid == k.pid && p.ppid == k.ppid))
            .collect()
    };
    signal("KILL", &kill_targets(&alive, own));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_lines_parse_with_spaces_in_the_name() {
        let p = parse_stat("4242 (my (odd) prog) S 4200 4242 4200 0 -1 4194560 ...").unwrap();
        assert_eq!(
            p,
            Proc {
                pid: 4242,
                ppid: 4200,
                pgrp: 4242
            }
        );
        assert!(parse_stat("garbage").is_none());
    }

    #[test]
    fn descendants_walk_the_tree_and_targets_skip_our_group() {
        let t = [
            Proc {
                pid: 10,
                ppid: 1,
                pgrp: 10,
            }, // the window
            Proc {
                pid: 20,
                ppid: 10,
                pgrp: 10,
            }, // stackr, in our group
            Proc {
                pid: 30,
                ppid: 20,
                pgrp: 30,
            }, // a step in its own group
            Proc {
                pid: 31,
                ppid: 30,
                pgrp: 30,
            },
            Proc {
                pid: 40,
                ppid: 31,
                pgrp: 30,
            },
            Proc {
                pid: 50,
                ppid: 1,
                pgrp: 50,
            }, // unrelated
        ];
        let d = descendants(&t, 20);
        let pids: Vec<u32> = d.iter().map(|p| p.pid).collect();
        assert_eq!(pids, [30, 31, 40]);
        assert_eq!(kill_targets(&d, 10), ["30", "31", "40", "-30"]);
        let in_ours = [Proc {
            pid: 21,
            ppid: 20,
            pgrp: 10,
        }];
        assert_eq!(kill_targets(&in_ours, 10), ["21"]);
        assert!(descendants(&t, 50).is_empty());
    }
}
