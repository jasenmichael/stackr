#!/usr/bin/env node
// change — specs, plans, tasks, ADRs and backlog under .agents/docs/.
//
//   node change.mjs new <slug> --issue <n> [--title "…"] [--type feat|fix|chore|docs|refactor|perf]
//   node change.mjs new <slug> --local [--title "…"]      no GitHub issue (id = next free number)
//   node change.mjs list [--all]                          in-flight changes (with --all, archived too)
//   node change.mjs show <id>                             spec/plan paths, branch, task progress
//   node change.mjs tasks <id> [--open]                   parsed plan tasks (tags, skills, review)
//   node change.mjs tick <id> <T#> [--undo] [--dry-run]   check (or uncheck) a task in plan.md
//   node change.mjs archive <id> [--dry-run]              move a shipped change to changes/archive/
//   node change.mjs adr "<title>" [--status Proposed]     create the next ADR
//
// <id> may be 42, 0042, 0042-dark-mode or dark-mode. Templates come from .agents/docs/templates/
// (project-owned, editable), falling back to the templates shipped with this script.

import fs from 'node:fs';
import path from 'node:path';
import {
  Plan, UserError, emit, git, isGitRepo, isMain, main, pad, parseArgs, parsePlan, readText, render, rootFrom,
  scriptDir, setTaskDone, slugify, today,
} from './lib.mjs';

const HERE = scriptDir(import.meta.url);
const TYPES = ['feat', 'fix', 'chore', 'docs', 'refactor', 'perf', 'test', 'build', 'ci'];

const docsDir = (root) => path.join(root, '.agents', 'docs');
const changesDir = (root) => path.join(docsDir(root), 'changes');

function template(root, name) {
  const shipped = ['..', '.'].flatMap((up) => [path.join(HERE, up, 'templates'), path.join(HERE, up, 'templates', 'project', 'dot-agents', 'docs', 'templates')]);
  for (const dir of [path.join(docsDir(root), 'templates'), ...shipped]) {
    const t = readText(path.join(dir, name));
    if (t !== null) return t;
  }
  throw new UserError(`Template ${name} not found in .agents/docs/templates/`);
}

