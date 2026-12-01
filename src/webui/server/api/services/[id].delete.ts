import { existsSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { stackrDir } from '../../utils/stackr'

/** Remove standalone `$STACKR_DIR/services/<id>/`. */
export default defineEventHandler(async (event) => {
  const id = getRouterParam(event, 'id')
  if (!id || !/^[a-z0-9][a-z0-9_-]*$/.test(id)) {
    throw createError({ statusCode: 400, statusMessage: 'invalid service id' })
  }
  if (id === 'mcp-server' || id.includes('/')) {
    throw createError({ statusCode: 400, statusMessage: 'only standalone host services can be deleted here' })
  }
  const dir = join(stackrDir(), 'services', id)
  if (!existsSync(dir)) {
    throw createError({ statusCode: 404, statusMessage: 'service not found' })
  }
  rmSync(dir, { recursive: true, force: true })
  return { ok: true, id, deleted: dir }
})
