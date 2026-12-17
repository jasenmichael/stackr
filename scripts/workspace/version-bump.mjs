#!/usr/bin/env node
// version-bump — next semver from conventional commits since the last v* tag (CI Version job).
//
//   node version-bump.mjs              print next version or "none"
//   node version-bump.mjs --write      write VERSION, src/Cargo.toml, src/Cargo.lock, src/npm/package.json
//   node version-bump.mjs --json       machine-readable plan
//
// Rules match the old `stackr release` behavior: fix/perf → patch, feat → minor,
// type! or BREAKING CHANGE → major (minor while 0.x). Scans every line of each
// commit message, including GitHub squash bullets (`* feat: …`).

import fs from 'node:fs';
import path from 'node:path';
import {
  UserError, bumpSemver, emit, git, isMain, main, parseArgs, parseSemver, readText, rootFrom,
} from './lib.mjs';

/** -1 / 0 / 1 like strcmp. Pre-release sorts below the same core. */
export function cmpSemver(a, b) {
  const left = parseSemver(a);
  const right = parseSemver(b);
  if (!left || !right) throw new UserError(`Not a semantic version: "${!left ? a : b}"`);
  for (const key of ['major', 'minor', 'patch']) {
    if (left[key] !== right[key]) return left[key] < right[key] ? -1 : 1;
  }
  if (left.pre === right.pre) return 0;
  if (!left.pre) return 1;
  if (!right.pre) return -1;
  return left.pre < right.pre ? -1 : left.pre > right.pre ? 1 : 0;
}

/** True when CHANGELOG has a dated Keep-a-Changelog heading for this version. */
export function changelogHasRelease(text, version) {
  const escaped = String(version).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp(`^## \\[${escaped}\\](?:\\s+-\\s+\\S+)?`, 'm').test(String(text ?? ''));
}

/**
 * Prefer a prepared VERSION (from `release.mjs prepare --bump major`) when it is
 * ahead of both the last tag and the conventional-commit auto bump. That is how
 * 0.x → 1.0.0 ships: auto bump stays minor while major is 0.
 */
export function preferPreparedVersion(tagVersion, autoNext, prepared, changelogText) {
  if (!prepared || prepared === tagVersion) return autoNext;
  if (!parseSemver(prepared) || cmpSemver(prepared, tagVersion) <= 0) return autoNext;
  if (!changelogHasRelease(changelogText, prepared)) return autoNext;
  if (!autoNext || cmpSemver(prepared, autoNext) > 0) return prepared;
  return autoNext;
}

const LOCK_NAMES = [
  'stackr-cli',
  'stackr-core',
  'stackr-gui',
  'stackr-mcp',
  'stackr-mcp-server',
  'stackr-services',
];

const BUMP_RANK = { none: 0, patch: 1, minor: 2, major: 3 };

export function stripListMarker(line) {
  const t = line.trim();
  if (t.startsWith('*') || t.startsWith('-')) return t.slice(1).trimStart();
  return t;
}

export function subjectBump(subject) {
  const line = stripListMarker(subject);
  const idx = line.indexOf(': ');
  if (idx <= 0) return 'none';
  let head = line.slice(0, idx);
  const breaking = head.endsWith('!');
  if (breaking) head = head.slice(0, -1);
  let typeName = head;
  const paren = head.indexOf('(');
  if (paren !== -1) {
    if (!head.endsWith(')') || head.endsWith('()')) return 'none';
    typeName = head.slice(0, paren);
  }
  if (!typeName || !/^[a-z]+$/.test(typeName)) return 'none';
  if (breaking) return 'major';
  if (typeName === 'feat') return 'minor';
  if (typeName === 'fix' || typeName === 'perf') return 'patch';
  return 'none';
}

export function isBreakingFooter(line) {
  const t = line.trim();
  return t.startsWith('BREAKING CHANGE:') || t.startsWith('BREAKING-CHANGE:');
}

/** Highest bump asked for by one commit message (subject + body lines). */
export function commitBump(message) {
  let bump = 'none';
  for (const line of String(message).split('\n')) {
    if (isBreakingFooter(line)) {
      bump = 'major';
      continue;
    }
    const b = subjectBump(line);
    if (BUMP_RANK[b] > BUMP_RANK[bump]) bump = b;
  }
  return bump;
}

export function splitCommits(log) {
  return String(log)
    .split('\u{1e}')
    .map((m) => m.trim())
    .filter(Boolean);
}

export function nextVersion(current, messages) {
  let bump = 'none';
  for (const m of messages) {
    const b = commitBump(m);
    if (BUMP_RANK[b] > BUMP_RANK[bump]) bump = b;
  }
  if (bump === 'none') return null;
  const s = parseSemver(current);
  if (!s) throw new UserError(`released version '${current}' is not semver`);
  if (s.major === 0 && bump === 'major') bump = 'minor';
  return bumpSemver(current, bump);
}

export function versionFileValue(text) {
  const values = String(text)
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l && !l.startsWith('#'));
  if (values.length !== 1) {
    throw new UserError('VERSION must have exactly one line that is not a comment');
  }
  if (!parseSemver(values[0])) throw new UserError(`VERSION '${values[0]}' is not semver`);
  return values[0];
}

export function rewriteVersionFile(text, newVersion) {
  const old = versionFileValue(text);
  return String(text)
    .split(/(?<=\n)/)
    .map((line) => {
      const nl = line.endsWith('\n');
      const raw = nl ? line.slice(0, -1) : line;
      const out = raw.trim() === old ? newVersion : raw;
      return nl ? `${out}\n` : out;
    })
    .join('');
}

function versionValue(trimmed) {
  const m = /^version = "([^"]*)"/.exec(trimmed);
  return m ? m[1] : null;
}

