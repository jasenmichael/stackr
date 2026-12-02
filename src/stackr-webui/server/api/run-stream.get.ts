import { stackrMutate, SUDO_PASSWORD_MAX } from '../utils/stackr'
import { normalizeRunArgs } from '../utils/runArgs'

/**
 * SSE fallback when WebSocket upgrade is blocked.
 * Query: `args` = JSON array string. Optional header `x-stackr-sudo` (never logged).
 * Events: `line` / `done` / `error` with JSON data (same shape as `/ws/run`).
 */
export default defineEventHandler(async (event) => {
  const q = getQuery(event)
  let raw: string[] = []
  if (typeof q.args === 'string') {
    try {
      const parsed = JSON.parse(q.args) as unknown
      if (Array.isArray(parsed)) raw = parsed.map(String)
    }
    catch {
      throw createError({ statusCode: 400, statusMessage: 'args must be JSON array' })
    }
  }
  if (!raw.length) {
    throw createError({ statusCode: 400, statusMessage: 'args required' })
  }

  let args: string[]
  let mutate: boolean
  try {
    ;({ args, mutate } = normalizeRunArgs(raw, false))
  }
  catch (e: unknown) {
    throw createError({
      statusCode: 400,
      statusMessage: e instanceof Error ? e.message : String(e),
    })
  }
  if (!mutate) {
    throw createError({
      statusCode: 400,
      statusMessage: 'SSE stream is for mutating commands; use POST /api/run for dry-run/read',
    })
  }

  let sudoPassword = ''
  const hdr = getHeader(event, 'x-stackr-sudo')
  if (typeof hdr === 'string' && hdr.length > 0) {
    if (hdr.length > SUDO_PASSWORD_MAX) {
      throw createError({ statusCode: 400, statusMessage: 'sudo password too long' })
    }
    sudoPassword = hdr
  }

  const stream = createEventStream(event)
  const abort = new AbortController()
  stream.onClosed(() => {
    abort.abort()
  })

  // Run after headers are open so the client can receive line events.
  void (async () => {
    try {
      const r = await stackrMutate(args, {
        timeoutMs: 600_000,
        sudoPassword: sudoPassword || undefined,
        signal: abort.signal,
        onLine: (line) => {
          void stream.push(JSON.stringify({
            type: 'line',
            stream: line.stream,
            text: line.text,
          }))
        },
      })
      sudoPassword = ''
      await stream.push(JSON.stringify({
        type: 'done',
        ok: r.ok,
        code: r.code,
        output: (r.stdout || r.stderr).trim(),
        args,
        bin: r.bin,
      }))
    }
    catch (e: unknown) {
      sudoPassword = ''
      await stream.push(JSON.stringify({
        type: 'error',
        message: e instanceof Error ? e.message : String(e),
      }))
    }
    finally {
      await stream.close()
    }
  })()

  return stream.send()
})