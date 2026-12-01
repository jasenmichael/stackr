import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackr, stackrDir } from '../../utils/stackr'

export default defineEventHandler(async (event) => {
  const id = getRouterParam(event, 'id')
  if (!id || !/^[A-Za-z0-9._@/:+=~,-]+$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid service id' })
  }
  const dir = stackrDir()
  const yml = join(dir, 'services', id, 'service.yml')
  let raw: string | null = null
  if (existsSync(yml)) {
    try {
      raw = readFileSync(yml, 'utf8')
    }
    catch (e) {
      return {
        ok: false,
        error: e instanceof Error ? e.message : String(e),
        id,
        path: yml,
      }
    }
  }

  const statusR = await stackr(['services', 'status', id], { timeoutMs: 30_000 })
  return {
    ok: true,
    id,
    path: yml,
    exists: existsSync(yml),
    raw,
    status: statusR.ok ? statusR.stdout.trim() : (statusR.stderr || 'unknown'),
    statusOk: statusR.ok,
    bin: statusR.bin,
    note: 'Edit service.yml on disk. Stopping the manager does not stop the process.',
  }
})