function assignVersion(line, newVersion) {
  const indent = line.match(/^\s*/)[0];
  return `${indent}version = "${newVersion}"`;
}

function replaceInlineVersion(line, newVersion) {
  const key = 'version = "';
  const start = line.indexOf(key);
  if (start < 0) throw new UserError('stackr-core dependency has no version');
  const valueAt = start + key.length;
  const end = line.indexOf('"', valueAt);
  if (end < 0) throw new UserError('stackr-core dependency version is not quoted');
  // Value is typically "=X.Y.Z" (exact pin). Keep the leading '='.
  return `${line.slice(0, valueAt)}=${newVersion}${line.slice(end)}`;
}

export function rewriteWorkspaceVersion(toml, newVersion) {
  let inPackage = false;
  let sawPackage = false;
  let sawDep = false;
  const out = [];
  for (const line of String(toml).split(/(?<=\n)/)) {
    const nl = line.endsWith('\n');
    const raw = nl ? line.slice(0, -1) : line;
    const trimmed = raw.trim();
    if (trimmed.startsWith('[')) inPackage = trimmed === '[workspace.package]';
    let updated = raw;
    if (inPackage && versionValue(trimmed) != null) {
      sawPackage = true;
      updated = assignVersion(raw, newVersion);
    } else if (trimmed.includes('path = "stackr-core"') || trimmed.includes('path = "src/stackr-core"')) {
      sawDep = true;
      updated = replaceInlineVersion(raw, newVersion);
    }
    out.push(nl ? `${updated}\n` : updated);
  }
  if (!sawPackage || !sawDep) {
    throw new UserError('Cargo.toml is missing the workspace version or the stackr-core dependency');
  }
  return out.join('');
}

export function rewritePackageVersion(json, newVersion) {
  const key = '"version": "';
  const start = json.indexOf(key);
  if (start < 0) throw new UserError('package.json has no "version" field');
  const valueAt = start + key.length;
  const end = json.indexOf('"', valueAt);
  if (end < 0) throw new UserError('package.json version is not quoted');
  return `${json.slice(0, valueAt)}${newVersion}${json.slice(end)}`;
}

export function rewriteLockVersions(lock, newVersion) {
  const saw = Object.fromEntries(LOCK_NAMES.map((n) => [n, false]));
  const lines = String(lock).split(/(?<=\n)/);
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const nl = line.endsWith('\n');
    const raw = nl ? line.slice(0, -1) : line;
    const name = LOCK_NAMES.find((n) => raw === `name = "${n}"`);
    if (name) {
      const next = lines[i + 1];
      if (!next) throw new UserError(`Cargo.lock package ${name} has no version`);
      const nextNl = next.endsWith('\n');
      const verRaw = nextNl ? next.slice(0, -1) : next;
      if (versionValue(verRaw.trim()) == null) {
        throw new UserError(`Cargo.lock package ${name} has no version`);
      }
      saw[name] = true;
      out.push(nl ? `${raw}\n` : raw);
      out.push(nextNl ? `${assignVersion(verRaw, newVersion)}\n` : assignVersion(verRaw, newVersion));
      i += 1;
      continue;
    }
    out.push(line);
  }
  const missing = LOCK_NAMES.find((n) => !saw[n]);
  if (missing) throw new UserError(`Cargo.lock is missing package ${missing}`);
  return out.join('');
}

export function planFromGit(root) {
  const tag = git(root, ['describe', '--tags', '--abbrev=0', '--match', 'v[0-9]*']);
  const tagVersion = tag.startsWith('v') ? tag.slice(1) : null;
  if (!tagVersion || !parseSemver(tagVersion)) {
    throw new UserError(`release tag '${tag}' does not start with v + semver`);
  }
  const log = git(root, ['log', `${tag}..HEAD`, '--pretty=format:%x1e%B'], { allowFail: true }) || '';
  const messages = splitCommits(log);
  const autoNext = nextVersion(tagVersion, messages);
  let prepared = null;
  try {
    prepared = versionFileValue(readText(path.join(root, 'VERSION'), '') || '');
  } catch {
    prepared = null;
  }
  const changelogText = readText(path.join(root, 'CHANGELOG.md'), '') || '';
  const next = preferPreparedVersion(tagVersion, autoNext, prepared, changelogText);
  return {
    tag,
    current: tagVersion,
    next,
    autoNext,
    prepared,
    messages: messages.length,
  };
}

export function writeVersionFiles(root, next) {
  const versionPath = path.join(root, 'VERSION');
  const cargoPath = path.join(root, 'src/Cargo.toml');
  const lockPath = path.join(root, 'src/Cargo.lock');
  const npmPath = path.join(root, 'src/npm/package.json');
  fs.writeFileSync(versionPath, rewriteVersionFile(readText(versionPath, ''), next));
  fs.writeFileSync(cargoPath, rewriteWorkspaceVersion(readText(cargoPath, ''), next));
  fs.writeFileSync(lockPath, rewriteLockVersions(readText(lockPath, ''), next));
  fs.writeFileSync(npmPath, rewritePackageVersion(readText(npmPath, ''), next));
}

export async function cli(argv) {
  const args = parseArgs(argv, { boolean: ['write'] });
  const root = rootFrom(args);
  const plan = planFromGit(root);
  if (args.write) {
    if (!plan.next) {
      emit(args, { ...plan, written: false }, () => 'none');
      return 0;
    }
    writeVersionFiles(root, plan.next);
    emit(args, { ...plan, written: true }, () => plan.next);
    return 0;
  }
  emit(args, plan, () => plan.next || 'none');
  return 0;
}

if (isMain(import.meta.url)) main(cli);
