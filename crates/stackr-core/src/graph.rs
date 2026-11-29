//! Dependency graph: closure, dependents, topological order and cycles (§6.5).

use std::collections::{BTreeMap, BTreeSet};

/// id -> dependency ids.
pub type Graph = BTreeMap<String, Vec<String>>;

/// Find a cycle anywhere in the graph; returns the path with the start repeated at the end.
pub fn find_cycle(g: &Graph) -> Option<Vec<String>> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Visiting,
        Done,
    }
    fn visit(
        g: &Graph,
        n: &str,
        marks: &mut BTreeMap<String, Mark>,
        stack: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        match marks.get(n) {
            Some(Mark::Done) => return None,
            Some(Mark::Visiting) => {
                let pos = stack.iter().position(|s| s == n).unwrap_or(0);
                let mut cyc: Vec<String> = stack[pos..].to_vec();
                cyc.push(n.to_string());
                return Some(cyc);
            }
            None => {}
        }
        marks.insert(n.to_string(), Mark::Visiting);
        stack.push(n.to_string());
        if let Some(deps) = g.get(n) {
            for d in deps {
                if g.contains_key(d)
                    && let Some(c) = visit(g, d, marks, stack)
                {
                    return Some(c);
                }
            }
        }
        stack.pop();
        marks.insert(n.to_string(), Mark::Done);
        None
    }
    let mut marks = BTreeMap::new();
    for n in g.keys() {
        let mut stack = Vec::new();
        if let Some(c) = visit(g, n, &mut marks, &mut stack) {
            return Some(c);
        }
    }
    None
}

/// `ids` plus all their transitive dependencies (known ones only).
pub fn dep_closure(g: &Graph, ids: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut todo: Vec<String> = ids.iter().cloned().collect();
    while let Some(n) = todo.pop() {
        if !out.insert(n.clone()) {
            continue;
        }
        if let Some(deps) = g.get(&n) {
            todo.extend(deps.iter().filter(|d| g.contains_key(*d)).cloned());
        }
    }
    out
}

/// All apps that (transitively) depend on any of `ids`, excluding `ids`.
pub fn dependents_closure(g: &Graph, ids: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut frontier: BTreeSet<String> = ids.clone();
    loop {
        let mut next = BTreeSet::new();
        for (n, deps) in g {
            if !ids.contains(n) && !out.contains(n) && deps.iter().any(|d| frontier.contains(d)) {
                next.insert(n.clone());
            }
        }
        if next.is_empty() {
            return out;
        }
        out.extend(next.iter().cloned());
        frontier = next;
    }
}

/// Direct dependents of `id`.
pub fn direct_dependents(g: &Graph, id: &str) -> Vec<String> {
    g.iter()
        .filter(|(_, deps)| deps.iter().any(|d| d == id))
        .map(|(n, _)| n.clone())
        .collect()
}

/// Topologically order `ids` (dependencies first). Edges to apps outside `ids` are ignored.
/// Ties are broken alphabetically for determinism.
pub fn topo_order(g: &Graph, ids: &BTreeSet<String>) -> Result<Vec<String>, Vec<String>> {
    let sub: Graph = ids
        .iter()
        .map(|n| {
            let deps = g
                .get(n)
                .map(|d| d.iter().filter(|x| ids.contains(*x)).cloned().collect())
                .unwrap_or_default();
            (n.clone(), deps)
        })
        .collect();
    if let Some(c) = find_cycle(&sub) {
        return Err(c);
    }
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::with_capacity(sub.len());
    while out.len() < sub.len() {
        let ready: Vec<String> = sub
            .iter()
            .filter(|(n, deps)| !done.contains(*n) && deps.iter().all(|d| done.contains(d)))
            .map(|(n, _)| n.clone())
            .collect();
        if ready.is_empty() {
            // unreachable: cycle checked above
            return Err(sub.keys().cloned().collect());
        }
        for n in ready {
            done.insert(n.clone());
            out.push(n);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(edges: &[(&str, &[&str])]) -> Graph {
        edges
            .iter()
            .map(|(n, d)| (n.to_string(), d.iter().map(|s| s.to_string()).collect()))
            .collect()
    }
    fn set(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn topo_respects_deps() {
        let gr = g(&[
            ("ripgrep", &["rust"]),
            ("rust", &[]),
            ("claude", &["node"]),
            ("node", &[]),
            ("nix", &["devbox"]),
            ("devbox", &[]),
        ]);
        let order = topo_order(
            &gr,
            &set(&["ripgrep", "rust", "nix", "devbox", "node", "claude"]),
        )
        .unwrap();
        let pos = |x: &str| order.iter().position(|o| o == x).unwrap();
        assert!(pos("rust") < pos("ripgrep"));
        assert!(pos("node") < pos("claude"));
        assert!(pos("devbox") < pos("nix"));
    }

    #[test]
    fn cycle_reported_with_path() {
        let gr = g(&[("a", &["b"]), ("b", &["c"]), ("c", &["a"]), ("d", &[])]);
        let c = find_cycle(&gr).unwrap();
        assert_eq!(c, vec!["a", "b", "c", "a"]);
        assert!(topo_order(&gr, &set(&["a", "b", "c"])).is_err());
        assert!(topo_order(&gr, &set(&["a", "b", "d"])).is_ok());
    }

    #[test]
    fn closures() {
        let gr = g(&[
            ("a", &["b"]),
            ("b", &["c"]),
            ("c", &[]),
            ("x", &["a"]),
            ("y", &["missing"]),
        ]);
        assert_eq!(dep_closure(&gr, &set(&["a"])), set(&["a", "b", "c"]));
        assert_eq!(dependents_closure(&gr, &set(&["c"])), set(&["a", "b", "x"]));
        assert_eq!(direct_dependents(&gr, "b"), vec!["a"]);
        assert_eq!(dep_closure(&gr, &set(&["y"])), set(&["y"]));
    }
}
