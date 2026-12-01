import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackrBin, stackrDir } from '../utils/stackr'
import { parseStackrYml, SETTINGS_DEFAULTS } from '../utils/settingsParse'

function pathInfo(root: string, rel: string) {
  const path = join(root, rel)
  return { rel, path, exists: existsSync(path) }
}

export default defineEventHandler(() => {
  const dir = stackrDir()
  const bin = stackrBin()
  const settingsPath = join(dir, 'stackr.yml')
  let raw: string | null = null
  let effective = { ...SETTINGS_DEFAULTS }
  let unknown: string[] = []
  let fromFile = false
  if (existsSync(settingsPath)) {
    try {
      raw = readFileSync(settingsPath, 'utf8')
      const parsed = parseStackrYml(raw)
      effective = parsed.values
      unknown = parsed.unknown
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
      unknown,
      defaults: SETTINGS_DEFAULTS,
      note: 'stackr never writes stackr.yml — edit the file yourself.',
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
