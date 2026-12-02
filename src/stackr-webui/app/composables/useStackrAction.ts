/** Cap must match server SUDO_PASSWORD_MAX. */
const SUDO_PASSWORD_MAX = 512

export type StackrActionResult = { ok: boolean; output: string; args: string[] }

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
    return await stackrAction(args, { sudoPassword })
  }
  finally {
    sudoPassword = undefined
  }
}
