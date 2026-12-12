import {
  ensureLocalToken,
  requiresLocalAuth,
  validateLocalHeaders,
} from '../utils/localAuth'

/** Authenticate every browser-facing mutation before route code can run. */
export default defineEventHandler((event) => {
  const path = getRequestURL(event).pathname
  const method = getMethod(event)
  if (!requiresLocalAuth(path, method)) return

  const error = validateLocalHeaders(
    new Headers(getRequestHeaders(event) as HeadersInit),
    ensureLocalToken(),
    true,
  )
  if (error) {
    throw createError({ statusCode: 403, statusMessage: error })
  }
})
