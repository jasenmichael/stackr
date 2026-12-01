import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { accessSync, constants } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const run = promisify(execFile)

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
