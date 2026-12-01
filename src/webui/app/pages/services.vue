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
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}

const services = computed(() => servicesPayload.value?.services ?? [])
</script>

<template>
  <div>
    <header class="header">
      <h1>Services</h1>
      <p>Host services under $STACKR_DIR/services. Stopping the manager does not stop them.</p>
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
      </div>
      <div v-for="s in services" :key="s.id" class="card">
        <div class="card-row">
          <div>
            <strong>{{ s.id }}</strong>
            <div class="muted" style="margin-top: 0.25rem">
              <span :class="s.running ? 'ok-dot' : ''">{{ s.status }}</span>
            </div>
          </div>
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
      </div>
    </div>
  </div>
</template>
