import { checkLocalRequest, ensureLocalToken } from '../utils/localAuth'

/**
 * Gate every request before route code or SSR runs: loopback Host + same-origin
 * on all requests, bearer token on mutates / WebSocket / SSE.
 */
export default defineEventHandler((event) => {
  const error = checkLocalRequest(
    getRequestURL(event).pathname,
    getMethod(event),
    new Headers(getRequestHeaders(event) as HeadersInit),
    ensureLocalToken(),
  )
  if (error) {
    throw createError({ statusCode: 403, statusMessage: error })
  }
})
