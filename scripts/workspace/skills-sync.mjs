#!/usr/bin/env node
// skills-sync — install external skills into a global store (default ~/.agents/skills),
// link them into the project's .agents/skills, and keep AGENTS.md's routing block current.
//
//   node skills-sync.mjs [status]            what is wanted, installed, linked, drifted
//   node skills-sync.mjs check               ask upstream for newer commits (network)
//   node skills-sync.mjs install [--update]  install missing skills (or update all) into the store
//   node skills-sync.mjs link                link wanted skills into .agents/skills, write .gitignore + lock
//   node skills-sync.mjs routing [--write]   print (or write) AGENTS.md routing block
//   node skills-sync.mjs sync                install missing + link + routing --write
//
// Common flags: --root <dir> --home <dir> --engine git|cli --source <owner/repo> --dry-run --json --force

import fs from 'node:fs';
import path from 'node:path';
import {
  Plan, UserError, activeSources, cacheDir, discoverSkills, emit, frontmatter, git, GITIGNORE_END, GITIGNORE_START,
  isMain, list, loadCatalog, loadConfig, lockPath, lstat, main, managedLinks, parseArgs, readJSON, readText,
  registryPath, replaceBlock, rootFrom, run, scriptDir, skillsHome, sourceKey, today, writeJSON,
} from './lib.mjs';

const HERE = scriptDir(import.meta.url);
export const ROUTING_START = '<!-- workspace:routing:start -->';
export const ROUTING_END = '<!-- workspace:routing:end -->';

// ---------- model ----------

/** Public skills that are direct children of a local folder (for `{ "path": "skills" }` sources). */
function localSkills(dir) {
  let entries = [];
  try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return []; }
  return entries
    .filter((e) => e.isDirectory() && fs.existsSync(path.join(dir, e.name, 'SKILL.md')))
    .filter((e) => frontmatter(fs.readFileSync(path.join(dir, e.name, 'SKILL.md'), 'utf8'))?.metadata?.internal !== true)
    .map((e) => e.name)
    .sort();
}

function wantedEntries(config, root, args = {}) {
  const registry = readJSON(registryPath(skillsHome(config, args)), { skills: {} });
  const lock = readJSON(lockPath(root), { sources: {} });
  const filter = args.source ? list(args.source) : null;
  const out = [];
  for (const src of activeSources(config, root)) {
    const key = sourceKey(src);
    if (filter && !filter.includes(key)) continue;
    let names;
    if (src.skills === '*' || src.skills === undefined) {
      if (src.path) names = localSkills(path.join(root, src.path));
      else names = lock.sources[key]?.skills || Object.entries(registry.skills).filter(([, v]) => v.source === key).map(([k]) => k);
      if (!names.length) names = ['*'];
    } else names = list(src.skills);
    for (const name of names) out.push({ name, source: src, key, profile: src.profile || null });
  }
  return out;
}

function linkTarget(root, home, entry) {
  if (entry.source.path) return path.relative(path.join(root, '.agents', 'skills'), path.join(root, entry.source.path, entry.name));
  return path.join(home, entry.name);
}

export function status(root, config, args = {}) {
  const home = skillsHome(config, args);
  const registry = readJSON(registryPath(home), { skills: {} });
  const lock = readJSON(lockPath(root), { sources: {} });
  const skillsDir = path.join(root, '.agents', 'skills');
  return wantedEntries(config, root, args).map((e) => {
    const reg = registry.skills[e.name];
    const installed = e.source.path ? fs.existsSync(path.join(root, e.source.path, e.name, 'SKILL.md')) : fs.existsSync(path.join(home, e.name, 'SKILL.md'));
    const linkPath = path.join(skillsDir, e.name);
    const st = lstat(linkPath);
    const target = linkTarget(root, home, e);
    let link = 'missing';
    if (st?.isSymbolicLink()) link = fs.readlinkSync(linkPath) === target ? (fs.existsSync(linkPath) ? 'ok' : 'broken') : 'wrong-target';
    else if (st) link = 'shadowed';
    const locked = lock.sources[e.key]?.commit || null;
    const commit = e.source.path ? null : reg?.commit || null;
    return {
      name: e.name, source: e.key, profile: e.profile,
      installed: e.name === '*' ? false : installed, link: e.name === '*' ? 'unknown' : link,
      commit, locked, drift: Boolean(locked && commit && locked !== commit),
      foreign: Boolean(reg && reg.source !== e.key),
    };
  });
}

// ---------- install ----------

function repoUrl(src) {
  if (src.url) return src.url;
  if (src.repo) return `${process.env.WORKSPACE_SKILLS_GIT_BASE || 'https://github.com'}/${src.repo}.git`;
  throw new UserError(`Source has no repo/url: ${JSON.stringify(src)}`);
}

