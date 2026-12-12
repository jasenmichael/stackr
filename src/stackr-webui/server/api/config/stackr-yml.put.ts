import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { stackrDir } from '../../utils/stackr'
import { parseStackrYml } from '../../utils/settingsParse'

/** User-edited stackr.yml. CLI writes surgical `skills:` and init `providers:` blocks; UI saves intentional full-file edits. */
export default defineEventHandler(async (event) => {
  const body = await readBody<{ raw?: string }>(event).catch(() => ({}))
  if (typeof body.raw !== 'string') {
    throw createError({ statusCode: 400, statusMessage: 'raw yaml required' })
  }
  const parsed = parseStackrYml(body.raw)
  if (parsed.unknown.length) {
    throw createError({
      statusCode: 400,
      statusMessage: `unknown keys: ${parsed.unknown.join(', ')}`,
    })
  }
  const path = join(stackrDir(), 'stackr.yml')
  writeFileSync(path, body.raw.endsWith('\n') ? body.raw : `${body.raw}\n`, 'utf8')
  return { ok: true, path, effective: parsed.values, skills: parsed.skills }
})
