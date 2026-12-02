import { extractJson, stackr } from '../utils/stackr'

export default defineEventHandler(async () => {
  const r = await stackr(['doctor', '--json'], { timeoutMs: 180_000 })
  if (!r.ok) {
    return { ok: false, issues: [], error: r.stderr || 'doctor failed', bin: r.bin }
  }
  try {
    const issues = JSON.parse(extractJson(r.stdout))
    return {
      ok: true,
      issues: Array.isArray(issues) ? issues : [],
      error: null,
      bin: r.bin,
    }
  }
  catch (e) {
    return {
      ok: false,
      issues: [],
      error: e instanceof Error ? e.message : String(e),
      bin: r.bin,
    }
  }
})
