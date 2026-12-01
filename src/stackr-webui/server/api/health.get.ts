import { stackrBin, stackrDir } from '../utils/stackr'

export default defineEventHandler(() => ({
  ok: true,
  bin: stackrBin(),
  dir: stackrDir(),
}))
