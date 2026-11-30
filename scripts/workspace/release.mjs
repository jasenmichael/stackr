#!/usr/bin/env node
// release — VERSION is the source of truth; CHANGELOG.md's [Unreleased] decides the bump.
//
//   node release.mjs current                    print VERSION
//   node release.mjs plan [--bump auto]         show what prepare would do (no writes)
//   node release.mjs prepare [--bump auto|major|minor|patch] [--date YYYY-MM-DD] [--dry-run]
//                                               cut [Unreleased] into a dated release, bump VERSION,
//                                               run version-sync, update compare links
//   node release.mjs notes [<version>]          print the changelog body for a release (for GitHub Releases)
//
// Bump rules (auto): any "### Removed" entry or an entry containing **Breaking** → major (minor while 0.x);
// any Added / Changed / Deprecated → minor; only Fixed / Security → patch.

import path from 'node:path';
import {
  Plan, UserError, bumpSemver, emit, entryCount, isMain, loadConfig, main, parseArgs, parseChangelog, parseSemver,
  readText, renderSections, rootFrom, today, unreleasedOf,
} from './lib.mjs';
import { versionSync } from './version-sync.mjs';

export function computeBump(sections, current) {
  const s = parseSemver(current);
  const all = Object.values(sections).flat();
  const breaking = (sections.Removed?.length || 0) > 0 || all.some((e) => /\*\*breaking:?\*\*/i.test(e) || /^BREAKING\b/.test(e));
  if (breaking) return s.major === 0 ? 'minor' : 'major';
  if (['Added', 'Changed', 'Deprecated'].some((k) => sections[k]?.length)) return 'minor';
  return 'patch';
}

function readState(root) {
  const version = readText(path.join(root, 'VERSION'))?.trim();
  if (!version || !parseSemver(version)) throw new UserError('VERSION is missing or not a semantic version');
  const clFile = path.join(root, 'CHANGELOG.md');
  const text = readText(clFile);
  if (text === null) throw new UserError('CHANGELOG.md is missing');
  const cl = parseChangelog(text);
  const un = unreleasedOf(cl);
  if (!un) throw new UserError('CHANGELOG.md has no "## [Unreleased]" section');
  return { version, clFile, text, cl, un };
}

export function planRelease(root, { bump = 'auto' } = {}) {
  const { version, un } = readState(root);
  const count = entryCount(un.sections);
  const kind = bump === 'auto' ? computeBump(un.sections, version) : bump;
  return { current: version, bump: kind, next: count ? bumpSemver(version, kind) : null, entries: count, sections: un.sections };
}

function compareBase(cl, config) {
  const ref = cl.refs.find((r) => /^\[unreleased\]:/i.test(r));
  const m = ref && /^\[unreleased\]:\s*(\S+?)\/compare\//i.exec(ref);
  if (m) return m[1];
  if (config?.project?.repo) return `https://github.com/${config.project.repo}`;
  return null;
}

export function prepare(root, config, { bump = 'auto', date = today(), dryRun = false } = {}) {
  const { version, clFile, cl, un } = readState(root);
  if (!entryCount(un.sections)) throw new UserError('Nothing to release: [Unreleased] has no entries');
  const kind = bump === 'auto' ? computeBump(un.sections, version) : bump;
  const next = bumpSemver(version, kind);
  if (cl.releases.some((r) => r.name === next)) throw new UserError(`CHANGELOG.md already has a [${next}] section`);

  const lines = cl.lines;
  const release = [`## [${next}] - ${date}`, '', ...renderSections(un.sections).replace(/\n$/, '').split('\n'), ''];
  const body = [...lines.slice(0, un.start), '## [Unreleased]', '', ...release, ...lines.slice(un.end, cl.refStart)];
  while (body.length && body.at(-1).trim() === '') body.pop();

  // Compare links (Keep a Changelog style)
  const base = compareBase(cl, config);
  let refs = cl.refs.filter((r) => !/^\[unreleased\]:/i.test(r));
  if (base) {
    const prev = cl.releases.find((r) => r.name.toLowerCase() !== 'unreleased');
    const nextRef = prev ? `[${next}]: ${base}/compare/v${prev.name}...v${next}` : `[${next}]: ${base}/releases/tag/v${next}`;
    refs = [`[unreleased]: ${base}/compare/v${next}...HEAD`, nextRef, ...refs.filter((r) => !r.startsWith(`[${next}]:`))];
  }
  const text = body.join('\n') + '\n' + (refs.length ? '\n' + refs.join('\n') + '\n' : '');

  const plan = new Plan(root, { dryRun });
  plan.write(clFile, text, { overwrite: true });
  plan.write(path.join(root, 'VERSION'), next + '\n', { overwrite: true });
  let synced = null;
  if (!dryRun) synced = versionSync(root, config);
  return { from: version, to: next, bump: kind, date, dryRun, ops: plan.ops, synced: synced?.results || [] };
}

export function notes(root, version) {
  const { cl, version: current } = readState(root);
  const v = version || current;
  const r = cl.releases.find((x) => x.name === v);
  if (!r) throw new UserError(`CHANGELOG.md has no [${v}] section`);
  return renderSections(r.sections).trim();
}

export async function cli(argv) {
  const args = parseArgs(argv);
  const cmd = args._[0] || 'plan';
  const root = rootFrom(args);
  if (cmd === 'current') { emit(args, { version: readState(root).version }, (d) => d.version); return 0; }
  if (cmd === 'notes') { const n = notes(root, args._[1]); emit(args, { notes: n }, (d) => d.notes); return 0; }
  const config = loadConfig(root, { required: false });
  if (cmd === 'plan') {
    const p = planRelease(root, { bump: args.bump || 'auto' });
    emit(args, p, (d) => d.next ? `${d.current} → ${d.next} (${d.bump}, ${d.entries} entr${d.entries === 1 ? 'y' : 'ies'})` : `Nothing to release (VERSION ${d.current}).`);
    return 0;
  }
  if (cmd === 'prepare') {
    const r = prepare(root, config, { bump: args.bump || 'auto', date: args.date || today(), dryRun: args['dry-run'] });
    emit(args, r, (d) => [`${d.dryRun ? '[dry run] ' : ''}Release ${d.from} → ${d.to} (${d.bump}) dated ${d.date}`, ...d.ops.map((o) => `${o.op} ${o.path}`), ...d.synced.map((s) => `${s.status} ${s.file}`), '', `Next: commit "chore(release): v${d.to}" on branch release/v${d.to} and open a PR.`].join('\n'));
    return 0;
  }
  throw new UserError(`Unknown command "${cmd}". Use current, plan, prepare or notes.`);
}

if (isMain(import.meta.url)) main(cli);
