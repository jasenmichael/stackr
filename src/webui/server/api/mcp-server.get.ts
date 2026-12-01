import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { homedir } from 'node:os'

function stackrDir(): string {
  return process.env.STACKR_DIR || join(homedir(), '.stackr')
}

/** Read `$STACKR_DIR/run/mcp-server.yml` written by stackr-mcp-server. */
export default defineEventHandler(async () => {
  const path = join(stackrDir(), 'run', 'mcp-server.yml')
  try {
    const text = await readFile(path, 'utf8')
    const pid = text.match(/^pid:\s*(\d+)/m)?.[1]
    const host = text.match(/^host:\s*(.+)$/m)?.[1]?.trim() || '127.0.0.1'
    const port = text.match(/^port:\s*(\d+)/m)?.[1]
    const url = port ? `http://${host}:${port}/mcp` : null
    let running = false
    if (pid) {
      try {
        process.kill(Number(pid), 0)
        running = true
      } catch {
        running = false
      }
    }
    return { running, pid: pid ? Number(pid) : null, url, host, port: port ? Number(port) : null }
  } catch {
    return { running: false, pid: null, url: null, host: null, port: null }
  }
})
