import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackrBin, stackrDir } from '../utils/stackr'
import { parseStackrYml, SETTINGS_DEFAULTS } from '../utils/settingsParse'

const PATH_BLURBS: Record<string, string> = {
  'stackr.yml': 'global CLI settings (jobs, timeouts, shell)',
  'webui.yml': 'reserved — not consumed yet',
  'mcp-server.yml': 'HTTP MCP host/port (edit in MCP card above)',
  'env.sh': 'rewritten by installs — hand-edit only if you know why',
  'state.json': 'install bookkeeping (not for hand-edit)',
  apps: 'recipe markdown',
  'config/apps': 'per-app overrides — edit on Apps',
  services: 'standalone service.yml — Add Service on Services',
  run: 'runtime pids / status (do not hand-edit)',
  cache: 'version check cache',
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

export default defineEventHandler(() => {
  const dir = stackrDir()
  const bin = stackrBin()
  const settingsPath = join(dir, 'stackr.yml')
  let raw: string | null = null
  let effective = { ...SETTINGS_DEFAULTS }
  let unknown: string[] = []
  let skills: string[] = []
  let fromFile = false
  if (existsSync(settingsPath)) {
    try {
      raw = readFileSync(settingsPath, 'utf8')
      const parsed = parseStackrYml(raw)
      effective = parsed.values
      unknown = parsed.unknown
      skills = parsed.skills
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

  return {
    ok: true,
    error: null,
    dir,
    bin,
    settings: {
      path: settingsPath,
      exists: fromFile,
      raw,
      effective,
      skills,
      unknown,
      defaults: SETTINGS_DEFAULTS,
      note: 'CLI never auto-writes stackr.yml. Save below is your intentional edit (same as Save stackr.yml on desktop). Surgical exception: stackr skills add/remove edits only skills:.',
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
      pathInfo(dir, 'logs'),
    ],
  }
})
