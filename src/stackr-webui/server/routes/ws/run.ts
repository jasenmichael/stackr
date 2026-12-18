import { stackrMutate, SUDO_PASSWORD_MAX } from '../../utils/stackr'
import { normalizeRunArgs } from '../../utils/runArgs'
import type { StreamEvent } from '../../utils/lineBuffer'
import {
  ensureLocalToken,
  validateLocalHeaders,
} from '../../utils/localAuth'

type PeerState = {
  abort?: AbortController
  busy: boolean
}

/**
 * Live mutate stream. Client sends JSON once:
 *   `{ "type":"run", "args":["install","jq"], "sudoPassword"?: string }`
 * Server replies with `{type:'line'|'done'|'error', ...}`.
 * Password is never logged or echoed in events.
 * Dry-run / plan still use POST `/api/run`.
 */
export default defineWebSocketHandler({
  upgrade(request) {
    const headers = new Headers(request.headers)
    const error = validateLocalHeaders(headers, ensureLocalToken(), true)
    if (error) {
      return new Response(error, { status: 403 })
    }
  },

  open(peer) {
    ;(peer as { _stackr?: PeerState })._stackr = { busy: false }
  },

  async message(peer, message) {
    const state = (peer as { _stackr?: PeerState })._stackr
    if (!state) return

    let rawText = ''
    try {
      rawText = message.text()
    }
    catch {
      send(peer, { type: 'error', message: 'invalid message' })
      return
    }

    let body: {
      type?: string
      args?: string[]
      sudoPassword?: string
    }
    try {
      body = JSON.parse(rawText) as typeof body
    }
    catch {
      send(peer, { type: 'error', message: 'message must be JSON' })
      return
    }
    // Drop raw text immediately (may contain sudo password).
    rawText = ''

    if (body.type !== 'run') {
      send(peer, { type: 'error', message: 'expected type "run"' })
      return
    }
    if (state.busy) {
      send(peer, { type: 'error', message: 'run already in progress' })
      return
    }

    const rawArgs = Array.isArray(body.args) ? body.args.map(String) : []
    let args: string[]
    let mutate: boolean
    try {
      ;({ args, mutate } = normalizeRunArgs(rawArgs, false))
    }
    catch (e: unknown) {
      send(peer, {
        type: 'error',
        message: e instanceof Error ? e.message : String(e),
      })
      return
    }

    if (!mutate) {
      send(peer, {
        type: 'error',
        message: 'websocket run is for mutating commands; use POST /api/run for dry-run/read',
      })
      return
    }

    let sudoPassword: string | undefined
    if (typeof body.sudoPassword === 'string' && body.sudoPassword.length > 0) {
      if (body.sudoPassword.length > SUDO_PASSWORD_MAX) {
        send(peer, { type: 'error', message: 'sudo password too long' })
        return
      }
      sudoPassword = body.sudoPassword
    }
    // Clear from parsed body so it is not retained on the object.
    body.sudoPassword = undefined

    state.busy = true
    const abort = new AbortController()
    state.abort = abort

    try {
      const r = await stackrMutate(args, {
        timeoutMs: 600_000,
        sudoPassword,
        signal: abort.signal,
        onLine: (line) => {
          send(peer, {
            type: 'line',
            stream: line.stream,
            text: line.text,
          })
        },
      })
      sudoPassword = undefined
      const output = (r.stdout || r.stderr).trim()
      send(peer, {
        type: 'done',
        ok: r.ok,
        code: r.code,
        output,
        args,
        bin: r.bin,
      })
    }
    catch (e: unknown) {
      sudoPassword = undefined
      send(peer, {
        type: 'error',
        message: e instanceof Error ? e.message : String(e),
      })
    }
    finally {
      state.busy = false
      state.abort = undefined
    }
  },

  close(peer) {
    const state = (peer as { _stackr?: PeerState })._stackr
    state?.abort?.abort()
  },
})

function send(peer: { send: (data: unknown) => void }, ev: StreamEvent) {
  peer.send(JSON.stringify(ev))
}
