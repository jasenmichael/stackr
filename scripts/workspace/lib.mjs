// Shared helpers for workspace scripts. Zero dependencies, Node >= 20.
// Each skill ships its own copy of the scripts it needs (skills install one folder at a time),
// so the same file appears in several skills. Keep the copies identical when editing.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export class UserError extends Error {}

// ---------- args & output ----------

const DEFAULT_BOOLEANS = ['json', 'dry-run', 'help', 'force', 'yes', 'check', 'write', 'update', 'local', 'undo'];

/** Minimal flag parser. Repeated flags become arrays. `--no-x` sets x=false. */
export function parseArgs(argv, { boolean = [] } = {}) {
  const bools = new Set([...DEFAULT_BOOLEANS, ...boolean]);
  const out = { _: [] };
  const set = (k, v) => {
    if (k in out && !bools.has(k)) out[k] = [].concat(out[k], v);
    else out[k] = v;
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--') { out._.push(...argv.slice(i + 1)); break; }
    if (!a.startsWith('--')) { out._.push(a); continue; }
    const eq = a.indexOf('=');
    const key = eq === -1 ? a.slice(2) : a.slice(2, eq);
    if (key.startsWith('no-') && eq === -1) { out[key.slice(3)] = false; continue; }
    if (eq !== -1) set(key, a.slice(eq + 1));
    else if (bools.has(key)) out[key] = true;
    else if (i + 1 < argv.length && !argv[i + 1].startsWith('--')) set(key, argv[++i]);
    else out[key] = true;
  }
  return out;
}

export const list = (v) => (v === undefined || v === true || v === false ? [] : [].concat(v))
  .flatMap((s) => String(s).split(','))
  .map((s) => s.trim())
  .filter(Boolean);

export function emit(args, data, human) {
  if (args.json) process.stdout.write(JSON.stringify(data, null, 2) + '\n');
  else process.stdout.write((typeof human === 'function' ? human(data) : String(human ?? '')).replace(/\n*$/, '\n'));
}

/** Run a CLI entry point with consistent error handling. */
export async function main(fn) {
  try {
    const code = await fn(process.argv.slice(2));
    process.exitCode = typeof code === 'number' ? code : 0;
  } catch (e) {
    if (e instanceof UserError) {
      if (process.argv.includes('--json')) process.stdout.write(JSON.stringify({ ok: false, error: e.message }, null, 2) + '\n');
      else process.stderr.write(`error: ${e.message}\n`);
      process.exitCode = 2;
    } else throw e;
  }
}

export const scriptDir = (metaUrl) => path.dirname(fileURLToPath(metaUrl));
export const isMain = (metaUrl) => process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(metaUrl);

// ---------- process ----------

export function run(cmd, args = [], { cwd, allowFail = false, input, env } = {}) {
  try {
    return execFileSync(cmd, args, {
      cwd, input, encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'],
      env: env ? { ...process.env, ...env } : process.env,
    }).trim();
  } catch (e) {
    if (allowFail) return null;
    const detail = (e.stderr || e.stdout || e.message || '').toString().trim();
    throw new UserError(`\`${cmd} ${args.join(' ')}\` failed: ${detail}`);
  }
}

export function has(cmd) {
  try { execFileSync(cmd, ['--version'], { stdio: 'ignore' }); return true; } catch { return false; }
}

export const git = (root, args, opts = {}) => run('git', args, { cwd: root, ...opts });
export const isGitRepo = (root) => git(root, ['rev-parse', '--is-inside-work-tree'], { allowFail: true }) === 'true';

// ---------- paths & config ----------

export const expandHome = (p) => (p && p.startsWith('~') ? path.join(os.homedir(), p.slice(1)) : p);

export function findRoot(start = process.cwd()) {
  let dir = path.resolve(start);
  for (;;) {
    if (fs.existsSync(path.join(dir, '.agents', 'workspace.json')) || fs.existsSync(path.join(dir, '.git'))) return dir;
    const parent = path.dirname(dir);
    if (parent === dir) return path.resolve(start);
    dir = parent;
  }
}

