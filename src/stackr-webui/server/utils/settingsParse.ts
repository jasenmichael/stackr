/** Defaults match stackr-core `Settings::default` (SPEC §3). */
export const SETTINGS_DEFAULTS: Record<string, string | number | boolean | null> = {
  shell: 'bash',
  jobs: 8,
  check_ttl: '6h',
  github_token_env: 'GITHUB_TOKEN',
  path_refresh_timeout: '10s',
  step_timeout: '1h',
  require_checksum: null,
}

/** Defaults match stackr-core `ProviderSettings::default` before host filtering. */
export const PROVIDERS_DEFAULTS: ProvidersPrefs = {
  enabled: [
    'script',
    'npm',
    'cargo',
    'github-release',
    'nix',
    'repo',
    'appimage',
    'deb',
    'flatpak',
  ],
  prefer: [],
  allow_sudo: [],
  min_trust: 'untrusted',
}

export type ProvidersPrefs = {
  enabled: string[]
  prefer: string[]
  allow_sudo: string[]
  min_trust: string
}

const KNOWN = new Set(Object.keys(SETTINGS_DEFAULTS))
const PROVIDER_KEYS = new Set(['enabled', 'prefer', 'allow_sudo', 'min_trust'])

/** Tiny key: value YAML for stackr.yml (scalars plus `skills:`, `packages:` and `providers:` blocks). */
export function parseStackrYml(text: string): {
  values: Record<string, string | number | boolean | null>
  unknown: string[]
  skills: string[]
  packages: string[]
  providers: ProvidersPrefs
} {
  const values: Record<string, string | number | boolean | null> = { ...SETTINGS_DEFAULTS }
  const unknown: string[] = []
  const skills: string[] = []
  const packages: string[] = []
  const providers: ProvidersPrefs = {
    enabled: [...PROVIDERS_DEFAULTS.enabled],
    prefer: [...PROVIDERS_DEFAULTS.prefer],
    allow_sudo: [...PROVIDERS_DEFAULTS.allow_sudo],
    min_trust: PROVIDERS_DEFAULTS.min_trust,
  }
  let inSkills = false
  let inPackages = false
  let inProviders = false
  let sawProviders = false
  for (const raw of text.split('\n')) {
    const trimmed = raw.replace(/#.*$/, '')
    const indent = trimmed.match(/^ */)?.[0].length ?? 0
    const line = trimmed.trim()
    if (!line) continue

    if (indent === 0) {
      inSkills = false
      inPackages = false
      inProviders = false
      const m = line.match(/^([A-Za-z0-9_]+)\s*:\s*(.*)$/)
      if (!m) continue
      const key = m[1]
      let val = m[2].trim()
      if ((val.startsWith('"') && val.endsWith('"')) || (val.startsWith("'") && val.endsWith("'"))) {
        val = val.slice(1, -1)
      }
      if (key === 'skills') {
        inSkills = true
        continue
      }
      if (key === 'packages') {
        packages.push(...parseYamlList(val))
        inPackages = true
        continue
      }
      if (key === 'providers') {
        inProviders = true
        sawProviders = true
        providers.enabled = []
        providers.prefer = []
        providers.allow_sudo = []
        providers.min_trust = PROVIDERS_DEFAULTS.min_trust
        continue
      }
      if (!KNOWN.has(key)) {
        unknown.push(key)
        continue
      }
      if (key === 'jobs') {
        const n = Number.parseInt(val, 10)
        values.jobs = Number.isFinite(n) ? Math.max(1, n) : SETTINGS_DEFAULTS.jobs
      }
      else if (key === 'require_checksum') {
        values.require_checksum = val === 'true' ? true : val === 'false' ? false : null
      }
      else {
        values[key] = val || SETTINGS_DEFAULTS[key]
      }
      continue
    }

    if (inSkills && indent >= 2 && line.startsWith('- ')) {
      const item = unquote(line.slice(2).trim())
      if (item) skills.push(item)
      continue
    }

    if (inPackages && indent >= 2 && line.startsWith('- ')) {
      const item = unquote(line.slice(2).trim())
      if (item) packages.push(item)
      continue
    }

    if (inProviders && indent >= 2) {
      const m = line.match(/^([A-Za-z0-9_]+)\s*:\s*(.*)$/)
      if (!m) continue
      const key = m[1]
      if (!PROVIDER_KEYS.has(key)) {
        unknown.push(`providers.${key}`)
        continue
      }
      const rawVal = m[2].trim()
      if (key === 'min_trust') {
        providers.min_trust = unquote(rawVal) || PROVIDERS_DEFAULTS.min_trust
        continue
      }
      const list = parseYamlList(rawVal)
      if (key === 'enabled') providers.enabled = list
      else if (key === 'prefer') providers.prefer = list
      else if (key === 'allow_sudo') providers.allow_sudo = list
    }
  }
  if (!sawProviders) {
    providers.enabled = [...PROVIDERS_DEFAULTS.enabled]
    providers.prefer = [...PROVIDERS_DEFAULTS.prefer]
    providers.allow_sudo = [...PROVIDERS_DEFAULTS.allow_sudo]
    providers.min_trust = PROVIDERS_DEFAULTS.min_trust
  }
  return { values, unknown, skills, packages, providers }
}

/** Format the surgical `providers:` block (same shape as stackr init). */
export function formatProvidersBlock(providers: ProvidersPrefs): string {
  const list = (items: string[]) => `[${items.join(', ')}]`
  return [
    'providers:',
    `  enabled: ${list(providers.enabled)}`,
    `  prefer: ${list(providers.prefer)}`,
    `  allow_sudo: ${list(providers.allow_sudo)}`,
    `  min_trust: ${providers.min_trust || 'untrusted'}`,
    '',
  ].join('\n')
}

/** Replace or append the top-level `providers:` block; keep every other byte. */
export function replaceProvidersBlock(raw: string, providers: ProvidersPrefs): string {
  const block = formatProvidersBlock(providers).trimEnd()
  const lines = raw.replace(/\r\n/g, '\n').split('\n')
  let start = -1
  let end = -1
  for (let i = 0; i < lines.length; i++) {
    const trimmed = lines[i].replace(/#.*$/, '')
    const indent = trimmed.match(/^ */)?.[0].length ?? 0
    const line = trimmed.trim()
    if (start < 0) {
      if (indent === 0 && /^providers\s*:/.test(line)) start = i
      continue
    }
    if (indent === 0 && line) {
      end = i
      break
    }
  }
  if (start < 0) {
    const base = raw.trimEnd()
    return `${base}${base ? '\n\n' : ''}${block}\n`
  }
  if (end < 0) end = lines.length
  while (end > start + 1 && !lines[end - 1].trim()) end--
  const next = [...lines.slice(0, start), ...block.split('\n'), ...lines.slice(end)]
  return `${next.join('\n').replace(/\n+$/, '\n')}`
}

function parseYamlList(raw: string): string[] {
  const t = raw.trim()
  if (!t || t === '[]') return []
  if (t.startsWith('[') && t.endsWith(']')) {
    return t
      .slice(1, -1)
      .split(',')
      .map(s => unquote(s.trim()))
      .filter(Boolean)
  }
  return [unquote(t)].filter(Boolean)
}

/** Allowlisted shape for config/apps/<id>.yml. */
export type UserConfigBody = {
  cwd?: string | null
  service_env?: Record<string, string>
  services?: Array<{ id: string; port?: number | null; url?: string | null; cwd?: string | null }>
}

export function userConfigToYaml(body: UserConfigBody): string {
  const lines: string[] = []
  if (body.cwd != null && String(body.cwd).trim()) {
    lines.push(`cwd: ${yamlScalar(String(body.cwd).trim())}`)
  }
  const env = body.service_env || {}
  const envKeys = Object.keys(env).filter(k => k.trim())
  if (envKeys.length) {
    lines.push('service_env:')
    for (const k of envKeys.sort()) {
      lines.push(`  ${k}: ${yamlScalar(env[k] ?? '')}`)
    }
  }
  const svcs = (body.services || []).filter(s => s && s.id)
  if (svcs.length) {
    lines.push('services:')
    for (const s of svcs) {
      lines.push(`  - id: ${yamlScalar(s.id)}`)
      if (s.port != null && Number.isFinite(Number(s.port))) {
        lines.push(`    port: ${Number(s.port)}`)
      }
      if (s.url != null && String(s.url).trim()) {
        lines.push(`    url: ${yamlScalar(String(s.url).trim())}`)
      }
      if (s.cwd != null && String(s.cwd).trim()) {
        lines.push(`    cwd: ${yamlScalar(String(s.cwd).trim())}`)
      }
    }
  }
  return lines.length ? `${lines.join('\n')}\n` : ''
}

function yamlScalar(s: string): string {
  if (/^[\w./~@$+:-]+$/.test(s)) return s
  return JSON.stringify(s)
}

export function parseUserConfigText(text: string): UserConfigBody {
  const out: UserConfigBody = { service_env: {}, services: [] }
  if (!text.trim()) return out
  const lines = text.split('\n')
  let i = 0
  let mode: 'root' | 'env' | 'services' | 'svc' = 'root'
  let cur: { id: string; port?: number | null; url?: string | null; cwd?: string | null } | null = null

  const flush = () => {
    if (cur?.id) out.services!.push(cur)
    cur = null
  }

  while (i < lines.length) {
    const raw = lines[i]
    const trimmed = raw.replace(/#.*$/, '')
    const indent = trimmed.match(/^ */)?.[0].length ?? 0
    const line = trimmed.trim()
    i++
    if (!line) continue

    if (indent === 0) {
      flush()
      mode = 'root'
      const m = line.match(/^([A-Za-z0-9_]+)\s*:\s*(.*)$/)
      if (!m) continue
      if (m[1] === 'cwd') out.cwd = unquote(m[2].trim()) || null
      else if (m[1] === 'service_env') mode = 'env'
      else if (m[1] === 'services') mode = 'services'
    }
    else if (mode === 'env' && indent >= 2) {
      const m = line.match(/^([A-Za-z0-9_]+)\s*:\s*(.*)$/)
      if (m) out.service_env![m[1]] = unquote(m[2].trim())
    }
    else if (mode === 'services' || mode === 'svc') {
      if (line.startsWith('- ')) {
        flush()
        mode = 'svc'
        const rest = line.slice(2).trim()
        const idm = rest.match(/^id:\s*(.*)$/)
        cur = { id: idm ? unquote(idm[1].trim()) : '' }
        if (!idm && rest) {
          // "- id: x" only form supported as first field
        }
      }
      else if (mode === 'svc' && cur) {
        const m = line.match(/^([A-Za-z0-9_]+)\s*:\s*(.*)$/)
        if (!m) continue
        if (m[1] === 'id') cur.id = unquote(m[2].trim())
        else if (m[1] === 'port') {
          const n = Number.parseInt(m[2].trim(), 10)
          cur.port = Number.isFinite(n) ? n : null
        }
        else if (m[1] === 'url') cur.url = unquote(m[2].trim()) || null
        else if (m[1] === 'cwd') cur.cwd = unquote(m[2].trim()) || null
      }
    }
  }
  flush()
  return out
}

function unquote(s: string): string {
  if ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'"))) {
    return s.slice(1, -1)
  }
  return s
}
