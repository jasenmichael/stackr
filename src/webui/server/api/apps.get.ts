import { execFile } from 'node:child_process'
import { promisify } from 'node:util'

const run = promisify(execFile)

// Lists apps via the stackr CLI. Returns [] when stackr is not on PATH or fails.
export default defineEventHandler(async () => {
  try {
    const { stdout } = await run('stackr', ['--json', 'list'], {
      timeout: 15_000,
      maxBuffer: 10 * 1024 * 1024,
    })
    const apps: unknown = JSON.parse(stdout)
    return Array.isArray(apps) ? apps : []
  }
  catch {
    return []
  }
})
