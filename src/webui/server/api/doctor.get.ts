import { stackr } from '../utils/stackr'

export default defineEventHandler(async () => {
  const r = await stackr(['doctor', '--json'])
  if (!r.ok) {
    return { ok: false, issues: [], error: r.stderr || 'doctor failed', bin: r.bin }
  }
  try {
    const issues = JSON.parse(r.stdout)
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
