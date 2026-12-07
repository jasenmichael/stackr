/** Human source label — matches stackr-gui `source_label`. */
export function sourceLabel(source: unknown): string {
  if (!source || typeof source !== 'object') return source == null ? '' : String(source)
  const o = source as Record<string, unknown>
  const kind = String(o.type || 'unknown')
  const extra = o.package ?? o.repo ?? o.url
  return extra != null ? `${kind} ${extra}` : kind
}

export function cmdText(v: unknown): string | null {
  if (!v || typeof v !== 'object') return null
  const o = v as Record<string, unknown>
  if (typeof o.script === 'string') return o.script
  if (o.kind === 'github-install' && o.repo) return `github-install ${o.repo}`
  if (typeof o.kind === 'string') return String(o.kind)
  return null
}

export function infoLines(info: Record<string, unknown> | null | undefined): Array<[string, string]> {
  if (!info) return []
  const fm = (info.frontmatter || {}) as Record<string, unknown>
  const resolved = (info.resolved || {}) as Record<string, unknown>
  const lines: Array<[string, string]> = []
  if (info.file) lines.push(['file', String(info.file)])
  if (fm.source) lines.push(['source', sourceLabel(fm.source)])
  if (Array.isArray(fm.depends) && fm.depends.length) {
    lines.push(['depends', fm.depends.map(String).join(', ')])
  }
  if (Array.isArray(fm.exposes) && fm.exposes.length) {
    lines.push([
      'exposes',
      fm.exposes
        .map((x: unknown) => {
          if (typeof x === 'string') return x
          if (x && typeof x === 'object') {
            const o = x as Record<string, unknown>
            const kind = typeof o.kind === 'string' ? o.kind : ''
            if (kind === 'cli' || kind === 'gui') {
              const name = typeof o.name === 'string' ? o.name : '?'
              return kind === 'gui' ? `${name} (gui)` : name
            }
            const svc =
              (typeof o.service === 'string' && o.service) ||
              (typeof o.id === 'string' && o.id) ||
              '?'
            return kind ? `${kind}:${svc}` : String(x)
          }
          return String(x)
        })
        .join(', '),
    ])
  }
  if (Array.isArray(fm.services) && fm.services.length) {
    lines.push([
      'services',
      fm.services.map((s: unknown) => {
        const o = s as Record<string, unknown>
        const id = String(o.id || '?')
        const label = o.label != null ? String(o.label) : id
        const kind = String(o.type || 'service')
        const port = typeof o.port === 'number' ? `, :${o.port}` : ''
        return `${label} (${kind}${port})`
      }).join(', '),
    ])
  }
  lines.push(['sudo', fm.sudo ? 'yes' : 'no'])
  for (const key of ['install', 'update', 'uninstall', 'purge'] as const) {
    const t = cmdText(resolved[key])
    if (t) lines.push([key, t])
  }
  if (typeof fm.pre_install === 'string' && fm.pre_install) {
    lines.push(['pre install', fm.pre_install])
  }
  if (typeof fm.setup === 'string' && fm.setup) {
    lines.push(['setup', fm.setup])
  }
  if (typeof fm.post_install === 'string' && fm.post_install) {
    lines.push(['post install', fm.post_install])
  }
  if (Array.isArray(fm.env) && fm.env.length) {
    lines.push(['env', fm.env.map(String).join(' · ')])
  }
  return lines
}
