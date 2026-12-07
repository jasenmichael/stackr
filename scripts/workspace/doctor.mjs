#!/usr/bin/env node
// doctor — check a repository against the workspace layout and conventions. Read-only.
//
//   node doctor.mjs [--root <dir>] [--json] [--strict]
//
// Exit codes: 0 no errors (warnings allowed unless --strict), 1 errors found, 2 usage error.

import fs from 'node:fs';
import path from 'node:path';
import {
  activeSources, emit, frontmatter, git, isGitRepo, isMain, loadConfig, lstat, main, managedLinks, parseArgs,
  parseChangelog, parseSemver, readJSON, readText, rootFrom, unreleasedOf, withDefaults,
} from './lib.mjs';
import { expandTargets, readVersion } from './version-sync.mjs';

export const ROOT_BASE = [
  '.agents', '.claude', '.git', '.github', '.gitignore', '.gitattributes', '.editorconfig',
  'mise.toml', '.mise.toml', 'mise.lock', 'mise.local.toml',
  'AGENTS.md', 'CLAUDE.md', 'README.md', 'SPEC.md', 'ROADMAP.md', 'CHANGELOG.md', 'VERSION', 'LICENSE', 'LICENSE.md',
  'docs', 'skills', 'src', 'tests', 'scripts', 'docker', 'data', 'build',
];
export const ROOT_NODE = [
  'package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml', 'node_modules', '.npmrc', '.nvmrc', '.npmignore',
  'tsconfig.json', 'tsconfig.base.json', 'biome.json', 'biome.jsonc', 'eslint.config.js', 'eslint.config.mjs', 'eslint.config.ts',
  '.prettierrc', '.prettierrc.json', 'prettier.config.js', 'prettier.config.mjs', '.prettierignore',
  'vitest.config.ts', 'vitest.config.mts', 'vitest.workspace.ts', 'turbo.json', 'dist',
];
// License files GitHub detects at the root: LICENSE, LICENSE.md/.txt, or LICENSE-<ID>.
export const isLicenseFile = (name) => /^LICENSE(-[A-Za-z0-9.]+)?(\.(md|txt))?$/.test(name);
const REQUIRED_FILES = ['AGENTS.md', 'CLAUDE.md', 'README.md', 'SPEC.md', 'ROADMAP.md', 'CHANGELOG.md', 'VERSION'];
const REQUIRED_DIRS = ['.agents/docs/changes', '.agents/docs/adrs', '.agents/docs/templates', '.agents/skills', 'docs', '.github/workflows'];