export const rootFrom = (args) => (args.root ? path.resolve(String(args.root)) : findRoot());
export const configPath = (root) => path.join(root, '.agents', 'workspace.json');

export function withDefaults(c = {}) {
  return {
    ...c,
    project: { kind: 'app', packages: [], node: 'none', ...c.project },
    version: { strategy: 'lockstep', targets: [], ...c.version },
    git: { main: 'main', merge: 'squash', sync: 'merge', taskBranches: false, ...c.git },
    changelog: { conflicts: 'union', ...c.changelog },
    skills: { home: '~/.agents/skills', engine: 'git', profiles: ['core'], sources: [], ...c.skills },
    root: { allow: [], ...c.root },
  };
}

export function loadConfig(root, { required = true } = {}) {
  const p = configPath(root);
  if (!fs.existsSync(p)) {
    if (required) throw new UserError(`No .agents/workspace.json in ${root}. Run the workspace-init or workspace-adopt skill first.`);
    return null;
  }
  try { return withDefaults(JSON.parse(fs.readFileSync(p, 'utf8'))); }
  catch (e) { throw new UserError(`Invalid JSON in ${p}: ${e.message}`); }
}

export const readText = (p, fallback = null) => (fs.existsSync(p) ? fs.readFileSync(p, 'utf8') : fallback);
export const readJSON = (p, fallback = null) => (fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, 'utf8')) : fallback);
export const writeJSON = (p, data) => { fs.mkdirSync(path.dirname(p), { recursive: true }); fs.writeFileSync(p, JSON.stringify(data, null, 2) + '\n'); };

export function lstat(p) { try { return fs.lstatSync(p); } catch { return null; } }

/** Expand a glob with `*` wildcards inside segments (no `**`). Returns root-relative paths that exist. */
export function expandGlob(root, pattern) {
  const segs = pattern.split('/').filter(Boolean);
  let found = [''];
  for (const seg of segs) {
    const next = [];
    for (const base of found) {
      if (!seg.includes('*')) { if (fs.existsSync(path.join(root, base, seg))) next.push(path.join(base, seg)); continue; }
      const re = new RegExp('^' + seg.split('*').map((s) => s.replace(/[.+?^${}()|[\]\\]/g, '\\$&')).join('[^/]*') + '$');
      let entries = [];
      try { entries = fs.readdirSync(path.join(root, base)); } catch { /* not a dir */ }
      for (const e of entries.sort()) if (re.test(e) && !e.startsWith('.')) next.push(path.join(base, e));
    }
    found = next;
  }
  return found.filter(Boolean);
}

// ---------- dry-run aware file plan ----------

export class Plan {
  constructor(root, { dryRun = false } = {}) { this.root = root; this.dryRun = dryRun; this.ops = []; }
  rel(p) { return path.relative(this.root, p) || '.'; }
  record(op, p, extra = {}) { this.ops.push({ op, path: this.rel(p), ...extra }); }

  mkdir(p) {
    if (fs.existsSync(p)) return false;
    this.record('mkdir', p);
    if (!this.dryRun) fs.mkdirSync(p, { recursive: true });
    return true;
  }

  write(p, content, { overwrite = false } = {}) {
    const current = readText(p);
    if (current !== null && !overwrite) { this.record('skip', p, { reason: 'exists' }); return false; }
    if (current === content) return false;
    this.record(current === null ? 'create' : 'update', p);
    if (!this.dryRun) { fs.mkdirSync(path.dirname(p), { recursive: true }); fs.writeFileSync(p, content); }
    return true;
  }

