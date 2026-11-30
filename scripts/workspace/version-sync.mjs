#!/usr/bin/env node
// version-sync — write VERSION into every package manifest listed in workspace.json → version.targets.
//
//   node version-sync.mjs [--check] [--root <dir>] [--json] [--dry-run]
//
// Supports package.json ("version"), Cargo.toml ([package] or [workspace.package] version),
// pyproject.toml ([project] or [tool.poetry] version). Glob targets support `*` within a segment.

import fs from 'node:fs';
import path from 'node:path';
import { Plan, UserError, emit, expandGlob, isMain, loadConfig, main, parseArgs, parseSemver, readText, rootFrom } from './lib.mjs';

const TOML_SECTIONS = ['package', 'workspace.package', 'project', 'tool.poetry'];

export function expandTargets(root, config) {
  return [...new Set((config.version?.targets || []).flatMap((t) => expandGlob(root, t)))];
}

/** Returns the version string, null if the file has no version field, undefined if unsupported/missing. */
export function readVersion(file) {
  const text = readText(file);
  if (text === null) return undefined;
  const base = path.basename(file);
  if (base === 'package.json') {
    try { const v = JSON.parse(text).version; return typeof v === 'string' ? v : null; } catch { return null; }
  }
  if (base.endsWith('.toml')) return tomlVersion(text).value;
  return undefined;
}

function tomlVersion(text) {
  const lines = text.split('\n');
  let section = '';
  for (let i = 0; i < lines.length; i++) {
    const h = /^\s*\[([^\]]+)\]\s*$/.exec(lines[i]);
    if (h) { section = h[1].trim(); continue; }
    if (!TOML_SECTIONS.includes(section)) continue;
    const m = /^(\s*version\s*=\s*)"([^"]*)"(.*)$/.exec(lines[i]);
    if (m) return { value: m[2], line: i, prefix: m[1], suffix: m[3], lines };
  }
  return { value: null, lines };
}

export function writeVersion(file, version) {
  const text = readText(file);
  const base = path.basename(file);
  if (base === 'package.json') {
    const indent = /^(\s+)"/m.exec(text)?.[1] || '  ';
    const data = JSON.parse(text);
    if (data.version === version) return text;
    data.version = version;
    return JSON.stringify(data, null, indent) + (text.endsWith('\n') ? '\n' : '');
  }
  if (base.endsWith('.toml')) {
    const t = tomlVersion(text);
    if (t.value === null) throw new UserError(`${file}: no version = "…" in [${TOML_SECTIONS.join('] or [')}]`);
    t.lines[t.line] = `${t.prefix}"${version}"${t.suffix}`;
    return t.lines.join('\n');
  }
  throw new UserError(`${file}: unsupported manifest type`);
}

export function versionSync(root, config, { check = false, dryRun = false } = {}) {
  const raw = readText(path.join(root, 'VERSION'));
  if (raw === null) throw new UserError('VERSION file is missing');
  const version = raw.trim();
  if (!parseSemver(version)) throw new UserError(`VERSION is not a semantic version: "${version}"`);
  const plan = new Plan(root, { dryRun: dryRun || check });
  const results = [];
  for (const t of expandTargets(root, config)) {
    const file = path.join(root, t);
    const before = readVersion(file);
    if (before === undefined) { results.push({ file: t, status: 'unsupported' }); continue; }
    if (before === version) { results.push({ file: t, status: 'ok', version }); continue; }
    if (check) { results.push({ file: t, status: 'drift', from: before, to: version }); continue; }
    plan.write(file, writeVersion(file, version), { overwrite: true });
    results.push({ file: t, status: 'updated', from: before, to: version });
  }
  return { version, results, ok: !results.some((r) => r.status === 'drift') };
}

export async function cli(argv) {
  const args = parseArgs(argv);
  const root = rootFrom(args);
  const config = loadConfig(root);
  const r = versionSync(root, config, { check: args.check, dryRun: args['dry-run'] });
  emit(args, r, (d) => [`VERSION ${d.version}`, ...d.results.map((x) => `${x.status.padEnd(11)} ${x.file}${x.from ? ` (${x.from} → ${x.to})` : ''}`), d.results.length ? '' : (config.version.targets.length ? `No target files exist yet (${config.version.targets.join(', ')}).` : 'No version.targets configured.')].join('\n'));
  return r.ok ? 0 : 1;
}

if (isMain(import.meta.url)) main(cli);
