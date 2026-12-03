/** Cap must match server SUDO_PASSWORD_MAX. */
const SUDO_PASSWORD_MAX = 512

export type StackrActionResult = { ok: boolean; output: string; args: string[] }

type StreamEvent
  = | { type: 'line'; stream?: string; text: string }
    | { type: 'done'; ok: boolean; code?: number | null; output: string; args: string[] }
    | { type: 'error'; message: string }

/** Pull first JSON object/array from mixed CLI output (mirrors server extractJson). */
export function extractJsonClient(text: string): string {
  const s = text.trim()
  const ai = s.indexOf('[')
  const oi = s.indexOf('{')
  let start = -1
  if (ai >= 0 && (oi < 0 || ai < oi)) start = ai
  else if (oi >= 0) start = oi
  if (start < 0) return s
  const open = s[start]
  const close = open === '[' ? ']' : '}'
  let depth = 0
  let inStr = false
  let esc = false
  for (let i = start; i < s.length; i++) {
    const c = s[i]
    if (inStr) {
      if (esc) esc = false
      else if (c === '\\') esc = true
      else if (c === '"') inStr = false
      continue
    }
    if (c === '"') {
      inStr = true
      continue
    }
    if (c === open) depth++
    else if (c === close) {
      depth--
      if (depth === 0) return s.slice(start, i + 1)
    }
  }
  return s.slice(start)
}

export function parseSudoApps(output: string): string[] {
  try {
    const j = JSON.parse(extractJsonClient(output)) as { sudo_apps?: unknown }
    if (Array.isArray(j.sudo_apps)) {
      return j.sudo_apps.map(String).map(s => s.trim()).filter(Boolean)
    }
  }
  catch {
    /* fall through */
  }
  const m = output.match(/(?:^|\n)sudo:\s*(.+)$/m)
  if (!m) return []
  return m[1].split(',').map(s => s.trim()).filter(Boolean)
}

/**
 * Modal password prompt (never uses window.prompt — that is not masked).
 * Resolves null on cancel; password string on submit.
 */
export function promptSudoPassword(apps: string[]): Promise<string | null> {
  return new Promise((resolve) => {
    const dlg = document.createElement('dialog')
    dlg.setAttribute('aria-labelledby', 'stackr-sudo-title')
    dlg.style.cssText
      = 'padding:1.25rem;border:1px solid var(--border,#333);border-radius:8px;max-width:24rem;background:var(--bg,#111);color:var(--fg,#eee);font:inherit'
    const ids = apps.join(', ')
    dlg.innerHTML = `
      <form method="dialog" id="stackr-sudo-form" style="display:flex;flex-direction:column;gap:0.75rem;margin:0">
        <h2 id="stackr-sudo-title" style="margin:0;font-size:1.1rem">Sudo required</h2>
        <p style="margin:0;opacity:0.85;line-height:1.4">
          <strong>${ids}</strong> need root. Enter your sudo password for this run only.
          It is sent to the local stackr process and is not stored.
        </p>
        <label style="display:flex;flex-direction:column;gap:0.35rem;font-size:0.9rem">
          Password
          <input type="password" name="pw" autocomplete="current-password" autofocus
            style="padding:0.5rem;border-radius:4px;border:1px solid #555;background:#1a1a1a;color:inherit;font:inherit" />
        </label>
        <div style="display:flex;gap:0.5rem;justify-content:flex-end">
          <button value="cancel" type="submit" style="padding:0.4rem 0.75rem">Cancel</button>
          <button value="ok" type="submit" style="padding:0.4rem 0.75rem">Continue</button>
        </div>
      </form>`
    document.body.appendChild(dlg)

    const cleanup = (value: string | null) => {
      dlg.close()
      dlg.remove()
      resolve(value)
    }

    dlg.addEventListener('cancel', (e) => {
      e.preventDefault()
      cleanup(null)
    })
    dlg.querySelector('form')?.addEventListener('submit', (e) => {
      e.preventDefault()
      const submitter = (e as SubmitEvent).submitter as HTMLButtonElement | null
      if (submitter?.value === 'cancel') {
        cleanup(null)
        return
      }
      const input = dlg.querySelector('input[name="pw"]') as HTMLInputElement
      const pw = input?.value ?? ''
      input.value = ''
      if (!pw) {
        cleanup(null)
        return
      }
      if (pw.length > SUDO_PASSWORD_MAX) {
        cleanup(null)
        return
      }
      cleanup(pw)
    })
    dlg.showModal()
  })
}