  copy(src, dest, { overwrite = false } = {}) {
    const content = fs.readFileSync(src);
    const exists = fs.existsSync(dest);
    if (exists && !overwrite) { this.record('skip', dest, { reason: 'exists' }); return false; }
    if (exists && Buffer.compare(fs.readFileSync(dest), content) === 0) return false;
    this.record(exists ? 'update' : 'create', dest);
    if (!this.dryRun) {
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      fs.writeFileSync(dest, content);
      fs.chmodSync(dest, fs.statSync(src).mode);
    }
    return true;
  }

  symlink(p, target) {
    const st = lstat(p);
    if (st?.isSymbolicLink()) {
      if (fs.readlinkSync(p) === target) return false;
      this.record('relink', p, { target });
      if (!this.dryRun) { fs.unlinkSync(p); fs.symlinkSync(target, p, 'dir'); }
      return true;
    }
    if (st) { this.record('conflict', p, { reason: 'exists and is not a symlink', target }); return false; }
    this.record('symlink', p, { target });
    if (!this.dryRun) { fs.mkdirSync(path.dirname(p), { recursive: true }); fs.symlinkSync(target, p, 'dir'); }
    return true;
  }

  remove(p) {
    if (!lstat(p)) return false;
    this.record('remove', p);
    if (!this.dryRun) fs.rmSync(p, { recursive: true, force: true });
    return true;
  }

  summary() {
    const counts = {};
    for (const o of this.ops) counts[o.op] = (counts[o.op] || 0) + 1;
    return counts;
  }

  human() {
    if (!this.ops.length) return 'Nothing to do.';
    const lines = this.ops.map((o) => `${o.op.padEnd(8)} ${o.path}${o.target ? ` -> ${o.target}` : ''}${o.reason ? `  (${o.reason})` : ''}`);
    return (this.dryRun ? '[dry run] ' : '') + `${this.ops.length} operation(s)\n` + lines.join('\n');
  }
}

/** Replace (or append) the text between two marker lines. Returns new text. */
export function replaceBlock(text, start, end, body) {
  const block = `${start}\n${body.replace(/\n*$/, '')}\n${end}`;
  const i = text.indexOf(start);
  const j = text.indexOf(end);
  if (i !== -1 && j > i) return text.slice(0, i) + block + text.slice(j + end.length);
  return text.replace(/\n*$/, '') + (text.trim() ? '\n\n' : '') + block + '\n';
}

export function render(template, vars) {
  return template.replace(/\{\{\s*([\w.]+)\s*\}\}/g, (m, key) => {
    const v = key.split('.').reduce((o, k) => (o == null ? undefined : o[k]), vars);
    return v === undefined || v === null ? m : String(v);
  });
}

export const slugify = (s) => String(s).toLowerCase().normalize('NFKD').replace(/[^\w\s-]/g, '').trim().replace(/[\s_]+/g, '-').replace(/-+/g, '-').replace(/^-|-$/g, '');
export const today = () => new Date().toISOString().slice(0, 10);
export const pad = (n, w = 4) => String(n).padStart(w, '0');

// ---------- frontmatter ----------

