/** Client helpers for the surgical `providers:` block in stackr.yml. */

export type ProvidersPrefs = {
  enabled: string[]
  prefer: string[]
  allow_sudo: string[]
  min_trust: string
}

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
