/**
 * Allowlisted stackr argv for webui mutate/read routes (POST /api/run + /ws/run).
 */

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
  'host',
  'cache',
  'init',
  'override',
  'adopt',
  'packages',
  'apply',
  'install-package',
])

const SAFE = /^[A-Za-z0-9._@/:+=~,-]+$/
const SAFE_FLAG = /^--[A-Za-z0-9][A-Za-z0-9-]*$/

export function assertArg(a: string) {
  // Empty values are valid after flags like `--apps` (setup with none selected).
  if (a === '' || SAFE_FLAG.test(a) || SAFE.test(a)) return
  throw new Error(`unsafe arg: ${a}`)
}

export function normalizeRunArgs(
  raw: string[],
  dryRun: boolean,
): { args: string[]; mutate: boolean } {
  if (!raw.length || !ROOTS.has(raw[0])) {
    throw new Error('args[0] must be an allowlisted command')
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
      || root === 'init'
      || root === 'override'
      || root === 'adopt'
      || (root === 'host' && args[1] === 'scan')
      || (root === 'cache' && args[1] === 'prune')
      || (root === 'stack' && ['add', 'sync', 'remove'].includes(args[1] || ''))
      || (root === 'core' && args[1] === 'sync')
      || (root === 'app' && ['pin', 'reset'].includes(args[1] || ''))
      || root === 'apply'
      || root === 'install-package'
      || (root === 'packages' && ['add', 'remove'].includes(args[1] || ''))
      || (root === 'skills'
        && ['install', 'sync', 'add', 'remove', 'update'].includes(args[1] || ''))
  const needsYes = mutate && root !== 'check' && root !== 'doctor'
  if (dryRun && mutate && !args.includes('--dry-run')) {
    // app pin/reset: dry-run is text, not always JSON — still pass --dry-run
    args.push('--dry-run')
    if (root !== 'app' && root !== 'skills') args.push('--json')
  }
  if (!dryRun && needsYes && mutate && !args.includes('--yes')) {
    args.push('--yes')
  }
  return { args, mutate }
}