/** Very small YAML-frontmatter reader: top-level scalars plus one level of nested maps. */
export function frontmatter(text) {
  const m = /^---\r?\n([\s\S]*?)\r?\n---/.exec(text || '');
  if (!m) return null;
  const out = {};
  let parent = null;
  for (const line of m[1].split(/\r?\n/)) {
    if (!line.trim() || line.trim().startsWith('#')) continue;
    const nested = /^\s+([\w-]+):\s*(.*)$/.exec(line);
    const top = /^([\w-]+):\s*(.*)$/.exec(line);
    const val = (v) => {
      v = v.trim().replace(/^["']|["']$/g, '');
      return v === 'true' ? true : v === 'false' ? false : v;
    };
    if (top) { const [, k, v] = top; if (v === '') { out[k] = {}; parent = k; } else { out[k] = val(v); parent = null; } }
    else if (nested && parent) out[parent][nested[1]] = val(nested[2]);
  }
  return out;
}

// ---------- semver ----------

const SEMVER = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+([0-9A-Za-z.-]+))?$/;
export function parseSemver(v) {
  const m = SEMVER.exec(String(v ?? '').trim());
  return m ? { major: +m[1], minor: +m[2], patch: +m[3], pre: m[4] || null } : null;
}
export function bumpSemver(v, kind) {
  const s = parseSemver(v);
  if (!s) throw new UserError(`Not a semantic version: "${v}"`);
  if (kind === 'major') return `${s.major + 1}.0.0`;
  if (kind === 'minor') return `${s.major}.${s.minor + 1}.0`;
  if (kind === 'patch') return `${s.major}.${s.minor}.${s.patch + 1}`;
  throw new UserError(`Unknown bump "${kind}" (use major, minor or patch)`);
}

// ---------- changelog (Keep a Changelog 1.1.0) ----------

export const KAC_SECTIONS = ['Added', 'Changed', 'Deprecated', 'Removed', 'Fixed', 'Security'];

export function parseChangelog(text) {
  const lines = String(text ?? '').replace(/\r\n/g, '\n').split('\n');
  const isRef = (l) => /^\[[^\]]+\]:\s*\S+/.test(l);
  let refStart = lines.length;
  while (refStart > 0 && (isRef(lines[refStart - 1]) || lines[refStart - 1].trim() === '')) refStart--;
  const releases = [];
  for (let i = 0; i < refStart; i++) {
    const m = /^## \[([^\]]+)\](?:\s+-\s+(\S+))?/.exec(lines[i]);
    if (m) {
      if (releases.length) releases.at(-1).end = i;
      releases.push({ name: m[1], date: m[2] ?? null, start: i, end: refStart });
    }
  }
  for (const r of releases) {
    r.sections = {};
    let sec = null;
    for (let i = r.start + 1; i < r.end; i++) {
      const l = lines[i];
      const h = /^### (.+?)\s*$/.exec(l);
      if (h) { sec = h[1]; r.sections[sec] ??= []; continue; }
      if (!sec) continue;
      const items = r.sections[sec];
      if (/^[-*] /.test(l)) items.push(l.replace(/^[-*] /, '').trimEnd());
      else if (/^\s+\S/.test(l) && items.length) items[items.length - 1] += '\n' + l.trimEnd();
    }
  }
  return { lines, releases, refStart, refs: lines.slice(refStart).filter(isRef) };
}

export const unreleasedOf = (cl) => cl.releases.find((r) => r.name.toLowerCase() === 'unreleased') || null;
export const entryCount = (sections) => Object.values(sections || {}).reduce((n, a) => n + a.length, 0);

export function renderSections(sections) {
  const names = [...KAC_SECTIONS.filter((s) => sections[s]?.length), ...Object.keys(sections).filter((s) => !KAC_SECTIONS.includes(s) && sections[s].length)];
  return names.map((s) => `### ${s}\n\n${sections[s].map((e) => `- ${e}`).join('\n')}\n`).join('\n');
}

// ---------- plans & tasks ----------

const TASK_RE = /^(\s*)- \[( |x|X)\] (T\d+)\b[:.]?\s*(.*)$/;

export function parsePlan(text) {
  const tasks = [];
  let phase = null;
  String(text ?? '').split('\n').forEach((line, i) => {
    const ph = /^##\s+(.+?)\s*$/.exec(line);
    if (ph) { phase = ph[1]; return; }
    const m = TASK_RE.exec(line);
    if (!m) return;
    let rest = m[4];
    const tags = [];
    let t;
    while ((t = /^\[([a-z0-9-]+)\]\s*/i.exec(rest))) { tags.push(t[1].toLowerCase()); rest = rest.slice(t[0].length); }
    const parts = rest.split(/\s+[—·|]\s+/);
    const task = { id: m[3], done: m[2] !== ' ', title: parts.shift().trim(), tags, phase, line: i, skills: [], review: [], depends: [] };
    for (const p of parts) {
      const kv = /^(skills|review|depends|verify)\s*:\s*(.+)$/i.exec(p.trim());
      if (kv) task[kv[1].toLowerCase()] = kv[2].split(/,\s*/).map((s) => s.trim()).filter(Boolean);
    }
    tasks.push(task);
  });
  return tasks;
}