function ensureClone(home, src, { fetch = false } = {}) {
  const dir = path.join(cacheDir(home), sourceKey(src).replace(/[^\w.-]+/g, '__'));
  if (!fs.existsSync(path.join(dir, '.git'))) {
    fs.mkdirSync(path.dirname(dir), { recursive: true });
    run('git', ['clone', '--quiet', repoUrl(src), dir]);
  } else if (fetch) git(dir, ['fetch', '--quiet', '--prune', 'origin']);
  return dir;
}

function resolveRef(dir, src) {
  const ref = src.ref ? `origin/${src.ref}` : 'origin/HEAD';
  return git(dir, ['rev-parse', ref], { allowFail: true }) || git(dir, ['rev-parse', 'HEAD']);
}

function installGit({ home, src, names, commit, plan, registry, force }) {
  const key = sourceKey(src);
  const needFetch = !commit;
  const dir = ensureClone(home, src, { fetch: needFetch });
  let sha = commit || resolveRef(dir, src);
  if (commit && git(dir, ['cat-file', '-e', `${commit}^{commit}`], { allowFail: true }) === null) {
    git(dir, ['fetch', '--quiet', 'origin']);
    sha = commit;
  }
  git(dir, ['checkout', '--quiet', '--detach', sha]);
  const available = discoverSkills(dir);
  const wanted = names.includes('*') ? [...available.values()].filter((s) => !s.internal).map((s) => s.name) : names;
  const result = { source: key, commit: sha, installed: [], missing: [], conflicts: [] };
  for (const name of wanted) {
    const skill = available.get(name);
    if (!skill) { result.missing.push(name); continue; }
    const dest = path.join(home, name);
    const owner = registry.skills[name]?.source;
    if (fs.existsSync(dest) && owner !== key && !force) {
      // Installed by something else (e.g. `npx skills add -g`). Adopt it if it is the same skill, else report.
      const same = !owner && readText(path.join(dest, 'SKILL.md')) === readText(path.join(skill.dir, 'SKILL.md'));
      if (!same) { result.conflicts.push(name); continue; }
      if (!plan.dryRun) registry.skills[name] = { source: key, commit: sha, path: path.relative(dir, skill.dir), engine: 'adopted', installedAt: today() };
      result.installed.push(name);
      continue;
    }
    plan.record(fs.existsSync(dest) ? 'update' : 'create', dest, { source: key });
    if (!plan.dryRun) {
      fs.rmSync(dest, { recursive: true, force: true });
      fs.mkdirSync(home, { recursive: true });
      fs.cpSync(skill.dir, dest, { recursive: true, dereference: true, filter: (p) => path.basename(p) !== '.git' });
      registry.skills[name] = { source: key, commit: sha, path: path.relative(dir, skill.dir), engine: 'git', installedAt: today() };
    }
    result.installed.push(name);
  }
  return result;
}

function installCli({ home, src, names, plan, registry }) {
  // Experimental: delegates to `npx skills add -g`. The CLI decides where global skills land,
  // so we look for them in the usual global locations afterwards.
  const key = sourceKey(src);
  const args = ['-y', 'skills', 'add', src.repo || src.url, '-g', '-y'];
  if (!names.includes('*')) args.push('--skill', ...names);
  plan.record('exec', home, { command: `npx ${args.join(' ')}` });
  const result = { source: key, commit: null, installed: [], missing: [], conflicts: [] };
  if (plan.dryRun) return result;
  run('npx', args);
  const sha = (run('git', ['ls-remote', repoUrl(src), src.ref || 'HEAD'], { allowFail: true }) || '').split(/\s+/)[0] || null;
  const candidates = [home, '~/.agents/skills', '~/.config/agents/skills', '~/.claude/skills'].map((p) => p.replace(/^~/, process.env.HOME || ''));
  for (const name of names) {
    const found = candidates.map((c) => path.join(c, name)).find((p) => fs.existsSync(path.join(p, 'SKILL.md')));
    if (!found) { result.missing.push(name); continue; }
    if (path.dirname(found) !== home) { fs.mkdirSync(home, { recursive: true }); if (!lstat(path.join(home, name))) fs.symlinkSync(found, path.join(home, name), 'dir'); }
    registry.skills[name] = { source: key, commit: sha, engine: 'cli', installedAt: today() };
    result.installed.push(name);
  }
  result.commit = sha;
  return result;
}

