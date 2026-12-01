import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { homedir } from 'node:os'
import { join } from 'node:path'

const run = promisify(execFile)

function stackrDir(): string {
  return process.env.STACKR_DIR || join(homedir(), '.stackr')
}

export type ServiceRow = { id: string; status: string; running: boolean }

/** List host services via `stackr services list` (TSV id\\tstatus). */
export default defineEventHandler(async () => {
  const dir = stackrDir()
  try {
    const { stdout } = await run('stackr', ['--dir', dir, 'services', 'list'], {
      timeout: 30_000,
      maxBuffer: 2 * 1024 * 1024,
      env: { ...process.env, STACKR_DIR: dir, NO_COLOR: '1' },
    })
    const services: ServiceRow[] = []
    for (const line of stdout.split('\n')) {
      const trimmed = line.trim()
      if (!trimmed) continue
      const tab = trimmed.indexOf('\t')
      if (tab < 0) continue
      const id = trimmed.slice(0, tab).trim()
      const status = trimmed.slice(tab + 1).trim() || 'unknown'
      if (!id) continue
      services.push({ id, status, running: status === 'running' })
    }
    services.sort((a, b) => a.id.localeCompare(b.id))
    return { ok: true as const, services, error: null as string | null }
  }
  catch (e) {
    const msg = e instanceof Error ? e.message : String(e)
    return { ok: false as const, services: [] as ServiceRow[], error: msg }
  }
})
