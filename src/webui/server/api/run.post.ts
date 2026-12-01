import { stackr } from '../utils/stackr'

const ALLOWED = new Set([
  'enable',
  'disable',
  'install',
  'uninstall',
  'update',
  'check',
])

/** Run an allowlisted mutate/check command: `{ "cmd": "install", "id": "jq", "extra"?: ["--force"] }`. */
export default defineEventHandler(async (event) => {
  const body = await readBody<{ cmd?: string; id?: string; extra?: string[] }>(event).catch(
    () => ({}),
  )
  const cmd = body?.cmd
  const id = body?.id
  if (!cmd || !ALLOWED.has(cmd)) {
    throw createError({ statusCode: 400, statusMessage: 'cmd must be an allowlisted action' })
  }
  if (!id || !/^[A-Za-z0-9._-]+$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid app id' })
  }
  const allowExtra = new Set(['--force', '--purge', '--yes', '--refresh'])
  const extra = Array.isArray(body?.extra)
    ? body!.extra!.filter(a => typeof a === 'string' && allowExtra.has(a))
    : []
  // Always non-interactive for the web UI.
  const args = [cmd, id, ...extra]
  if (cmd !== 'check' && !args.includes('--yes')) {
    args.push('--yes')
  }
  const r = await stackr(args, { timeoutMs: 600_000 })
  if (!r.ok) {
    throw createError({
      statusCode: 500,
      statusMessage: r.stderr || r.stdout || `${cmd} failed`,
    })
  }
  return {
    ok: true,
    cmd,
    id,
    output: (r.stdout || r.stderr).trim(),
    bin: r.bin,
  }
})