export function listChanges(root, { all = false } = {}) {
  const out = [];
  const scan = (dir, archived) => {
    if (!fs.existsSync(dir)) return;
    for (const d of fs.readdirSync(dir).sort()) {
      const m = /^(\d{4,})-([a-z0-9-]+)$/.exec(d);
      if (!m) continue;
      const full = path.join(dir, d);
      const spec = readText(path.join(full, 'spec.md'));
      const planText = readText(path.join(full, 'plan.md'));
      const tasks = parsePlan(planText);
      const title = (/^#\s+(.+)$/m.exec(spec || planText || '')?.[1] || m[2]).replace(/^(Spec|Plan):\s*/i, '');
      const done = tasks.filter((t) => t.done).length;
      const branch = /^[-*\s]*Branch:\s*`?([^`\s]+)`?/mi.exec(spec || '')?.[1] || /Branch:\s*`?([^`\s·]+)`?/i.exec(planText || '')?.[1] || null;
      const issue = Number(/Issue:\s*#(\d+)/i.exec(spec || planText || '')?.[1]) || null;
      const state = archived ? 'shipped' : !planText ? 'specified' : done === 0 ? 'planned' : done < tasks.length ? 'in-progress' : 'built';
      out.push({ id: m[1], slug: m[2], dir: path.relative(root, full), title, state, archived, branch, issue, tasks: { done, total: tasks.length } });
    }
  };
  scan(changesDir(root), false);
  if (all) scan(path.join(changesDir(root), 'archive'), true);
  return out;
}

export function resolveChange(root, ref, { archived = false } = {}) {
  const r = String(ref ?? '').trim();
  if (!r) throw new UserError('Missing change id');
  const changes = listChanges(root, { all: archived });
  const hit = changes.find((c) => c.id === r || c.id === pad(r) || `${c.id}-${c.slug}` === r || c.slug === r || Number(c.id) === Number(r));
  if (!hit) throw new UserError(`No change matches "${r}". Run: change.mjs list`);
  return hit;
}

function nextId(root) {
  const ids = listChanges(root, { all: true }).map((c) => Number(c.id));
  return pad(Math.max(0, ...ids) + 1);
}

export function newChange(root, slugArg, { issue, local, title, type = 'feat', dryRun = false } = {}) {
  const slug = slugify(slugArg || title || '');
  if (!slug) throw new UserError('Give a slug: change.mjs new <slug> --issue <n>');
  if (!TYPES.includes(type)) throw new UserError(`--type must be one of ${TYPES.join(', ')}`);
  if (!issue && !local) throw new UserError('Pass --issue <n> (preferred: ids match GitHub issues) or --local');
  const id = issue ? pad(Number(String(issue).replace(/^#/, ''))) : nextId(root);
  if (listChanges(root, { all: true }).some((c) => c.id === id)) throw new UserError(`A change with id ${id} already exists`);
  const dir = path.join(changesDir(root), `${id}-${slug}`);
  const vars = {
    id, slug, issue: issue ? `#${Number(String(issue).replace(/^#/, ''))}` : '—', type, date: today(),
    title: title || slug.replace(/-/g, ' ').replace(/^./, (c) => c.toUpperCase()),
    branch: `${type}/${id}-${slug}`,
  };
  const plan = new Plan(root, { dryRun });
  plan.write(path.join(dir, 'spec.md'), render(template(root, 'spec.md'), vars));
  plan.write(path.join(dir, 'plan.md'), render(template(root, 'plan.md'), vars));
  return { ...vars, dir: path.relative(root, dir), ops: plan.ops };
}

export function newAdr(root, title, { status = 'Proposed', dryRun = false } = {}) {
  if (!title) throw new UserError('Give a title: change.mjs adr "Use PostgreSQL"');
  const dir = path.join(docsDir(root), 'adrs');
  const nums = fs.existsSync(dir) ? fs.readdirSync(dir).map((f) => Number(/^(\d{4})-/.exec(f)?.[1])).filter(Boolean) : [];
  const num = pad(Math.max(0, ...nums) + 1);
  const file = path.join(dir, `${num}-${slugify(title)}.md`);
  const plan = new Plan(root, { dryRun });
  plan.write(file, render(template(root, 'adr.md'), { number: num, title, status, date: today() }));
  return { number: num, file: path.relative(root, file), ops: plan.ops };
}

export function tick(root, ref, taskId, { undo = false, dryRun = false } = {}) {
  const c = resolveChange(root, ref);
  const file = path.join(root, c.dir, 'plan.md');
  const text = readText(file);
  if (text === null) throw new UserError(`${c.dir} has no plan.md`);
  const next = setTaskDone(text, String(taskId).toUpperCase(), !undo);
  const plan = new Plan(root, { dryRun });
  plan.write(file, next, { overwrite: true });
  const tasks = parsePlan(next);
  return { change: `${c.id}-${c.slug}`, task: String(taskId).toUpperCase(), done: !undo, dryRun, ops: plan.ops, progress: { done: tasks.filter((t) => t.done).length, total: tasks.length } };
}

export function archive(root, ref, { dryRun = false } = {}) {
  const c = resolveChange(root, ref);
  const from = path.join(root, c.dir);
  const to = path.join(changesDir(root), 'archive', path.basename(c.dir));
  if (fs.existsSync(to)) throw new UserError(`${path.relative(root, to)} already exists`);
  const tracked = isGitRepo(root) && git(root, ['ls-files', '--error-unmatch', c.dir], { allowFail: true }) !== null;
  if (!dryRun) {
    fs.mkdirSync(path.dirname(to), { recursive: true });
    if (tracked) git(root, ['mv', c.dir, path.relative(root, to)]);
    else fs.renameSync(from, to);
  }
  return { from: c.dir, to: path.relative(root, to), git: tracked, dryRun };
}

export async function cli(argv) {
  const args = parseArgs(argv, { boolean: ['all', 'open'] });
  const [cmd = 'list', a1, a2] = args._;
  const root = rootFrom(args);
  switch (cmd) {
    case 'new': {
      const r = newChange(root, a1, { issue: args.issue, local: args.local, title: args.title, type: args.type, dryRun: args['dry-run'] });
      emit(args, r, (d) => `Created ${d.dir}/{spec,plan}.md\nBranch: ${d.branch}\nNext: fill spec.md (spec-driven-development), then plan.md (planning-and-task-breakdown).`);
      return 0;
    }
    case 'list': {
      const r = listChanges(root, { all: args.all });
      emit(args, { changes: r }, (d) => d.changes.length ? d.changes.map((c) => `${c.id}  ${c.state.padEnd(11)} ${String(c.tasks.done).padStart(2)}/${String(c.tasks.total).padEnd(2)} ${c.title}`).join('\n') : 'No changes in flight.');
      return 0;
    }
    case 'show': {
      const c = resolveChange(root, a1, { archived: true });
      emit(args, c, (d) => `${d.id}-${d.slug}: ${d.title}\nstate: ${d.state} · tasks ${d.tasks.done}/${d.tasks.total}\nspec: ${d.dir}/spec.md\nplan: ${d.dir}/plan.md\nbranch: ${d.branch || '—'}`);
      return 0;
    }
    case 'tasks': {
      const c = resolveChange(root, a1, { archived: true });
      let tasks = parsePlan(readText(path.join(root, c.dir, 'plan.md'), ''));
      if (args.open) tasks = tasks.filter((t) => !t.done);
      emit(args, { change: `${c.id}-${c.slug}`, tasks }, (d) => d.tasks.map((t) => `${t.done ? '[x]' : '[ ]'} ${t.id} ${t.tags.map((g) => `[${g}] `).join('')}${t.title}${t.skills.length ? `\n      skills: ${t.skills.join(', ')}` : ''}${t.review.length ? `\n      review: ${t.review.join(', ')}` : ''}`).join('\n') || 'No tasks.');
      return 0;
    }
    case 'tick': {
      if (!a2) throw new UserError('Usage: change.mjs tick <id> <T#>');
      const r = tick(root, a1, a2, { undo: args.undo, dryRun: args['dry-run'] });
      emit(args, r, (d) => `${d.dryRun ? '[dry run] ' : ''}${d.task} ${d.done ? 'done' : 'reopened'} · ${d.progress.done}/${d.progress.total} in ${d.change}`);
      return 0;
    }
    case 'archive': {
      const r = archive(root, a1, { dryRun: args['dry-run'] });
      emit(args, r, (d) => `${d.dryRun ? '[dry run] Would move' : 'Moved'} ${d.from} → ${d.to}${d.git ? ' (git mv)' : ''}`);
      return 0;
    }
    case 'adr': {
      const r = newAdr(root, a1, { status: args.status, dryRun: args['dry-run'] });
      emit(args, r, (d) => `Created ${d.file}`);
      return 0;
    }
    default:
      throw new UserError(`Unknown command "${cmd}". Use new, list, show, tasks, tick, archive or adr.`);
  }
}

if (isMain(import.meta.url)) main(cli);
