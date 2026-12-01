import { spawn } from 'node:child_process'
import { existsSync, readFileSync, unlinkSync } from 'node:fs'
import { join } from 'node:path'
import { stackrBin, stackrDir } from '../utils/stackr'

function readPid(): number | null {
  const path = join(stackrDir(), 'run', 'mcp-server.yml')
  if (!existsSync(path)) return null
  try {
    const text = readFileSync(path, 'utf8')
    const pid = text.match(/^pid:\s*(\d+)/m)?.[1]
    return pid ? Number(pid) : null
  }
  catch {
    return null
  }
}

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0)
    return true
  }
  catch {
    return false
  }
}

/** Body: `{ "action": "start" | "stop" }` — spawn/kill stackr mcp-server. */
export default defineEventHandler(async (event) => {
  const body = await readBody<{ action?: string }>(event).catch(() => ({}))
  const action = body.action === 'stop' ? 'stop' : body.action === 'start' ? 'start' : null
  if (!action) {
    throw createError({ statusCode: 400, statusMessage: 'action must be start or stop' })
  }
  const dir = stackrDir()
  const bin = stackrBin()
  const pid = readPid()

  if (action === 'stop') {
    if (pid && alive(pid)) {
      try {
        process.kill(pid, 'SIGTERM')
      }
      catch (e) {
        throw createError({
          statusCode: 500,
          statusMessage: e instanceof Error ? e.message : String(e),
        })
      }
    }
    const runPath = join(dir, 'run', 'mcp-server.yml')
    if (existsSync(runPath)) {
      try {
        unlinkSync(runPath)
      }
      catch { /* ignore */ }
    }
    return { ok: true, action: 'stop', pid }
  }

  if (pid && alive(pid)) {
    return { ok: true, action: 'start', already: true, pid }
  }

  const child = spawn(bin, ['--dir', dir, 'mcp-server'], {
    detached: true,
    stdio: 'ignore',
    env: { ...process.env, STACKR_DIR: dir },
  })
  child.unref()
  // Status file appears after bind; give it a moment.
  await new Promise(r => setTimeout(r, 400))
  const newPid = readPid()
  return { ok: true, action: 'start', pid: newPid || child.pid || null, bin }
})