export function setTaskDone(text, id, done = true) {
  let hit = false;
  const out = text.split('\n').map((line) => {
    const m = TASK_RE.exec(line);
    if (!m || m[3] !== id) return line;
    hit = true;
    return line.replace(/- \[( |x|X)\]/, done ? '- [x]' : '- [ ]');
  }).join('\n');
  if (!hit) throw new UserError(`Task ${id} not found`);
  return out;
}

// ---------- skills ----------

export function loadCatalog(dir) {
  const p = path.join(dir, 'catalog.json');
  return readJSON(p, { version: 1, phases: [], skills: {}, tags: {}, profiles: {} });
}

export const sourceKey = (s) => s.repo || s.url || (s.path ? `path:${s.path}` : 'unknown');

function whenSatisfied(root, when) {
  if (!when) return true;
  return list(when).some((pattern) => expandGlob(root, pattern).length > 0);
}

/** Sources active for this project given its profiles and `when` conditions. */
export function activeSources(config, root) {
  const profiles = new Set(config.skills.profiles || []);
  return (config.skills.sources || []).filter((s) => (!s.profile || profiles.has(s.profile)) && whenSatisfied(root, s.when));
}

export function skillsHome(config, args = {}) {
  return path.resolve(expandHome(String(args.home || process.env.WORKSPACE_SKILLS_HOME || config.skills.home || '~/.agents/skills')));
}
export const registryPath = (home) => path.join(path.dirname(home), '.skills-registry.json');
export const cacheDir = (home) => path.join(path.dirname(home), '.cache', 'skills');
export const lockPath = (root) => path.join(root, '.agents', 'skills.lock.json');

export const GITIGNORE_START = '# >>> workspace-skills: managed links (generated by skills-sync.mjs; do not edit inside this block)';
export const GITIGNORE_END = '# <<< workspace-skills';

export function managedLinks(root) {
  const text = readText(path.join(root, '.agents', 'skills', '.gitignore'), '');
  const i = text.indexOf(GITIGNORE_START);
  const j = text.indexOf(GITIGNORE_END);
  if (i === -1 || j < i) return [];
  return text.slice(i + GITIGNORE_START.length, j).split('\n').map((l) => l.trim()).filter((l) => l.startsWith('/')).map((l) => l.slice(1));
}

/** Find skill directories (folders containing SKILL.md) inside a checked-out repo, per skills CLI discovery rules. */
export function discoverSkills(repoDir) {
  const found = new Map();
  const containers = ['', 'skills', 'skills/.curated', 'skills/.experimental', '.agents/skills', '.claude/skills'];
  const visit = (dir, depth) => {
    const skillFile = path.join(dir, 'SKILL.md');
    if (fs.existsSync(skillFile)) {
      const fm = frontmatter(fs.readFileSync(skillFile, 'utf8')) || {};
      const name = fm.name || path.basename(dir);
      if (!found.has(name)) found.set(name, { name, dir, internal: fm.metadata?.internal === true, description: fm.description || '' });
      return; // a SKILL.md shadows anything nested below it
    }
    if (depth <= 0) return;
    let entries = [];
    try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
    for (const e of entries) if ((e.isDirectory() || e.isSymbolicLink()) && e.name !== '.git' && e.name !== 'node_modules') visit(path.join(dir, e.name), depth - 1);
  };
  for (const c of containers) {
    const d = path.join(repoDir, c);
    if (!fs.existsSync(d)) continue;
    if (c === '') { if (fs.existsSync(path.join(d, 'SKILL.md'))) visit(d, 0); continue; }
    visit(d, 3);
  }
  return found;
}
