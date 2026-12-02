import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackr, stackrDir } from '../../utils/stackr'

export default defineEventHandler(async (event) => {
  const id = getRouterParam(event, 'id')
  if (!id || !/^[A-Za-z0-9._@/:+=~,-]+$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid service id' })
  }
  const dir = stackrDir()
  const isApp = id.includes('/')
  const isCore = id === 'mcp-server'

  if (isCore) {
    const cfg = join(dir, 'mcp-server.yml')
    const run = join(dir, 'run', 'mcp-server.yml')
    let raw: string | null = null
    if (existsSync(cfg)) {
      try {
        raw = readFileSync(cfg, 'utf8')
      }
      catch (e) {
        return { ok: false, error: e instanceof Error ? e.message : String(e), id, path: cfg }
      }
    }
    else {
      raw = 'host: 127.0.0.1\nport: 3921\n'
    }
    const statusR = await stackr(['services', 'status', id], { timeoutMs: 30_000 })
    return {
      ok: true,
      id,
      kind: 'core',
      path: cfg,
      runPath: run,
      exists: existsSync(cfg),
      raw,
      status: statusR.ok ? statusR.stdout.trim() : (statusR.stderr || 'unknown'),
      statusOk: statusR.ok,
      bin: statusR.bin,
      note: 'Core service — edit mcp-server.yml and Start/Stop on Settings (CLI: stackr services start|stop mcp-server).',
    }
  }

  if (isApp) {
    const [appId, svcId] = id.split('/')
    const statusR = await stackr(['services', 'status', id], { timeoutMs: 30_000 })
    const infoR = await stackr(['info', appId, '--json'], { timeoutMs: 30_000 })
    let raw = `# app service ${id}\n# overrides: config/apps/${appId}.yml\n`
    if (infoR.ok) {
      try {
        const info = JSON.parse(infoR.stdout) as {
          frontmatter?: {
            services?: Array<{
              id?: string
              start?: string
              port?: number
              url?: string
              type?: string
              pre_start?: string
              post_start?: string
              pre_stop?: string
              post_stop?: string
            }>
          }
        }
        const svc = (info.frontmatter?.services || []).find(s => s.id === svcId)
        if (svc) {
          raw += `type: ${svc.type || ''}\nstart: ${svc.start || ''}\n`
          if (svc.pre_start) raw += `pre_start: ${svc.pre_start}\n`
          if (svc.post_start) raw += `post_start: ${svc.post_start}\n`
          if (svc.pre_stop) raw += `pre_stop: ${svc.pre_stop}\n`
          if (svc.post_stop) raw += `post_stop: ${svc.post_stop}\n`
          if (svc.port != null) raw += `port: ${svc.port}\n`
          if (svc.url) raw += `url: ${svc.url}\n`
        }
      }
      catch {
        raw += `# could not parse info --json\n`
      }
    }
    return {
      ok: true,
      id,
      kind: 'app',
      path: join(dir, 'config', 'apps', `${appId}.yml`),
      exists: existsSync(join(dir, 'config', 'apps', `${appId}.yml`)),
      raw,
      status: statusR.ok ? statusR.stdout.trim() : (statusR.stderr || 'unknown'),
      statusOk: statusR.ok,
      bin: statusR.bin,
      note: 'App service — edit recipe services: or user config overrides. Not a standalone service.yml.',
    }
  }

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
    kind: 'standalone',
    path: yml,
    exists: existsSync(yml),
    raw,
    status: statusR.ok ? statusR.stdout.trim() : (statusR.stderr || 'unknown'),
    statusOk: statusR.ok,
    bin: statusR.bin,
    note: 'Standalone service — not a stackr app. Stopping the manager does not stop the process.',
  }
})
