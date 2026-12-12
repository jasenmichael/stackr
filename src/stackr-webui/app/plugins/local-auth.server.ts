import { ensureLocalToken } from '../../server/utils/localAuth'

/** Serialize the per-boot token into the same-origin SSR payload, never a public API. */
export default defineNuxtPlugin(() => {
  useState<string>('stackr-local-token', ensureLocalToken)
})
