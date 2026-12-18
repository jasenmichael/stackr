import { stackr, stackrMutate } from '../utils/stackr'
import { normalizeRunArgs } from '../utils/runArgs'

/**
 * Run an allowlisted `stackr` argv.
 * Body: `{ "args": ["install","jq"], "dryRun"?: true }`
 * Doctor fixes and stack/setup use the same endpoint.
 * Sudo passwords are accepted only by authenticated WebSocket `/ws/run`.
 */
export default defineEventHandler(async (event) => {
  const body = await readBody<{
    args?: string[]
    cmd?: string
    id?: string
    extra?: string[]
    dryRun?: boolean
    sudoPassword?: unknown
  }>(event).catch(() => ({}))
  if (body && 'sudoPassword' in body) {
    throw createError({
      statusCode: 400,
      statusMessage: 'sudoPassword is only allowed over WebSocket',
    })
  }

  let raw: string[] = []
  if (Array.isArray(body?.args) && body!.args!.length) {
    raw = body!.args!.map(String)
  }
  else if (body?.cmd) {
    // Back-compat with earlier apps page shape
    raw = [body.cmd]
    if (body.id) raw.push(body.id)
    if (Array.isArray(body.extra)) raw.push(...body.extra.map(String))
  }
  else {
    throw createError({ statusCode: 400, statusMessage: 'args required' })
  }

  const dryRun = body?.dryRun === true
  let normalized: { args: string[]; mutate: boolean }
  try {
    normalized = normalizeRunArgs(raw, dryRun)
  }
  catch (e: unknown) {
    throw createError({
      statusCode: 400,
      statusMessage: e instanceof Error ? e.message : String(e),
    })
  }
  const { args, mutate } = normalized

  const r = dryRun || !mutate
    ? await stackr(args, { timeoutMs: dryRun ? 120_000 : 600_000 })
    : await stackrMutate(args, { timeoutMs: 600_000 })

  if (!r.ok) {
    throw createError({
      statusCode: 500,
      statusMessage: r.stderr || r.stdout || 'stackr failed',
    })
  }
  return {
    ok: true,
    args,
    dryRun,
    output: (r.stdout || r.stderr).trim(),
    bin: r.bin,
  }
})
