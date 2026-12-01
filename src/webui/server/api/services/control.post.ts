import { stackr } from '../../utils/stackr'

/** Start/stop by id in body — supports app ids with `/` (opencode/default). */
export default defineEventHandler(async (event) => {
  const body = await readBody<{ id?: string; action?: string }>(event).catch(() => ({}))
  const id = typeof body?.id === 'string' ? body.id.trim() : ''
  const action = body?.action
  if (!id || !/^[A-Za-z0-9._@/:+=~,-]+$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid service id' })
  }
  if (action !== 'start' && action !== 'stop') {
    throw createError({ statusCode: 400, statusMessage: 'action must be start or stop' })
  }
  const r = await stackr(['services', action, id], { timeoutMs: 60_000 })
  if (!r.ok) {
    throw createError({ statusCode: 500, statusMessage: r.stderr || `${action} failed` })
  }
  return { ok: true, id, action, output: (r.stdout || r.stderr).trim(), bin: r.bin }
})
