import { extractJson, stackr } from '../../utils/stackr'
import { parseSearchHits, validSearchQuery } from '../../utils/packageSearch'

/** Read-only `stackr --json search <q>`. Host-gated like every request; no token needed. */
export default defineEventHandler(async (event) => {
  const q = String(getQuery(event).q ?? '').trim()
  if (!validSearchQuery(q)) {
    return { ok: false, query: q, hits: [], error: 'Use a package name: letters, digits, and . _ + @ / - (no leading dash or dot).' }
  }
  // Registry lookups (npm, cargo, nix…) can take a while on a cold cache.
  const r = await stackr(['--json', 'search', q], { timeoutMs: 90_000 })
  if (!r.ok) {
    return { ok: false, query: q, hits: [], error: r.stderr || 'search failed' }
  }
  try {
    return { ok: true, query: q, hits: parseSearchHits(JSON.parse(extractJson(r.stdout))), error: null }
  }
  catch (e) {
    return { ok: false, query: q, hits: [], error: e instanceof Error ? e.message : String(e) }
  }
})
