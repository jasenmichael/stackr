import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { extractJson, stackr, stackrBin, stackrDir } from '../utils/stackr'
import { parseStackrYml, SETTINGS_DEFAULTS } from '../utils/settingsParse'

const PATH_BLURBS: Record<string, string> = {
  'stackr.yml': 'global CLI settings (jobs, timeouts, shell, providers, packages, skills)',
  'webui.yml': 'reserved — not consumed yet',
  'mcp-server.yml': 'HTTP MCP host/port (edit in MCP card above)',
  'env.sh': 'rewritten by installs — hand-edit only if you know why',
  'state.json': 'install bookkeeping (not for hand-edit)',
  apps: 'recipe markdown',
  'config/apps': 'per-app overrides — edit on Apps',
  services: 'standalone service.yml — Add Service on Services',
  run: 'runtime pids / status (do not hand-edit)',
  cache: 'host profile + version check cache',
  'cache/host.json': 'host scan profile (0600)',
  logs: 'command logs',
}

function pathInfo(root: string, rel: string) {
  const path = join(root, rel)
  return {
    rel,
    path,
    exists: existsSync(path),
    blurb: PATH_BLURBS[rel] || '',
    kind: rel.includes('.') ? 'file' : 'dir',
  }
}

function readHostProfile(dir: string): Record<string, unknown> | null {
  const path = join(dir, 'cache', 'host.json')
  if (!existsSync(path)) return null
  try {
    return JSON.parse(readFileSync(path, 'utf8')) as Record<string, unknown>
  }
  catch {
    return null
  }
}

async function cacheStatus(): Promise<Record<string, unknown> | null> {
  try {
    const r = await stackr(['cache', 'status', '--json'], { timeoutMs: 30_000 })
    if (!r.ok) return null
    return JSON.parse(extractJson(r.stdout)) as Record<string, unknown>
  }
  catch {
    return null
  }
}

export default defineEventHandler(async () => {
  const dir = stackrDir()
  const bin = stackrBin()
  const settingsPath = join(dir, 'stackr.yml')
  let raw: string | null = null
  let effective = { ...SETTINGS_DEFAULTS }
  let unknown: string[] = []
  let skills: string[] = []
  let packages: string[] = []
  let providers = parseStackrYml('').providers
  let fromFile = false
  if (existsSync(settingsPath)) {
    try {
      raw = readFileSync(settingsPath, 'utf8')
      const parsed = parseStackrYml(raw)
      effective = parsed.values
      unknown = parsed.unknown
      skills = parsed.skills
      packages = parsed.packages
      providers = parsed.providers
      fromFile = true
    }
    catch (e) {
      return {
        ok: false,
        error: e instanceof Error ? e.message : String(e),
        dir,
        bin,
      }
    }
  }

  const host = readHostProfile(dir)
  const cache = await cacheStatus()

  return {
    ok: true,
    error: null,
    dir,
    bin,
    host,
    cache,
    settings: {
      path: settingsPath,
      exists: fromFile,
      raw,
      effective,
      skills,
      packages,
      providers,
      unknown,
      defaults: SETTINGS_DEFAULTS,
      note: 'The CLI edits stackr.yml only surgically: skills: and packages: entries, providers.prefer, and the providers: block from stackr init. Save below is your intentional full-file edit (same as Save stackr.yml on desktop).',
    },
    paths: [
      pathInfo(dir, 'stackr.yml'),
      pathInfo(dir, 'webui.yml'),
      pathInfo(dir, 'mcp-server.yml'),
      pathInfo(dir, 'env.sh'),
      pathInfo(dir, 'state.json'),
      pathInfo(dir, 'apps'),
      pathInfo(dir, 'config/apps'),
      pathInfo(dir, 'services'),
      pathInfo(dir, 'run'),
      pathInfo(dir, 'cache'),
      pathInfo(dir, 'cache/host.json'),
      pathInfo(dir, 'logs'),
    ],
  }
})
