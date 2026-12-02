import { execFile, spawn, type ChildProcess } from 'node:child_process'
import { promisify } from 'node:util'
import { accessSync, constants } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

/** Split stream chunks into complete lines (no trailing newline on emitted text). */
export function createLineBuffer(onLine: (line: string) => void) {
  let buf = ''
  return {
    push(chunk: string) {
      if (!chunk) return
      buf += chunk
      let i = buf.indexOf('\n')
      while (i >= 0) {
        const line = buf.slice(0, i)
        buf = buf.slice(i + 1)
        onLine(line.endsWith('\r') ? line.slice(0, -1) : line)
        i = buf.indexOf('\n')
      }
    },
    flush() {
      if (!buf) return
      const line = buf.endsWith('\r') ? buf.slice(0, -1) : buf
      buf = ''
      if (line) onLine(line)
    },
  }
}

const run = promisify(execFile)

/** Cap sudo password length (DoS / accidental paste). Never logged. */
export const SUDO_PASSWORD_MAX = 512

/** Redact a secret from captured process output. */
export function scrubSecret(text: string, secret: string): string {
  if (!secret) return text
  return text.split(secret).join('[redacted]')
}

/** `sudo_apps` from a dry-run plan (JSON or text `sudo: a, b` line). */
export function parseSudoApps(output: string): string[] {
  try {
    const j = JSON.parse(extractJson(output)) as { sudo_apps?: unknown }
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

function existsExec(p: string): boolean {
  try {
    accessSync(p, constants.X_OK)
    return true
  }
  catch {
    return false
  }
}

/** Resolve the stackr CLI for server routes (dev + release). */
export function stackrBin(): string {
  const fromEnv = process.env.STACKR_BIN?.trim()
  if (fromEnv && existsExec(fromEnv)) return fromEnv

  const local = join(homedir(), '.local', 'bin', 'stackr')
  if (existsExec(local)) return local

  // src/stackr-webui → repo root → build/stackr/{debug,release}/stackr
  const here = dirname(fileURLToPath(import.meta.url))
  const webuiRoot = resolve(here, '../..')
  const repo = resolve(webuiRoot, '../..')
  for (const rel of ['build/stackr/debug/stackr', 'build/stackr/release/stackr']) {
    const p = join(repo, rel)
    if (existsExec(p)) return p
  }

  return 'stackr'
}

export function stackrDir(): string {
  return process.env.STACKR_DIR || join(homedir(), '.stackr')
}

export type StackrResult = {
  ok: boolean
  stdout: string
  stderr: string
  code: number | null
  bin: string
}

/** Pull the first top-level JSON value out of mixed CLI stdout (notices + JSON). */
export function extractJson(text: string): string {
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

export async function stackr(
  args: string[],
  opts: { timeoutMs?: number } = {},
): Promise<StackrResult> {
  const bin = stackrBin()
  const dir = stackrDir()
  try {
    const { stdout, stderr } = await run(bin, ['--dir', dir, ...args], {
      // list/doctor probe PATH and can take a while on a full ~/.stackr.
      timeout: opts.timeoutMs ?? 120_000,
      maxBuffer: 10 * 1024 * 1024,
      env: {
        ...process.env,
        STACKR_DIR: dir,
        NO_COLOR: '1',
      },
    })
    return { ok: true, stdout: stdout ?? '', stderr: stderr ?? '', code: 0, bin }
  }
  catch (e: unknown) {
    const err = e as {
      code?: string
      status?: number
      stdout?: string
      stderr?: string
      message?: string
    }
    if (err.code === 'ENOENT') {
      return {
        ok: false,
        stdout: '',
        stderr: `stackr not found (tried STACKR_BIN, ~/.local/bin/stackr, build/stackr/*/stackr, PATH). Set STACKR_BIN or build the CLI.`,
        code: null,
        bin,
      }
    }
    const stdout = err.stdout ?? ''
    const stderr = (err.stderr || err.message || String(e)).trim()
    // Prefer JSON on stdout even when the process exited non-zero / timed out mid-print.
    if (stdout.trim().startsWith('[') || stdout.trim().startsWith('{')) {
      return {
        ok: true,
        stdout,
        stderr,
        code: typeof err.status === 'number' ? err.status : 1,
        bin,
      }
    }
    return {
      ok: false,
      stdout,
      stderr,
      code: typeof err.status === 'number' ? err.status : 1,
      bin,
    }
  }
}

export type MutateLine = { stream: 'stdout' | 'stderr'; text: string }

export type MutateOpts = {
  timeoutMs?: number
  sudoPassword?: string
  /** Called for each complete line (password already scrubbed). */
  onLine?: (line: MutateLine) => void
  /** Optional abort: kill child when signal fires. */
  signal?: AbortSignal
}

/**
 * Mutating run with optional sudo password handshake (same as stackr-gui).
 * Sets STACKR_SUDO_PASSWORD_STDIN=1; on `sudo needed:` writes one password line to stdin.
 * Password is never returned or appended to stdout/stderr in the result.
 */
export function stackrMutate(
  args: string[],
  opts: MutateOpts = {},
): Promise<StackrResult> {
  const bin = stackrBin()
  const dir = stackrDir()
  const timeoutMs = opts.timeoutMs ?? 600_000
  let password = opts.sudoPassword ?? ''
  if (password.length > SUDO_PASSWORD_MAX) {
    return Promise.resolve({
      ok: false,
      stdout: '',
      stderr: 'sudo password too long',
      code: 1,
      bin,
    })
  }
  // Keep for scrubbing after feed clears `password`.
  const scrubWith = password
  const onLine = opts.onLine

  return new Promise((resolve) => {
    let child: ChildProcess
    try {
      child = spawn(bin, ['--dir', dir, ...args], {
        env: {
          ...process.env,
          STACKR_DIR: dir,
          NO_COLOR: '1',
          STACKR_SUDO_PASSWORD_STDIN: '1',
        },
        stdio: ['pipe', 'pipe', 'pipe'],
      })
    }
    catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e)
      resolve({ ok: false, stdout: '', stderr: msg, code: 1, bin })
      return
    }

    let stdout = ''
    let stderr = ''
    let fed = false
    let settled = false

    const outBuf = createLineBuffer((text) => {
      onLine?.({ stream: 'stdout', text: scrubSecret(text, scrubWith) })
    })
    const errBuf = createLineBuffer((text) => {
      onLine?.({ stream: 'stderr', text: scrubSecret(text, scrubWith) })
    })

    const timer = setTimeout(() => {
      try {
        child.kill('SIGKILL')
      }
      catch {
        /* ignore */
      }
      finish(false, null, 'stackr timed out')
    }, timeoutMs)

    function onAbort() {
      try {
        child.kill('SIGTERM')
      }
      catch {
        /* ignore */
      }
    }
    if (opts.signal) {
      if (opts.signal.aborted) onAbort()
      else opts.signal.addEventListener('abort', onAbort, { once: true })
    }

    function finish(ok: boolean, code: number | null, extraErr = '') {
      if (settled) return
      settled = true
      clearTimeout(timer)
      opts.signal?.removeEventListener('abort', onAbort)
      password = ''
      outBuf.flush()
      errBuf.flush()
      const err = scrubSecret([stderr, extraErr].filter(Boolean).join('\n').trim(), scrubWith)
      resolve({
        ok,
        stdout: scrubSecret(stdout, scrubWith),
        stderr: err,
        code,
        bin,
      })
    }

    child.stdout?.on('data', (buf: Buffer) => {
      const chunk = buf.toString()
      stdout += chunk
      outBuf.push(chunk)
    })
    child.stderr?.on('data', (buf: Buffer) => {
      const chunk = buf.toString()
      stderr += chunk
      errBuf.push(chunk)
      if (!fed && /(?:^|\n)sudo needed:\s*\S+/m.test(stderr)) {
        fed = true
        if (!password) {
          try {
            child.kill('SIGTERM')
          }
          catch {
            /* ignore */
          }
          finish(
            false,
            1,
            'sudo password required (plan listed sudo apps). Re-run and enter your password when prompted.',
          )
          return
        }
        try {
          child.stdin?.write(`${password}\n`)
        }
        catch {
          finish(false, 1, 'failed to send sudo password')
          return
        }
        finally {
          password = ''
        }
      }
    })
    child.on('error', (e) => {
      const msg = e.message || String(e)
      if ((e as NodeJS.ErrnoException).code === 'ENOENT') {
        finish(
          false,
          null,
          `stackr not found (tried STACKR_BIN, ~/.local/bin/stackr, build/stackr/*/stackr, PATH). Set STACKR_BIN or build the CLI.`,
        )
        return
      }
      finish(false, 1, msg)
    })
    child.on('close', (code) => {
      const c = typeof code === 'number' ? code : 1
      const hasJson
        = stdout.trim().startsWith('[') || stdout.trim().startsWith('{')
      // Prefer JSON on stdout even when non-zero (same as stackr()).
      if (c === 0) {
        finish(true, c)
        return
      }
      if (hasJson) {
        finish(true, c)
        return
      }
      finish(false, c)
    })
  })
}