export function install(root, config, args = {}) {
  const home = skillsHome(config, args);
  const engine = args.engine || config.skills.engine || 'git';
  const plan = new Plan(root, { dryRun: Boolean(args['dry-run']) });
  const regFile = registryPath(home);
  const registry = readJSON(regFile, { version: 1, skills: {} });
  const lock = readJSON(lockPath(root), { version: 1, sources: {} });
  const bySource = new Map();
  for (const e of wantedEntries(config, root, args)) {
    if (e.source.path) continue; // local skills are linked, not installed
    if (!bySource.has(e.key)) bySource.set(e.key, { src: e.source, names: [] });
    bySource.get(e.key).names.push(e.name);
  }
  const results = [];
  for (const [key, { src, names }] of bySource) {
    const pending = args.update ? names : names.filter((n) => n === '*' || !fs.existsSync(path.join(home, n, 'SKILL.md')) || registry.skills[n]?.source !== key);
    if (!pending.length) { results.push({ source: key, skipped: 'all installed' }); continue; }
    const commit = args.update ? null : lock.sources[key]?.commit || null;
    const r = engine === 'cli'
      ? installCli({ home, src, names: pending, plan, registry })
      : installGit({ home, src, names: pending, commit, plan, registry, force: Boolean(args.force) });
    results.push(r);
  }
  if (!plan.dryRun) writeJSON(regFile, registry);
  return { home, engine, results, ops: plan.ops };
}

// ---------- check (network) ----------

export function check(root, config, args = {}) {
  const home = skillsHome(config, args);
  const registry = readJSON(registryPath(home), { skills: {} });
  const rows = [];
  const seen = new Set();
  for (const e of wantedEntries(config, root, args)) {
    if (e.source.path || seen.has(e.key)) continue;
    seen.add(e.key);
    const installedCommits = [...new Set(Object.values(registry.skills).filter((v) => v.source === e.key).map((v) => v.commit).filter(Boolean))];
    let latest = null;
    let changed = [];
    try {
      const dir = ensureClone(home, e.source, { fetch: true });
      latest = resolveRef(dir, e.source);
      for (const c of installedCommits) {
        if (c === latest) continue;
        const files = git(dir, ['diff', '--name-only', c, latest], { allowFail: true }) || '';
        const skills = discoverSkills(dir);
        for (const s of skills.values()) {
          const rel = path.relative(dir, s.dir) + '/';
          if (files.split('\n').some((f) => f.startsWith(rel))) changed.push(s.name);
        }
      }
    } catch (err) { rows.push({ source: e.key, error: err.message }); continue; }
    changed = [...new Set(changed)].sort();
    rows.push({ source: e.key, installed: installedCommits, latest, notInstalled: installedCommits.length === 0, upToDate: installedCommits.length > 0 && installedCommits.every((c) => c === latest), changedSkills: changed });
  }
  return rows;
}

// ---------- link ----------

export function link(root, config, args = {}) {
  const home = skillsHome(config, args);
  const plan = new Plan(root, { dryRun: Boolean(args['dry-run']) });
  const skillsDir = path.join(root, '.agents', 'skills');
  plan.mkdir(skillsDir);
  const registry = readJSON(registryPath(home), { skills: {} });
  const wanted = wantedEntries(config, root, args).filter((e) => e.name !== '*');
  const problems = [];
  const linked = [];
  for (const e of wanted) {
    const target = linkTarget(root, home, e);
    const resolved = path.resolve(skillsDir, target);
    if (!fs.existsSync(path.join(resolved, 'SKILL.md'))) { problems.push({ name: e.name, problem: 'not installed', fix: 'skills-sync.mjs install' }); continue; }
    const linkPath = path.join(skillsDir, e.name);
    const st = lstat(linkPath);
    if (st && !st.isSymbolicLink()) { problems.push({ name: e.name, problem: 'a committed folder with this name already exists in .agents/skills', fix: 'rename one of them' }); continue; }
    plan.symlink(linkPath, target);
    linked.push(e.name);
  }
  // Remove links we manage that are no longer wanted.
  const keep = new Set(linked);
  for (const name of managedLinks(root)) {
    if (keep.has(name)) continue;
    const p = path.join(skillsDir, name);
    if (lstat(p)?.isSymbolicLink()) plan.remove(p);
  }
  // .gitignore block. No trailing slash: git sees a symlink as a file, so `/name/` would not match it.
  const gi = path.join(skillsDir, '.gitignore');
  const body = linked.slice().sort().map((n) => `/${n}`).join('\n');
  plan.write(gi, replaceBlock(readText(gi, ''), GITIGNORE_START, GITIGNORE_END, body), { overwrite: true });
  // .claude/skills -> ../.agents/skills (Claude Code reads .claude/skills, other agents read .agents/skills)
  plan.symlink(path.join(root, '.claude', 'skills'), path.join('..', '.agents', 'skills'));
  // Lock: what each source was at when this project last linked it.
  const lock = readJSON(lockPath(root), { version: 1, sources: {} });
  const next = { version: 1, sources: {} };
  for (const e of wanted) {
    if (e.source.path || !linked.includes(e.name)) continue;
    const reg = registry.skills[e.name];
    next.sources[e.key] ??= { commit: reg?.commit || lock.sources[e.key]?.commit || null, skills: [] };
    next.sources[e.key].skills.push(e.name);
  }
  for (const s of Object.values(next.sources)) s.skills.sort();
  if (Object.keys(next.sources).length) plan.write(lockPath(root), JSON.stringify(next, null, 2) + '\n', { overwrite: true });
  return { linked, problems, ops: plan.ops };
}

