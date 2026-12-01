import { stackr } from '../utils/stackr'

export default defineEventHandler(async () => {
  const r = await stackr(['--json', 'list'], { timeoutMs: 180_000 })
  if (!r.ok) {
    return { ok: false, apps: [], error: r.stderr || 'stackr list failed', bin: r.bin }
  }
  try {
    // Notice lines may precede JSON on stdout in some builds; take the array/object.
    const start = Math.max(r.stdout.indexOf('['), r.stdout.indexOf('{'))
    const json = start >= 0 ? r.stdout.slice(start) : r.stdout
    const apps = JSON.parse(json)
    return {
      ok: true,
      apps: Array.isArray(apps) ? apps : [],
      error: null,
      notice: r.stderr || null,
      bin: r.bin,
    }
  }
  catch (e) {
    return {
      ok: false,
      apps: [],
      error: e instanceof Error ? e.message : String(e),
      bin: r.bin,
    }
  }
})
