<script setup lang="ts">
const health = inject('health') as Ref<{ ok?: boolean; bin?: string; dir?: string } | null>
const refresh = inject('stackrRefresh') as () => Promise<void>

const busy = ref('')
const note = ref('')

async function act(label: string, args: string[], withPlan = false) {
  busy.value = label
  note.value = ''
  try {
    if (withPlan) {
      const preview = await stackrAction(args, { dryRun: true })
      if (!preview) return
      if (!window.confirm(`Plan for stackr ${args.join(' ')}:\n\n${(preview.output || '').slice(0, 1500)}\n\nRun it?`)) {
        return
      }
    }
    else if (!window.confirm(`Run stackr ${args.join(' ')}?`)) {
      return
    }
    const res = await stackrAction(args)
    if (!res) return
    note.value = res.output || `${label} ok`
    await refresh()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}
</script>

<template>
  <div>
    <header class="header">
      <h1>Settings</h1>
      <p>Directory and the stackr CLI. Same checks as the desktop window.</p>
    </header>
    <div class="content">
      <div class="card">
        <div class="muted" style="font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.04em">
          Stack directory
        </div>
        <div style="margin-top: 0.35rem">
          <code>{{ health?.dir || '—' }}</code>
        </div>
        <div class="muted" style="margin-top: 0.5rem; font-size: 0.85rem">
          Set <code>STACKR_DIR</code> on the process that runs the web UI.
        </div>
      </div>

      <div class="card">
        <strong>stackr</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.9rem">
          Check or update the stackr CLI. This page is the web UI; a CLI release does not replace it.
        </div>
        <div style="margin-top: 0.5rem">
          <code>{{ health?.bin || '—' }}</code>
        </div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button
            type="button"
            class="btn"
            :disabled="!!busy"
            @click="act('check', ['check', 'stackr'])"
          >
            {{ busy === 'check' ? '…' : 'Check stackr' }}
          </button>
          <button
            type="button"
            class="btn primary"
            :disabled="!!busy"
            @click="act('update', ['update', 'stackr'], true)"
          >
            {{ busy === 'update' ? '…' : 'Update stackr' }}
          </button>
          <button type="button" class="btn" @click="refresh()">
            Refresh
          </button>
        </div>
        <div v-if="note" class="muted" style="margin-top: 0.5rem; font-size: 0.85rem; white-space: pre-wrap">
          {{ note }}
        </div>
      </div>

      <div class="card muted" style="font-size: 0.9rem">
        <div><strong>Prod</strong> — install with curl, cargo, or npm; bins land on <code>PATH</code>.</div>
        <div style="margin-top: 0.5rem">
          <strong>Dev</strong> — from the project dir only:
          <code>cargo run -p stackr-cli -- webui</code>.
          Checkout builds never put package bins on <code>PATH</code>.
        </div>
      </div>
    </div>
  </div>
</template>
