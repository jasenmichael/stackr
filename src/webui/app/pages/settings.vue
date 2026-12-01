<script setup lang="ts">
const refreshAll = inject('stackrRefresh') as () => Promise<void>
const { data, refresh, pending } = await useFetch('/api/settings')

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
    await Promise.all([refresh(), refreshAll()])
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}

const effective = computed(() => data.value?.settings?.effective ?? {})
</script>

<template>
  <div>
    <header class="header">
      <h1>Settings</h1>
      <p>Directory, global stackr.yml, config paths, and the CLI. Same surfaces as the desktop window.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <button type="button" class="btn" :disabled="pending" @click="refresh()">
          Refresh
        </button>
        <span v-if="note" class="muted" style="font-size: 0.85rem">{{ note }}</span>
      </div>

      <div v-if="data && data.ok === false" class="err">
        {{ data.error }}
      </div>

      <div class="card">
        <div class="muted" style="font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.04em">
          Stack directory
        </div>
        <div style="margin-top: 0.35rem">
          <code>{{ data?.dir || '—' }}</code>
        </div>
        <div class="muted" style="margin-top: 0.5rem; font-size: 0.85rem">
          Set <code>STACKR_DIR</code> on the process that runs the web UI.
        </div>
      </div>

      <div class="card">
        <strong>stackr CLI</strong>
        <div style="margin-top: 0.5rem">
          <code>{{ data?.bin || '—' }}</code>
        </div>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.9rem">
          Check or update the CLI. This page is the web UI; a CLI release does not replace it.
        </div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button type="button" class="btn" :disabled="!!busy" @click="act('check', ['check', 'stackr'])">
            {{ busy === 'check' ? '…' : 'Check stackr' }}
          </button>
          <button type="button" class="btn primary" :disabled="!!busy" @click="act('update', ['update', 'stackr'], true)">
            {{ busy === 'update' ? '…' : 'Update stackr' }}
          </button>
        </div>
      </div>

      <div class="card">
        <strong>Global settings</strong>
        <span class="pill" style="margin-left: 0.5rem">{{ data?.settings?.exists ? 'stackr.yml' : 'defaults' }}</span>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          {{ data?.settings?.note || 'stackr never writes stackr.yml — edit the file yourself.' }}
        </div>
        <div class="settings-grid" style="margin-top: 0.75rem">
          <div v-for="(val, key) in effective" :key="String(key)" class="settings-row">
            <span class="muted">{{ key }}</span>
            <code>{{ val === null || val === undefined ? '—' : val }}</code>
          </div>
        </div>
        <div v-if="data?.settings?.path" class="muted" style="margin-top: 0.75rem; font-size: 0.85rem">
          File: <code>{{ data.settings.path }}</code>
        </div>
        <pre v-if="data?.settings?.raw" class="plan-box">{{ data.settings.raw }}</pre>
      </div>

      <div class="card">
        <strong>Config paths</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem; margin-bottom: 0.75rem">
          Apps recipes under <code>apps/</code>. Per-app overrides under <code>config/apps/</code>.
          Host services under <code>services/</code>. Package flat configs beside <code>stackr.yml</code>.
        </div>
        <div v-for="p in (data?.paths ?? [])" :key="p.rel" class="settings-row">
          <code>{{ p.rel }}</code>
          <span class="pill" :class="p.exists ? 'on' : ''">{{ p.exists ? 'present' : 'missing' }}</span>
        </div>
      </div>

      <div class="card muted" style="font-size: 0.9rem">
        <div>
          <strong>Preferred editor</strong> lives in the desktop window
          (<code>~/.config/stackr-gui/settings.json</code>) and opens recipe / user-config / service.yml files there.
        </div>
        <div style="margin-top: 0.5rem">
          <strong>Prod</strong> — curl / cargo / npm put bins on <code>PATH</code>.
          <strong> Dev</strong> — <code>cargo run -p stackr-cli -- webui</code> from the project dir only.
        </div>
      </div>
    </div>
  </div>
</template>
