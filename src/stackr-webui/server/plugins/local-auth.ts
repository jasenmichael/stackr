import { ensureLocalToken } from '../utils/localAuth'

/** Create a fresh local control-plane token before accepting mutate requests. */
export default defineNitroPlugin(() => {
  ensureLocalToken()
})
