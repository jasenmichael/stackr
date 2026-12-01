import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { homedir } from 'node:os'
import { join } from 'node:path'

const run = promisify(execFile)

function stackrDir(): string {
  return process.env.STACKR_DIR || join(homedir(), '.stackr')
}

/** Start or stop a host service: POST body `{ "action": "start" | "stop" }`. */
export default defineEventHandler(async (event) => {
  const id = getRouterParam(event, 'id')
  if (!id || !/^[A-Za-z0-9._-]+$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid service id' })
  }
  const body = await readBody<{ action?: string }>(event).catch(() => ({}))
  const action = body?.action
  if (action !== 'start' && action !== 'stop') {
    throw createError({ statusCode: 400, statusMessage: 'action must be start or stop' })
  }
  const dir = stackrDir()
  try {
    const { stdout, stderr } = await run(
      'stackr',
      ['--dir', dir, 'services', action, id],
      {
        timeout: 60_000,
        maxBuffer: 2 * 1024 * 1024,
        env: { ...process.env, STACKR_DIR: dir, NO_COLOR: '1' },
      },
    )
    return {
      ok: true as const,
      id,
      action,
      output: (stdout || stderr || '').trim(),
    }
  }
  catch (e) {
    const msg = e instanceof Error ? e.message : String(e)
    throw createError({ statusCode: 500, statusMessage: msg })
  }
})