export function doctor(root) {
  const findings = [];
  const add = (severity, id, message, fix) => findings.push({ severity, id, message, ...(fix ? { fix } : {}) });
  const exists = (p) => fs.existsSync(path.join(root, p));
  const gitRepo = isGitRepo(root);

  // --- config
  let config = null;
  const cfgFile = path.join(root, '.agents', 'workspace.json');
  if (!fs.existsSync(cfgFile)) add('error', 'config.missing', '.agents/workspace.json is missing', 'scaffold.mjs config … (workspace-init) or workspace-adopt');
  else {
    try { config = loadConfig(root); } catch (e) { add('error', 'config.invalid', e.message); }
    if (config && !config.project?.name) add('error', 'config.name', 'workspace.json: project.name is required');
    if (config && !['none', 'packages', 'root'].includes(config.project.node)) add('error', 'config.node', `workspace.json: project.node must be none, packages or root (got "${config.project.node}")`);
  }
  config ??= withDefaults({});

  // --- required files & dirs
  for (const f of REQUIRED_FILES) if (!exists(f)) add('error', 'file.missing', `${f} is missing`, 'scaffold.mjs apply');
  let rootNames = [];
  try { rootNames = fs.readdirSync(root); } catch { /* ignore */ }
  if (!rootNames.some(isLicenseFile)) add('warn', 'file.license', 'No LICENSE at the root (GitHub only detects licenses there)');
  for (const d of REQUIRED_DIRS) if (!exists(d)) add('error', 'dir.missing', `${d}/ is missing`, 'scaffold.mjs apply');
  if (!exists('src') && (config.project.packages || []).length) add('error', 'dir.src', 'src/ is missing but packages are configured');

  const claude = readText(path.join(root, 'CLAUDE.md'));
  if (claude !== null && !/^@AGENTS\.md\s*$/m.test(claude)) add('error', 'claude.import', 'CLAUDE.md must import AGENTS.md with a line `@AGENTS.md`', 'replace CLAUDE.md with the single line @AGENTS.md');

  const agents = readText(path.join(root, 'AGENTS.md'));
  if (agents !== null && !agents.includes('<!-- workspace:routing:start -->')) add('warn', 'agents.routing', 'AGENTS.md has no skill routing block', 'skills-sync.mjs routing --write');

  // --- .claude/skills symlink
  const cs = lstat(path.join(root, '.claude', 'skills'));
  if (!cs) add('error', 'claude.skills', '.claude/skills is missing (Claude Code reads project skills only from there)', 'ln -s ../.agents/skills .claude/skills');
  else if (!cs.isSymbolicLink() || path.normalize(fs.readlinkSync(path.join(root, '.claude', 'skills'))) !== path.normalize('../.agents/skills')) add('error', 'claude.skills', '.claude/skills must be a symlink to ../.agents/skills');

  // --- root allowlist
  const allow = new Set([...ROOT_BASE, ...(config.project.node === 'root' ? ROOT_NODE : []), ...(config.root.allow || [])]);
  let entries = [];
  try { entries = fs.readdirSync(root); } catch { /* ignore */ }
  let ignored = new Set();
  if (gitRepo && entries.length) {
    const out = git(root, ['check-ignore', '--stdin'], { input: entries.join('\n') + '\n', allowFail: true });
    ignored = new Set((out || '').split('\n').filter(Boolean));
  }
  for (const e of entries) {
    if (allow.has(e) || isLicenseFile(e) || ignored.has(e) || e === '.DS_Store') continue;
    const nodeFile = ROOT_NODE.includes(e);
    add('error', 'root.unexpected', nodeFile
      ? `${e} is at the root but project.node is "${config.project.node}". Node files belong at the root only for node-only projects or npm packages.`
      : `${e} is not in the root allowlist`,
    nodeFile ? 'move it into src/<package>/, or set project.node to "root" if this is a node-only project' : 'move it (docker files → docker/, docs → docs/, configs → src/<package>/), or add it to root.allow in .agents/workspace.json');
  }

  // --- gitignore / gitattributes
  const gi = readText(path.join(root, '.gitignore'), '');
  for (const d of ['build', 'data']) if (!new RegExp(`^/?${d}/?\\s*$`, 'm').test(gi)) add('error', 'gitignore', `.gitignore must ignore /${d}/`);
  const ga = readText(path.join(root, '.gitattributes'), '');
  if (config.changelog.conflicts === 'union' && !/^CHANGELOG\.md\s+.*merge=union/m.test(ga)) add('warn', 'gitattributes.union', '.gitattributes should contain `CHANGELOG.md merge=union` so parallel PRs do not conflict on the changelog');

  if (gitRepo) {
    const hooks = (git(root, ['config', '--get', 'core.hooksPath'], { allowFail: true }) || '').trim();
    if (hooks !== '.githooks') add('warn', 'git.hooks', `core.hooksPath is "${hooks || '(unset)'}", expected .githooks (pre-push runs fmt, clippy, and unit tests)`, 'mise run setup');
    const hook = path.join(root, '.githooks', 'pre-push');
    if (!fs.existsSync(hook)) add('error', 'git.hooks.missing', '.githooks/pre-push is missing');
  }

  // --- VERSION & CHANGELOG
  const version = readText(path.join(root, 'VERSION'));
  if (version !== null && !parseSemver(version)) add('error', 'version.format', `VERSION is not a semantic version: "${version.trim()}"`);
  if (version && parseSemver(version.trim())) {
    const v = version.trim();
    const cargo = readText(path.join(root, 'src', 'Cargo.toml'), '');
    const npm = readText(path.join(root, 'src', 'npm', 'package.json'), '');
    if (!cargo.includes(`version = "${v}"`) || !cargo.includes(`version = "=${v}"`)) {
      add('error', 'version.cargo', `src/Cargo.toml workspace / stackr-core pin does not match VERSION ${v}`, 'node scripts/workspace/version-bump.mjs --write (CI Version job)');
    }
    if (!npm.includes(`"version": "${v}"`)) {
      add('error', 'version.npm', `src/npm/package.json does not match VERSION ${v}`, 'node scripts/workspace/version-bump.mjs --write');
    }
  }
  const clText = readText(path.join(root, 'CHANGELOG.md'));
  if (clText !== null) {
    const cl = parseChangelog(clText);
    if (!/^# Changelog/m.test(clText)) add('warn', 'changelog.title', 'CHANGELOG.md should start with "# Changelog"');
    if (!unreleasedOf(cl)) add('error', 'changelog.unreleased', 'CHANGELOG.md has no "## [Unreleased]" section');
    const releases = cl.releases.filter((r) => r.name.toLowerCase() !== 'unreleased');
    for (const r of releases) {
      if (!parseSemver(r.name)) add('error', 'changelog.version', `CHANGELOG.md heading [${r.name}] is not a semantic version`);
      if (!/^\d{4}-\d{2}-\d{2}$/.test(r.date || '')) add('error', 'changelog.date', `CHANGELOG.md [${r.name}] needs a date: "## [${r.name}] - YYYY-MM-DD"`);
      for (const s of Object.keys(r.sections)) if (!['Added', 'Changed', 'Deprecated', 'Removed', 'Fixed', 'Security'].includes(s)) add('warn', 'changelog.section', `CHANGELOG.md [${r.name}] has non-standard section "### ${s}"`);
    }
    if (version && releases[0] && releases[0].name !== version.trim()) add('warn', 'changelog.latest', `Latest changelog release is ${releases[0].name} but VERSION is ${version.trim()}`);
  }

  // --- version targets
  if (version && parseSemver(version)) {
    for (const t of expandTargets(root, config)) {
      const v = readVersion(path.join(root, t));
      if (v === undefined) continue;
      if (v === null) add('warn', 'version.target', `${t}: no version field found`);
      else if (v !== version.trim()) add('error', 'version.drift', `${t} has version ${v}, VERSION has ${version.trim()}`, 'version-sync.mjs');
    }
  }

  // --- changes & ADRs
  const changesDir = path.join(root, '.agents', 'docs', 'changes');
  if (fs.existsSync(changesDir)) {
    for (const d of fs.readdirSync(changesDir)) {
      if (d === 'archive' || d.startsWith('.')) continue;
      if (!/^\d{4,}-[a-z0-9-]+$/.test(d)) add('warn', 'changes.name', `.agents/docs/changes/${d} should be named <id>-<slug> (e.g. 0042-dark-mode)`);
      else if (!fs.existsSync(path.join(changesDir, d, 'spec.md'))) add('warn', 'changes.spec', `.agents/docs/changes/${d} has no spec.md`);
    }
  }
  const adrDir = path.join(root, '.agents', 'docs', 'adrs');
  if (fs.existsSync(adrDir)) for (const f of fs.readdirSync(adrDir)) if (f.endsWith('.md') && !/^\d{4}-[a-z0-9-]+\.md$/.test(f) && f !== 'README.md') add('warn', 'adr.name', `.agents/docs/adrs/${f} should be named NNNN-slug.md`);

  // --- skills
  const skillsDir = path.join(root, '.agents', 'skills');
  if (fs.existsSync(skillsDir)) {
    const managed = new Set(managedLinks(root));
    for (const name of fs.readdirSync(skillsDir)) {
      if (name.startsWith('.')) continue;
      const p = path.join(skillsDir, name);
      const st = lstat(p);
      if (st.isSymbolicLink()) {
        const target = fs.readlinkSync(p);
        if (!fs.existsSync(p)) add('warn', 'skills.broken', `.agents/skills/${name} is a broken link → ${target}`, 'skills-sync.mjs sync');
        if (path.isAbsolute(target) && !managed.has(name)) add('error', 'skills.unmanaged', `.agents/skills/${name} links outside the repo but is not gitignored; it will break on every other machine`, 'skills-sync.mjs link');
      } else if (st.isDirectory()) {
        const fm = frontmatter(readText(path.join(p, 'SKILL.md'), '')) || {};
        if (fm.metadata?.internal !== true) add('warn', 'skills.internal', `.agents/skills/${name} is a development skill but lacks \`metadata: { internal: true }\`; \`npx skills add\` on this repo would offer it to users`);
      }
    }
    const lock = readJSON(path.join(root, '.agents', 'skills.lock.json'), null);
    const unlinked = activeSources(config, root)
      .filter((src) => !src.path && Array.isArray(src.skills))
      .flatMap((src) => src.skills.filter((n) => !lstat(path.join(skillsDir, n))));
    if (unlinked.length) add('warn', 'skills.unlinked', `${unlinked.length} wanted skill(s) not linked into .agents/skills: ${unlinked.slice(0, 6).join(', ')}${unlinked.length > 6 ? ', …' : ''}`, 'mise run setup (skills-sync.mjs sync)');
    if (!lock && activeSources(config, root).some((s) => !s.path)) add('info', 'skills.lock', 'No .agents/skills.lock.json yet', 'skills-sync.mjs sync');
  }

  const counts = { error: 0, warn: 0, info: 0 };
  for (const f of findings) counts[f.severity]++;
  return { ok: counts.error === 0, counts, findings };
}

export async function cli(argv) {
  const args = parseArgs(argv, { boolean: ['strict'] });
  const root = rootFrom(args);
  const result = doctor(root);
  emit(args, { root, ...result }, (d) => {
    if (!d.findings.length) return `✓ ${root} conforms to the workspace layout.`;
    const icon = { error: '✗', warn: '!', info: '·' };
    return [
      ...d.findings.map((f) => `${icon[f.severity]} [${f.id}] ${f.message}${f.fix ? `\n    fix: ${f.fix}` : ''}`),
      '',
      `${d.counts.error} error(s), ${d.counts.warn} warning(s), ${d.counts.info} note(s)`,
    ].join('\n');
  });
  return result.counts.error || (args.strict && result.counts.warn) ? 1 : 0;
}

if (isMain(import.meta.url)) main(cli);