function liveLog() {
  // useState is safe outside setup in Nuxt
  return useStackrLiveLog()
}

function handleStreamEvent(
  ev: StreamEvent,
  collected: string[],
): { done?: StackrActionResult; fail?: string } | null {
  if (ev.type === 'line') {
    const text = ev.text ?? ''
    collected.push(text)
    liveLog().append(text)
    return null
  }
  if (ev.type === 'done') {
    const output = (ev.output || collected.join('\n')).trim()
    if (!ev.ok) {
      return { fail: output || 'stackr failed' }
    }
    return { done: { ok: true, output, args: ev.args || [] } }
  }
  if (ev.type === 'error') {
    return { fail: ev.message || 'stackr failed' }
  }
  return null
}

/** Mutate over WebSocket `/ws/run` with live line events. */
function stackrMutateWs(
  args: string[],
  sudoPassword?: string,
): Promise<StackrActionResult> {
  return new Promise((resolve, reject) => {
    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:'
    const ws = new WebSocket(`${proto}//${location.host}/ws/run`)
    const collected: string[] = []
    let settled = false
    let password = sudoPassword ?? ''

    const finish = (err?: string, result?: StackrActionResult) => {
      if (settled) return
      settled = true
      password = ''
      try {
        ws.close()
      }
      catch {
        /* ignore */
      }
      if (err) reject(new Error(err))
      else if (result) resolve(result)
      else reject(new Error('stackr failed'))
    }

    ws.addEventListener('open', () => {
      const payload: { type: string; args: string[]; sudoPassword?: string } = {
        type: 'run',
        args,
      }
      if (password) payload.sudoPassword = password
      ws.send(JSON.stringify(payload))
      password = ''
      if (payload.sudoPassword) payload.sudoPassword = ''
    })

    ws.addEventListener('message', (e) => {
      let ev: StreamEvent
      try {
        ev = JSON.parse(String(e.data)) as StreamEvent
      }
      catch {
        finish('invalid stream event')
        return
      }
      const r = handleStreamEvent(ev, collected)
      if (!r) return
      if (r.fail) finish(r.fail)
      else if (r.done) finish(undefined, r.done)
    })

    ws.addEventListener('error', () => {
      finish('websocket failed')
    })

    ws.addEventListener('close', () => {
      if (!settled) finish('websocket closed')
    })
  })
}

/** SSE fallback via GET `/api/run-stream` (sudo in `x-stackr-sudo`, never logged). */
async function stackrMutateSse(
  args: string[],
  sudoPassword?: string,
): Promise<StackrActionResult> {
  const url = `/api/run-stream?args=${encodeURIComponent(JSON.stringify(args))}`
  const headers: Record<string, string> = {}
  let password = sudoPassword ?? ''
  if (password) headers['x-stackr-sudo'] = password
  password = ''

  const res = await fetch(url, { headers })
  if (headers['x-stackr-sudo']) headers['x-stackr-sudo'] = ''
  if (!res.ok || !res.body) {
    throw new Error(res.statusText || 'SSE stream failed')
  }

  const collected: string[] = []
  const reader = res.body.getReader()
  const dec = new TextDecoder()
  let buf = ''

  while (true) {
    const { done, value } = await reader.read()
    if (done) break
    buf += dec.decode(value, { stream: true })
    let sep = buf.indexOf('\n\n')
    while (sep >= 0) {
      const block = buf.slice(0, sep)
      buf = buf.slice(sep + 2)
      const dataLine = block.split('\n').find(l => l.startsWith('data:'))
      if (dataLine) {
        const json = dataLine.replace(/^data:\s?/, '')
        let ev: StreamEvent
        try {
          ev = JSON.parse(json) as StreamEvent
        }
        catch {
          throw new Error('invalid SSE event')
        }
        const r = handleStreamEvent(ev, collected)
        if (r?.fail) throw new Error(r.fail)
        if (r?.done) return r.done
      }
      sep = buf.indexOf('\n\n')
    }
  }
  throw new Error('SSE stream ended without done')
}

