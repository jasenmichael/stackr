import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { stackrDir } from '../../../utils/stackr'
import { parseUserConfigText, userConfigToYaml, type UserConfigBody } from '../../../utils/settingsParse'

export default defineEventHandler(async (event) => {
  const id = getRouterParam(event, 'id')
  if (!id || !/^[a-z0-9][a-z0-9-]*$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid app id' })
  }
  const body = await readBody<{
    cwd?: string | null
    service_env?: Record<string, string>
    services?: UserConfigBody['services']
    raw?: string
  }>(event).catch(() => ({} as Record<string, never>))

  let yaml: string
  if (typeof body.raw === 'string') {
    // Round-trip through parser so unknown keys are dropped / shape stays allowlisted.
    const parsed = parseUserConfigText(body.raw)
    yaml = userConfigToYaml(parsed)
  }
  else {
    yaml = userConfigToYaml({
      cwd: body.cwd,
      service_env: body.service_env,
      services: body.services,
    })
  }

  const path = join(stackrDir(), 'config', 'apps', `${id}.yml`)
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, yaml, 'utf8')
  return {
    ok: true,
    path,
    raw: yaml,
    parsed: parseUserConfigText(yaml),
  }
})
