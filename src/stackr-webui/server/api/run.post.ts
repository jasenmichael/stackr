import { stackr } from '../utils/stackr'

const ROOTS = new Set([
  'enable',
  'disable',
  'install',
  'uninstall',
  'update',
  'check',
  'setup',
  'stack',
  'core',
  'app',
  'doctor',
  'skills',
])

const SAFE = /^[A-Za-z0-9._@/:+=~,-]+$/
const SAFE_FLAG = /^--[A-Za-z0-9][A-Za-z0-9-]*$/

function assertArg(a: string) {
  // Empty values are valid after flags like `--apps` (setup with none selected).
  if (a === '' || SAFE_FLAG.test(a) || SAFE.test(a)) return
  throw createError({ statusCode: 400, statusMessage: `unsafe arg: ${a}` })
}

function normalizeArgs(raw: string[], dryRun: boolean): string[] {
  if (!raw.length || !ROOTS.has(raw[0])) {
    throw createError({ statusCode: 400, statusMessage: 'args[0] must be an allowlisted command' })
  }
  for (const a of raw) assertArg(a)
  const args = [...raw]
  const root = args[0]
  // stack list / doctor report are read-only elsewhere; mutate paths need --yes
  const mutate
    = root === 'enable'
      || root === 'disable'
      || root === 'install'
      || root === 'uninstall'
      || root === 'update'
      || root === 'setup'
      || (root === 'stack' && ['add', 'sync', 'remove'].includes(args[1] || ''))
      || (root === 'core' && args[1] === 'sync')
      || (root === 'app' && ['pin', 'reset'].includes(args[1] || ''))
      || (root === 'skills' && args[1] === 'install')
  const needsYes = mutate && root !== 'check' && root !== 'doctor'
  if (dryRun && mutate && !args.includes('--dry-run')) {
    // app pin/reset: dry-run is text, not always JSON — still pass --dry-run
    args.push('--dry-run')
    if (root !== 'app' && root !== 'skills') args.push('--json')
  }
  if (!dryRun && needsYes && mutate && !args.includes('--yes')) {
    args.push('--yes')
  }
  return args
}

/**
 * Run an allowlisted `stackr` argv.
 * Body: `{ "args": ["install","jq"], "dryRun"?: true }`
 * Doctor fixes and stack/setup use the same endpoint.
 */
export default defineEventHandler(async (event) => {
  const body = await readBody<{
    args?: string[]
    cmd?: string
    id?: string
    extra?: string[]
    dryRun?: boolean
  }>(event).catch(() => ({}))

  let raw: string[] = []
  if (Array.isArray(body?.args) && body!.args!.length) {
    raw = body!.args!.map(String)
  }
  else if (body?.cmd) {
    // Back-compat with earlier apps page shape
    raw = [body.cmd]
    if (body.id) raw.push(body.id)
    if (Array.isArray(body.extra)) raw.push(...body.extra.map(String))
  }
  else {
    throw createError({ statusCode: 400, statusMessage: 'args required' })
  }

  const dryRun = body?.dryRun === true
  const args = normalizeArgs(raw, dryRun)
  const r = await stackr(args, { timeoutMs: dryRun ? 120_000 : 600_000 })
  if (!r.ok) {
    throw createError({
      statusCode: 500,
      statusMessage: r.stderr || r.stdout || 'stackr failed',
    })
  }
  return {
    ok: true,
    args,
    dryRun,
    output: (r.stdout || r.stderr).trim(),
    bin: r.bin,
  }
})
