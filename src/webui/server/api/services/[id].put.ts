import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackrDir } from '../../utils/stackr'

function yamlScalar(s: string): string {
  if (/^[\w./~@$+:-]+$/.test(s)) return s
  return JSON.stringify(s)
}

/** Create or replace `$STACKR_DIR/services/<id>/service.yml`. */
export default defineEventHandler(async (event) => {
  const id = getRouterParam(event, 'id')
  if (!id || !/^[a-z0-9][a-z0-9_-]*$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid service id' })
  }
  const body = await readBody<{
    name?: string
    start?: string
    cwd?: string
    port?: number | null
    raw?: string
  }>(event).catch(() => ({}))

  let yaml: string
  if (typeof body.raw === 'string' && body.raw.trim()) {
    yaml = body.raw.endsWith('\n') ? body.raw : `${body.raw}\n`
  }
  else {
    const start = String(body.start || '').trim()
    if (!start) {
      throw createError({ statusCode: 400, statusMessage: 'start command required' })
    }
    const lines: string[] = []
    if (body.name?.trim()) lines.push(`name: ${yamlScalar(body.name.trim())}`)
    lines.push(`start: ${yamlScalar(start)}`)
    if (body.cwd?.trim()) lines.push(`cwd: ${yamlScalar(body.cwd.trim())}`)
    if (body.port != null && Number.isFinite(Number(body.port))) {
      lines.push(`port: ${Number(body.port)}`)
    }
    yaml = `${lines.join('\n')}\n`
  }

  const dir = join(stackrDir(), 'services', id)
  mkdirSync(dir, { recursive: true })
  const path = join(dir, 'service.yml')
  writeFileSync(path, yaml, 'utf8')
  return { ok: true, id, path, raw: yaml }
})