export async function stackrAction(
  args: string[],
  opts: { dryRun?: boolean; confirm?: string; sudoPassword?: string } = {},
): Promise<StackrActionResult | null> {
  if (opts.confirm && !window.confirm(opts.confirm)) {
    return null
  }
  const body: { args: string[]; dryRun: boolean; sudoPassword?: string } = {
    args,
    dryRun: opts.dryRun === true,
  }
  if (opts.sudoPassword != null && opts.sudoPassword !== '') {
    body.sudoPassword = opts.sudoPassword
  }
  try {
    return await $fetch<StackrActionResult>('/api/run', {
      method: 'POST',
      body,
    })
  }
  finally {
    // encourage GC of password copy on the body object
    if (body.sudoPassword) body.sudoPassword = ''
  }
}

/**
 * Mutating run with live output: WebSocket → SSE → POST fallback.
 * Plan/dry-run still uses POST `/api/run`.
 */
export async function stackrMutateLive(
  args: string[],
  sudoPassword?: string,
): Promise<StackrActionResult> {
  const log = liveLog()
  log.start(args.join(' '))
  try {
    try {
      return await stackrMutateWs(args, sudoPassword)
    }
    catch {
      /* try SSE */
    }
    try {
      return await stackrMutateSse(args, sudoPassword)
    }
    catch {
      /* POST fallback (no live lines beyond start marker) */
    }
    const res = await stackrAction(args, { sudoPassword })
    if (!res) throw new Error('cancelled')
    if (res.output) {
      for (const line of res.output.split('\n')) log.append(line)
    }
    return res
  }
  finally {
    log.stop()
  }
}

/**
 * Dry-run → confirm → optional sudo password → real run.
 * Use for all mutating actions that can include sudo apps.
 */
export async function stackrRun(
  args: string[],
  opts: { withPlan?: boolean; confirmLabel?: string } = {},
): Promise<StackrActionResult | null> {
  const withPlan = opts.withPlan !== false
  let sudoPassword: string | undefined

  if (withPlan) {
    const preview = await stackrAction(args, { dryRun: true })
    if (!preview) return null
    const label = opts.confirmLabel || `stackr ${args.join(' ')}`
    if (!window.confirm(`Plan for ${label}:\n\n${(preview.output || '(empty plan)').slice(0, 1500)}\n\nRun it?`)) {
      return null
    }
    const apps = parseSudoApps(preview.output || '')
    if (apps.length) {
      const pw = await promptSudoPassword(apps)
      if (pw === null) return null
      sudoPassword = pw
    }
  }
  else {
    if (!window.confirm(`Run stackr ${args.join(' ')}?`)) {
      return null
    }
    // Still probe the plan for sudo_apps so password-sudo apps work without a plan UI.
    const preview = await stackrAction(args, { dryRun: true })
    if (preview) {
      const apps = parseSudoApps(preview.output || '')
      if (apps.length) {
        const pw = await promptSudoPassword(apps)
        if (pw === null) return null
        sudoPassword = pw
      }
    }
  }

  try {
    return await stackrMutateLive(args, sudoPassword)
  }
  finally {
    sudoPassword = undefined
  }
}
