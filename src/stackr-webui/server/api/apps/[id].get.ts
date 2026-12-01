import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { extractJson, stackr, stackrDir } from '../../utils/stackr'
import { parseUserConfigText } from '../../utils/settingsParse'

export default defineEventHandler(async (event) => {
  const id = getRouterParam(event, 'id')
  if (!id || !/^[a-z0-9][a-z0-9-]*$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid app id' })
  }
  const dir = stackrDir()
  const userPath = join(dir, 'config', 'apps', `${id}.yml`)
  const recipePath = join(dir, 'apps', id, `${id}.md`)

  const [infoR, pathR] = await Promise.all([
    stackr(['info', id, '--json'], { timeoutMs: 60_000 }),
    stackr(['app', 'path', id], { timeoutMs: 30_000 }),
  ])

  let info: Record<string, unknown> | null = null
  let infoError: string | null = null
  if (infoR.ok) {
    try {
      info = JSON.parse(extractJson(infoR.stdout))
    }
    catch (e) {
      infoError = e instanceof Error ? e.message : String(e)
    }
  }
  else {
    infoError = infoR.stderr || 'info failed'
  }

  let userRaw = ''
  if (existsSync(userPath)) {
    try {
      userRaw = readFileSync(userPath, 'utf8')
    }
    catch {
      userRaw = ''
    }
  }

  return {
    ok: !infoError || info != null,
    id,
    bin: infoR.bin,
    path: pathR.ok ? pathR.stdout.trim() : (existsSync(recipePath) ? recipePath : null),
    recipeExists: existsSync(recipePath),
    info,
    infoError,
    userConfig: {
      path: userPath,
      exists: existsSync(userPath),
      raw: userRaw,
      parsed: parseUserConfigText(userRaw),
      note: 'Overrides only (cwd, service_env, per-service port/url). Recipe md stays source of truth.',
    },
  }
})
