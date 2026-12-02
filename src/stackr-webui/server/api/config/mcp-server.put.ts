import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackrDir } from '../../utils/stackr'

export default defineEventHandler(async (event) => {
  const body = await readBody<{ host?: string; port?: number; raw?: string }>(event).catch(() => ({}))
  let host = String(body.host || '127.0.0.1').trim()
  let port = Number(body.port || 3921)
  if (typeof body.raw === 'string' && body.raw.trim()) {
    host = body.raw.match(/^host:\s*(.+)$/m)?.[1]?.trim() || host
    const p = body.raw.match(/^port:\s*(\d+)/m)?.[1]
    if (p) port = Number(p)
  }
  if (!['127.0.0.1', 'localhost', '::1'].includes(host)) {
    throw createError({ statusCode: 400, statusMessage: 'host must be loopback' })
  }
  if (!Number.isFinite(port) || port < 1 || port > 65535) {
    throw createError({ statusCode: 400, statusMessage: 'invalid port' })
  }
  const yaml = `host: ${host}\nport: ${port}\n`
  const path = join(stackrDir(), 'mcp-server.yml')
  writeFileSync(path, yaml, 'utf8')
  return { ok: true, path, config: { host, port }, raw: yaml }
})
