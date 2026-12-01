import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackrDir } from '../../utils/stackr'

const DEFAULTS = { host: '127.0.0.1', port: 3921 }

function parseYml(text: string) {
  const host = text.match(/^host:\s*(.+)$/m)?.[1]?.trim() || DEFAULTS.host
  const portRaw = text.match(/^port:\s*(\d+)/m)?.[1]
  const port = portRaw ? Number(portRaw) : DEFAULTS.port
  return { host, port }
}

export default defineEventHandler(() => {
  const dir = stackrDir()
  const path = join(dir, 'mcp-server.yml')
  let raw = ''
  let cfg = { ...DEFAULTS }
  const exists = existsSync(path)
  if (exists) {
    raw = readFileSync(path, 'utf8')
    cfg = parseYml(raw)
  }
  return {
    ok: true,
    path,
    exists,
    raw,
    config: cfg,
    defaults: DEFAULTS,
    note: 'Loopback only. Non-loopback hosts are refused by stackr-mcp-server.',
  }
})
