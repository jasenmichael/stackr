export async function stackrAction(args: string[], opts: { dryRun?: boolean; confirm?: string } = {}) {
  if (opts.confirm && !window.confirm(opts.confirm)) {
    return null
  }
  return await $fetch<{ ok: boolean; output: string; args: string[] }>('/api/run', {
    method: 'POST',
    body: { args, dryRun: opts.dryRun === true },
  })
}
