/** One `stackr --json search` hit (pkgsearch::SearchHit, kebab-case keys). */
export type PackageHit = {
  name: string
  provider: string
  version?: string
  description?: string
  managerInstalled: boolean
  kind: 'registry' | 'recipe'
}

const QUERY = /^[A-Za-z0-9@][A-Za-z0-9._+@/-]{0,99}$/

/** Package-name style query: no leading dash, no spaces or shell metacharacters. */
export function validSearchQuery(q: unknown): q is string {
  return typeof q === 'string' && QUERY.test(q)
}

export function parseSearchHits(raw: unknown): PackageHit[] {
  if (!Array.isArray(raw)) return []
  const hits: PackageHit[] = []
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue
    const h = item as Record<string, unknown>
    if (typeof h.name !== 'string' || typeof h.provider !== 'string') continue
    hits.push({
      name: h.name,
      provider: h.provider,
      version: typeof h.version === 'string' ? h.version : undefined,
      description: typeof h.description === 'string' ? h.description : undefined,
      managerInstalled: h['manager-installed'] === true || h.manager_installed === true,
      kind: h.kind === 'recipe' ? 'recipe' : 'registry',
    })
  }
  return hits
}