// ---------- routing ----------

export function renderRouting(root, config, catalog) {
  const skillsDir = path.join(root, '.agents', 'skills');
  const present = new Set();
  try { for (const n of fs.readdirSync(skillsDir)) if (fs.existsSync(path.join(skillsDir, n, 'SKILL.md'))) present.add(n); } catch { /* none yet */ }
  const lock = readJSON(lockPath(root), { sources: {} });
  const wanted = new Set(wantedEntries(config, root).map((e) => e.name));
  const active = new Set([...present, ...wanted].filter((n) => n !== '*'));
  const has = (n) => active.has(n);
  const code = (names) => names.filter(has).map((n) => `\`${n}\``).join(', ');
  const fromSources = (keys = []) => keys.flatMap((k) => lock.sources[k]?.skills || []).concat(
    keys.flatMap((k) => (config.skills.sources || []).filter((s) => sourceKey(s) === k && Array.isArray(s.skills)).flatMap((s) => s.skills)));

  const phaseRows = (catalog.phases || []).map((ph) => {
    const skills = Object.entries(catalog.skills || {}).filter(([n, s]) => s.phase === ph.id && has(n)).map(([n]) => n);
    const ws = { define: 'workspace-changes', plan: 'workspace-changes', build: 'workspace-git', verify: null, review: 'workspace-git', ship: 'workspace-release' }[ph.id];
    const own = ws && has(ws) && !skills.includes(ws) ? ` · paths/git: \`${ws}\`` : '';
    return `| ${ph.label} | ${ph.command} | ${code(skills) || '—'}${own} | ${ph.output} |`;
  });

  const tagRows = Object.entries(catalog.tags || {}).map(([tag, t]) => {
    const load = [...new Set([...(t.load || []), ...fromSources(t.loadSources)])];
    const l = code(load);
    const r = code(t.review || []);
    const v = code(t.verify || []);
    if (!l && !r) return null;
    return `| \`[${tag}]\` | ${t.description} | ${l || '—'} | ${[r, v].filter(Boolean).join(' · ') || '—'} |`;
  }).filter(Boolean);

  const other = [...active].filter((n) => !catalog.skills?.[n]).sort();

  return [
    '<!-- Generated by `node scripts/workspace/skills-sync.mjs routing --write` from .agents/workspace.json. Edit the config, not this block. -->',
    '',
    '### Lifecycle',
    '',
    'Work moves through these phases in order. Each phase names the skills to load and where its output goes.',
    '',
    '| Phase | Command | Skills | Output |',
    '|---|---|---|---|',
    ...phaseRows,
    '',
    '### Task tags',
    '',
    'Every plan task carries tags. Before building a task, load the skills for its tags; before ticking it, run the review skills.',
    'The plan already lists them per task (`skills:` and `review:`); this table is how they were chosen.',
    '',
    '| Tag | Use when the task… | Load while building | Run before marking done |',
    '|---|---|---|---|',
    ...(tagRows.length ? tagRows : ['| — | no tag skills installed | — | — |']),
    '',
    ...(other.length ? ['### Other installed skills', '', other.map((n) => `\`${n}\``).join(', '), ''] : []),
    '### Precedence',
    '',
    ...(catalog.precedence || []).map((p) => `- ${p}`),
  ].join('\n');
}

export function routing(root, config, args = {}) {
  const catalog = loadCatalog(HERE);
  const block = renderRouting(root, config, catalog);
  const agents = path.join(root, 'AGENTS.md');
  let changed = false;
  if (args.write) {
    const plan = new Plan(root, { dryRun: Boolean(args['dry-run']) });
    const current = readText(agents, '');
    const next = current.includes(ROUTING_START)
      ? replaceBlock(current, ROUTING_START, ROUTING_END, block)
      : replaceBlock(current.replace(/\n*$/, '') + '\n\n## Skill routing\n', ROUTING_START, ROUTING_END, block);
    changed = plan.write(agents, next, { overwrite: true });
  }
  return { block, changed };
}

