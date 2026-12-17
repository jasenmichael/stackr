import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, statSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import {
  checkLocalRequest,
  createLocalToken,
  requiresLocalAuth,
  validateLocalHeaders,
  websocketToken,
} from './localAuth.ts'

const TOKEN = 'a'.repeat(64)

describe('validateLocalHeaders', () => {
  it('accepts loopback Host and same-origin Origin with a bearer token', () => {
    const error = validateLocalHeaders(new Headers({
      host: '127.0.0.1:7437',
      origin: 'http://127.0.0.1:7437',
      authorization: `Bearer ${TOKEN}`,
    }), TOKEN, true)

    assert.equal(error, undefined)
  })

  it('accepts localhost and IPv6 loopback Hosts', () => {
    for (const host of ['localhost:7437', '[::1]:7437', '127.1.2.3:7437']) {
      const error = validateLocalHeaders(new Headers({
        host,
        authorization: `Bearer ${TOKEN}`,
      }), TOKEN, true)
      assert.equal(error, undefined, host)
    }
  })

  it('rejects missing and non-loopback Hosts', () => {
    assert.equal(
      validateLocalHeaders(new Headers({ authorization: `Bearer ${TOKEN}` }), TOKEN, true),
      'loopback Host required',
    )
    assert.equal(
      validateLocalHeaders(new Headers({
        host: 'evil.example',
        authorization: `Bearer ${TOKEN}`,
      }), TOKEN, true),
      'loopback Host required',
    )
  })

  it('rejects cross-origin requests', () => {
    assert.equal(
      validateLocalHeaders(new Headers({
        host: '127.0.0.1:7437',
        origin: 'https://evil.example',
        authorization: `Bearer ${TOKEN}`,
      }), TOKEN, true),
      'same-origin request required',
    )
  })

  it('rejects missing and incorrect tokens', () => {
    const headers = new Headers({
      host: '127.0.0.1:7437',
      origin: 'http://127.0.0.1:7437',
    })
    assert.equal(validateLocalHeaders(headers, TOKEN, true), 'local token required')
    headers.set('authorization', 'Bearer wrong')
    assert.equal(validateLocalHeaders(headers, TOKEN, true), 'local token required')
  })
})

describe('requiresLocalAuth', () => {
  it('protects every non-GET API route class', () => {
    for (const [path, method] of [
      ['/api/run', 'POST'],
      ['/api/config/stackr-yml', 'PUT'],
      ['/api/apps/jq/user-config', 'PUT'],
      ['/api/config/mcp-server', 'PUT'],
      ['/api/mcp-server', 'POST'],
      ['/api/services/control', 'POST'],
      ['/api/services/demo', 'DELETE'],
    ]) {
      assert.equal(requiresLocalAuth(path, method), true, `${method} ${path}`)
    }
  })

  it('protects WebSocket and mutating SSE routes', () => {
    assert.equal(requiresLocalAuth('/ws/run', 'GET'), true)
    assert.equal(requiresLocalAuth('/api/run-stream?args=[]', 'GET'), true)
  })

  it('does not require a token for read-only API requests', () => {
    assert.equal(requiresLocalAuth('/api/apps', 'GET'), false)
    assert.equal(requiresLocalAuth('/api/health', 'HEAD'), false)
  })
})

describe('checkLocalRequest', () => {
  it('rejects non-loopback Host on GET /api/settings without a token', () => {
    for (const host of ['evil.example', 'evil.example:7437', '192.168.1.5:7437']) {
      assert.equal(
        checkLocalRequest('/api/settings', 'GET', new Headers({ host }), TOKEN),
        'loopback Host required',
        host,
      )
    }
  })

  it('rejects non-loopback Host on SSR document and asset requests', () => {
    for (const path of ['/', '/apps', '/settings', '/_nuxt/entry.js']) {
      assert.equal(
        checkLocalRequest(path, 'GET', new Headers({ host: 'rebind.example:7437' }), TOKEN),
        'loopback Host required',
        path,
      )
    }
  })

  it('rejects missing Host on reads', () => {
    assert.equal(
      checkLocalRequest('/api/settings', 'GET', new Headers(), TOKEN),
      'loopback Host required',
    )
  })

  it('rejects cross-origin reads', () => {
    assert.equal(
      checkLocalRequest('/api/settings', 'GET', new Headers({
        host: '127.0.0.1:7437',
        origin: 'http://evil.example',
      }), TOKEN),
      'same-origin request required',
    )
  })

  it('allows loopback reads and documents without a token', () => {
    for (const path of ['/api/settings', '/api/apps', '/']) {
      assert.equal(
        checkLocalRequest(path, 'GET', new Headers({ host: '127.0.0.1:7437' }), TOKEN),
        undefined,
        path,
      )
    }
  })

  it('still requires the bearer token for mutates, WebSocket and SSE', () => {
    const host = new Headers({ host: '127.0.0.1:7437' })
    assert.equal(checkLocalRequest('/api/run', 'POST', host, TOKEN), 'local token required')
    assert.equal(checkLocalRequest('/ws/run', 'GET', host, TOKEN), 'local token required')
    assert.equal(
      checkLocalRequest('/api/run-stream', 'GET', host, TOKEN),
      'local token required',
    )
    assert.equal(
      checkLocalRequest('/api/run', 'POST', new Headers({
        host: '127.0.0.1:7437',
        authorization: `Bearer ${TOKEN}`,
      }), TOKEN),
      undefined,
    )
  })
})

describe('websocketToken', () => {
  it('reads the browser token subprotocol', () => {
    assert.equal(
      websocketToken(`stackr, stackr-token.${TOKEN}`),
      TOKEN,
    )
  })
})

describe('createLocalToken', () => {
  it('writes a random 256-bit token with mode 0600', () => {
    const root = mkdtempSync(join(tmpdir(), 'stackr-webui-auth-'))
    const token = createLocalToken(root)
    const path = join(root, 'run', 'webui.token')

    assert.match(token, /^[a-f0-9]{64}$/)
    assert.equal(readFileSync(path, 'utf8'), `${token}\n`)
    assert.equal(statSync(path).mode & 0o777, 0o600)
  })
})
