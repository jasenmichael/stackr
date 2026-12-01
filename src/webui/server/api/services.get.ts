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
    const tab = trimmed.indexOf('\t')
    if (tab < 0) continue
    const id = trimmed.slice(0, tab).trim()
    const status = trimmed.slice(tab + 1).trim() || 'unknown'
    if (!id) continue
    services.push({ id, status, running: status === 'running' })
  }
  services.sort((a, b) => a.id.localeCompare(b.id))
  return { ok: true, services, error: null, bin: r.bin }
})