// ---------- cli ----------

const fmtProblems = (problems) => {
  const by = new Map();
  for (const p of problems) { const k = `${p.problem} → ${p.fix}`; by.set(k, [...(by.get(k) || []), p.name]); }
  return [...by].map(([k, names]) => `! ${names.length} ${k.split(' → ')[0]} (${names.join(', ')})\n    fix: ${k.split(' → ')[1]}`);
};

const fmtStatus = (rows) => {
  if (!rows.length) return 'No skills wanted. Check skills.profiles and skills.sources in .agents/workspace.json.';
  const w = Math.max(...rows.map((r) => r.name.length), 7);
  const lines = rows.map((r) => `${(r.name === '*' ? '* (all)' : r.name).padEnd(w)}  ${(r.installed ? 'installed' : 'MISSING').padEnd(9)}  link:${r.link.padEnd(12)} ${r.drift ? 'DRIFT ' : ''}${r.foreign ? 'FOREIGN ' : ''}${r.source}`);
  const missing = rows.filter((r) => !r.installed).length;
  const unlinked = rows.filter((r) => r.link !== 'ok').length;
  const drift = rows.filter((r) => r.drift).length;
  return [`${'skill'.padEnd(w)}  state      link`, ...lines, '', `${rows.length} wanted · ${missing} missing · ${unlinked} not linked · ${drift} drifted from lock`].join('\n');
};

export async function cli(argv) {
  const args = parseArgs(argv);
  const cmd = args._[0] || 'status';
  const root = rootFrom(args);
  const config = loadConfig(root);
  switch (cmd) {
    case 'status': {
      const rows = status(root, config, args);
      emit(args, { ok: rows.every((r) => r.installed && r.link === 'ok'), skills: rows }, (d) => fmtStatus(d.skills));
      return 0;
    }
    case 'check': {
      const rows = check(root, config, args);
      emit(args, { sources: rows }, (d) => d.sources.map((r) => r.error ? `${r.source}: ERROR ${r.error}` : `${r.source}: ${r.notInstalled ? 'not installed' : r.upToDate ? 'up to date' : `update available → ${r.latest?.slice(0, 7)}`}${r.changedSkills?.length ? ` (changed: ${r.changedSkills.join(', ')})` : ''}`).join('\n') || 'No remote sources.');
      return 0;
    }
    case 'install': {
      const r = install(root, config, args);
      emit(args, r, (d) => [`store: ${d.home} (engine: ${d.engine})`, ...d.results.map((x) => x.skipped ? `${x.source}: ${x.skipped}` : `${x.source} @ ${String(x.commit).slice(0, 7)}: installed ${x.installed.length}${x.missing.length ? ` · NOT FOUND upstream: ${x.missing.join(', ')}` : ''}${x.conflicts.length ? ` · CONFLICT (already in the store from another source or tool; --force replaces it): ${x.conflicts.join(', ')}` : ''}`)].join('\n'));
      return r.results.some((x) => x.missing?.length || x.conflicts?.length) ? 1 : 0;
    }
    case 'link': {
      const r = link(root, config, args);
      emit(args, r, (d) => [`linked ${d.linked.length} skill(s)`, ...fmtProblems(d.problems)].join('\n'));
      return r.problems.length ? 1 : 0;
    }
    case 'routing': {
      const r = routing(root, config, args);
      emit(args, r, (d) => (args.write ? (d.changed ? 'AGENTS.md routing block updated.' : 'AGENTS.md routing block already current.') : d.block));
      return 0;
    }
    case 'sync': {
      const i = install(root, config, args);
      const l = link(root, config, args);
      const r = routing(root, config, { ...args, write: true });
      emit(args, { install: i, link: l, routing: { changed: r.changed } }, () => [
        ...i.results.map((x) => x.skipped ? `${x.source}: ${x.skipped}` : `${x.source}: installed ${x.installed.length}${x.missing.length ? ` · NOT FOUND: ${x.missing.join(', ')}` : ''}`),
        `linked ${l.linked.length} skill(s)`,
        ...fmtProblems(l.problems),
        r.changed ? 'AGENTS.md routing updated.' : 'AGENTS.md routing current.',
      ].join('\n'));
      return l.problems.length ? 1 : 0;
    }
    default:
      throw new UserError(`Unknown command "${cmd}". Use status, check, install, link, routing or sync.`);
  }
}

if (isMain(import.meta.url)) main(cli);
