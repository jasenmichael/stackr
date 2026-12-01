import { extractJson, stackr } from '../utils/stackr'

export default defineEventHandler(async () => {
  const r = await stackr(['stack', 'list', '--json'])
  if (!r.ok) {
    return { ok: false, data: null, error: r.stderr || 'stack list failed', bin: r.bin }
  }
  try {
    return { ok: true, data: JSON.parse(extractJson(r.stdout)), error: null, bin: r.bin }
  }
  catch (e) {
    return {
      ok: false,
      data: null,
      error: e instanceof Error ? e.message : String(e),
      bin: r.bin,
    }
  }
})
