/** Mirror stackr-gui setup.rs: candidates, selection diff, argv. */

export type AppRow = Record<string, unknown>

export function isCandidate(row: AppRow): boolean {
  return row.valid !== false && row.platform_ok !== false
}

export function currentSelection(apps: AppRow[]): Set<string> {
  return new Set(
    apps.filter(a => isCandidate(a) && a.enabled === true).map(a => String(a.id)),
  )
}

export function groups(apps: AppRow[]): Array<{ cat: string; rows: AppRow[] }> {
  const cands = apps.filter(isCandidate).slice()
  const cat = (r: AppRow) => {
    const c = String(r.category ?? '').trim()
    return c || 'other'
  }
  cands.sort((a, b) => {
    const ca = cat(a)
    const cb = cat(b)
    if (ca !== cb) return ca.localeCompare(cb)
    return String(a.id).localeCompare(String(b.id))
  })
  const out: Array<{ cat: string; rows: AppRow[] }> = []
  for (const row of cands) {
    const c = cat(row)
    const last = out[out.length - 1]
    if (last && last.cat === c) last.rows.push(row)
    else out.push({ cat: c, rows: [row] })
  }
  return out
}

export type SetupDiff = {
  enable: string[]
  disable: string[]
  uninstall: string[]
}

export function diff(apps: AppRow[], selection: Set<string>): SetupDiff {
  const d: SetupDiff = { enable: [], disable: [], uninstall: [] }
  for (const row of apps.filter(isCandidate)) {
    const id = String(row.id)
    const selected = selection.has(id)
    if (selected && row.enabled !== true) d.enable.push(id)
    else if (!selected && row.enabled === true) {
      d.disable.push(id)
      if (row.installed === true) d.uninstall.push(id)
    }
  }
  d.enable.sort()
  d.disable.sort()
  d.uninstall.sort()
  return d
}

export function isEmptyDiff(d: SetupDiff): boolean {
  return d.enable.length === 0 && d.disable.length === 0
}

export function setupArgs(selection: Set<string>, purge: Set<string>, d: SetupDiff): string[] {
  const apps = [...selection].sort().join(',')
  const args = ['setup', '--apps', apps]
  const purges = [...purge].filter(id => d.uninstall.includes(id)).sort()
  if (purges.length) {
    args.push('--purge', purges.join(','))
  }
  return args
}
