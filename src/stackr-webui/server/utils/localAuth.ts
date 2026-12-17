import { randomBytes } from 'node:crypto'
import {
  chmodSync,
  mkdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const tokenState = globalThis as typeof globalThis & {
  __stackrWebuiLocalToken?: string
}

function requestHostname(host: string): string | undefined {
  if (!host || /[/\\@?#\s]/.test(host)) return undefined
  try {
    return new URL(`http://${host}`).hostname.replace(/^\[|\]$/g, '').toLowerCase()
  }
  catch {
    return undefined
  }
}

function isLoopbackHostname(hostname: string | undefined): boolean {
  if (!hostname) return false
  if (hostname === 'localhost' || hostname === '::1') return true
  if (!/^127(?:\.\d{1,3}){3}$/.test(hostname)) return false
  return hostname.split('.').every(part => Number(part) <= 255)
}

function suppliedToken(headers: Headers): string | undefined {
  const authorization = headers.get('authorization')
  if (authorization?.startsWith('Bearer ')) {
    return authorization.slice('Bearer '.length)
  }
  return websocketToken(headers.get('sec-websocket-protocol'))
}

/**
 * Whether a request needs the bearer token (mutates, WebSocket, SSE run stream).
 * Every request — including GET `/api/**` and SSR documents — still needs a
 * loopback `Host` and same-origin `Origin`; see `checkLocalRequest`.
 */
export function requiresLocalAuth(path: string, method: string): boolean {
  const pathname = path.split('?', 1)[0]
  if (pathname.startsWith('/ws/') || pathname === '/api/run-stream') {
    return true
  }
  return pathname.startsWith('/api/')
    && !['GET', 'HEAD', 'OPTIONS'].includes(method.toUpperCase())
}

/**
 * Full request policy used by the server middleware. Every request (GET API,
 * SSR document, assets) must carry a loopback `Host` and, when present, a
 * same-origin `Origin` — this blocks DNS-rebinding reads of settings and of the
 * SSR payload that carries the per-boot token. Mutates, WebSocket and the SSE
 * run stream additionally need the bearer token.
 */
export function checkLocalRequest(
  path: string,
  method: string,
  headers: Headers,
  expectedToken: string,
): string | undefined {
  return validateLocalHeaders(headers, expectedToken, requiresLocalAuth(path, method))
}

/**
 * Validate the browser-facing loopback boundary. Missing Origin is allowed for
 * same-user local clients, but a supplied Origin must exactly match Host.
 */
export function validateLocalHeaders(
  headers: Headers,
  expectedToken: string,
  requireToken: boolean,
): string | undefined {
  const host = headers.get('host') || ''
  if (!isLoopbackHostname(requestHostname(host))) {
    return 'loopback Host required'
  }

  const origin = headers.get('origin')
  if (origin) {
    try {
      const parsed = new URL(origin)
      if (!['http:', 'https:'].includes(parsed.protocol)
        || !isLoopbackHostname(parsed.hostname.replace(/^\[|\]$/g, '').toLowerCase())
        || parsed.host.toLowerCase() !== host.toLowerCase()) {
        return 'same-origin request required'
      }
    }
    catch {
      return 'same-origin request required'
    }
  }

  if (requireToken && suppliedToken(headers) !== expectedToken) {
    return 'local token required'
  }
  return undefined
}

/** Browser WebSocket API cannot set Authorization; carry the token as a subprotocol. */
export function websocketToken(protocols: string | null): string | undefined {
  const prefix = 'stackr-token.'
  return protocols
    ?.split(',')
    .map(value => value.trim())
    .find(value => value.startsWith(prefix))
    ?.slice(prefix.length)
}

export function createLocalToken(root: string): string {
  const run = join(root, 'run')
  mkdirSync(run, { recursive: true, mode: 0o700 })
  const token = randomBytes(32).toString('hex')
  const path = join(run, 'webui.token')
  const temp = `${path}.${process.pid}.${randomBytes(6).toString('hex')}.tmp`
  try {
    writeFileSync(temp, `${token}\n`, { encoding: 'utf8', mode: 0o600, flag: 'wx' })
    renameSync(temp, path)
    chmodSync(path, 0o600)
  }
  finally {
    rmSync(temp, { force: true })
  }
  return token
}

/** Generate once per webui process, replacing any token from an earlier boot. */
export function ensureLocalToken(): string {
  if (!tokenState.__stackrWebuiLocalToken) {
    const root = process.env.STACKR_DIR || join(homedir(), '.stackr')
    tokenState.__stackrWebuiLocalToken = createLocalToken(root)
  }
  return tokenState.__stackrWebuiLocalToken
}
