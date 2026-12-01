<script setup lang="ts">
const servicesPayload = inject('servicesPayload') as Ref<{
  services?: Array<{ id: string; status: string; running: boolean }>
  ok?: boolean
  error?: string | null
  bin?: string
} | null>
const { data: mcp, refresh: refreshMcp } = await useFetch('/api/mcp-server')
const refreshAll = inject('stackrRefresh') as () => Promise<void>

const busy = ref<string | null>(null)
const note = ref('')
const expanded = ref<string | null>(null)
const detail = ref<{
  path?: string
  exists?: boolean
  raw?: string | null
  status?: string
  note?: string
} | null>(null)

async function act(id: string, action: 'start' | 'stop') {
  busy.value = id
  note.value = ''
  try {
    await $fetch(`/api/services/${encodeURIComponent(id)}`, {
      method: 'POST',
      body: { action },
    })
    note.value = `${action} ${id}`
    await refreshAll()
    if (expanded.value === id) await loadDetail(id)
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}

async function loadDetail(id: string) {
  try {
    detail.value = await $fetch(`/api/services/${encodeURIComponent(id)}`)
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
    detail.value = null
  }
}

async function toggle(id: string) {
  if (expanded.value === id) {
    expanded.value = null
    detail.value = null
    return
  }
  expanded.value = id
  await loadDetail(id)
}

const services = computed(() => servicesPayload.value?.services ?? [])
</script>

<template>
  <div>
    <header class="header">
      <h1>Services</h1>
      <p>Host services under $STACKR_DIR/services. Expand a row for service.yml. Stopping the manager does not stop them.</p>
    </header>
    <div class="content">
      <div class="card">
        <div class="card-row">
          <div>
            <strong>MCP server</strong>
            <div class="muted" style="margin-top: 0.35rem">
              <template v-if="mcp?.running">
                <span class="ok-dot">running</span>
                <template v-if="mcp.url">
                  — <code>{{ mcp.url }}</code>
                </template>
              </template>
              <template v-else>
                stopped — start with <code>stackr mcp-server</code>
              </template>
            </div>
            <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
              Flat config: <code>$STACKR_DIR/mcp-server.yml</code> · runtime: <code>run/mcp-server.yml</code>
            </div>
          </div>
          <div class="toolbar">
            <button
              v-if="mcp?.url"
              type="button"
              class="btn"
              @click="navigator.clipboard.writeText(mcp.url)"
            >
              Copy URL
            </button>
            <button type="button" class="btn" @click="refreshMcp()">
              Refresh MCP
            </button>
          </div>
        </div>
      </div>

      <div class="toolbar">
        <button type="button" class="btn" @click="refreshAll()">
          Refresh services
        </button>
        <span v-if="note" class="muted">{{ note }}</span>
      </div>

      <div v-if="servicesPayload && servicesPayload.ok === false" class="err">
        {{ servicesPayload.error }}
        <div class="muted" style="margin-top: 0.35rem">
          bin: {{ servicesPayload.bin }}
        </div>
      </div>
      <div v-else-if="!services.length" class="card muted">
        No host services yet. Add <code>$STACKR_DIR/services/&lt;id&gt;/service.yml</code>.
        App-declared services use recipe <code>services:</code> plus optional
        <code>config/apps/&lt;id&gt;.yml</code> overrides (edit on the Apps page).
      </div>
      <div v-for="s in services" :key="s.id" class="card">
        <div class="card-row">
          <button type="button" class="btn" style="border: none; background: transparent; padding: 0; text-align: left" @click="toggle(s.id)">
            <strong>{{ s.id }}</strong>
            <div class="muted" style="margin-top: 0.25rem">
              <span :class="s.running ? 'ok-dot' : ''">{{ s.status }}</span>
              <span class="muted" style="margin-left: 0.5rem; font-size: 0.8rem">{{ expanded === s.id ? 'hide' : 'config' }}</span>
            </div>
          </button>
          <div class="toolbar">
            <button
              v-if="!s.running"
              type="button"
              class="btn primary"
              :disabled="busy === s.id"
              @click="act(s.id, 'start')"
            >
              Start
            </button>
            <button
              v-else
              type="button"
              class="btn danger"
              :disabled="busy === s.id"
              @click="act(s.id, 'stop')"
            >
              Stop
            </button>
          </div>
        </div>
        <div v-if="expanded === s.id" style="margin-top: 0.75rem">
          <div class="muted" style="font-size: 0.85rem">
            <code>{{ detail?.path || `$STACKR_DIR/services/${s.id}/service.yml` }}</code>
            · {{ detail?.exists ? 'present' : 'missing' }}
          </div>
          <div v-if="detail?.status" class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
            status: {{ detail.status }}
          </div>
          <pre v-if="detail?.raw" class="plan-box">{{ detail.raw }}</pre>
          <div v-else class="muted" style="margin-top: 0.5rem; font-size: 0.85rem">
            {{ detail?.note || 'Edit service.yml on disk.' }}
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
