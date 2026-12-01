import { stackr } from '../utils/stackr'

export default defineEventHandler(async () => {
  const r = await stackr(['services', 'list'], { timeoutMs: 60_000 })
  if (!r.ok) {
    return { ok: false, services: [], error: r.stderr || 'services list failed', bin: r.bin }
  }
  const services = []
  for (const line of r.stdout.split('\n')) {
    const trimmed = line.trim()
    if (!trimmed) continue
    const parts = trimmed.split('\t')
    const id = (parts[0] || '').trim()
    const status = (parts[1] || '').trim() || 'unknown'
    let kind = (parts[2] || '').trim()
    if (!kind) {
      if (id.includes('/')) kind = 'app'
      else if (id === 'mcp-server') kind = 'core'
      else kind = 'host'
    }
    if (!id) continue
    services.push({ id, status, kind, running: status === 'running' })
  }
  services.sort((a, b) => a.id.localeCompare(b.id))
  return { ok: true, services, error: null, bin: r.bin }
})
