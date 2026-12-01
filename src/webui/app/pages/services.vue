<script setup lang="ts">
const servicesPayload = inject('servicesPayload') as Ref<{
  services?: Array<{ id: string; status: string; running: boolean; kind?: string }>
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
  kind?: string
  note?: string
} | null>(null)
const editRaw = ref('')
const create = reactive({ id: '', name: '', start: '', cwd: '', port: '' as string | number })

function isApp(s: { id: string; kind?: string }) {
  return s.kind === 'app' || (!s.kind && s.id.includes('/'))
}
function isCore(s: { id: string; kind?: string }) {
  return s.kind === 'core' || s.id === 'mcp-server'
}
function kindLabel(s: { id: string; kind?: string }) {
  if (s.kind) return s.kind
  if (isCore(s)) return 'core'
  if (isApp(s)) return 'app'
  return 'host'
}

async function act(id: string, action: 'start' | 'stop') {
  busy.value = id
  note.value = ''
  try {
    await $fetch('/api/services/control', { method: 'POST', body: { id, action } })
    note.value = `${action} ${id}`
    await refreshAll()
    await refreshMcp()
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
    const d = await $fetch<NonNullable<typeof detail.value>>(`/api/services/${encodeURIComponent(id)}`)
    detail.value = d
    editRaw.value = d.raw || 'start: \n'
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

async function saveService(id: string) {
  busy.value = `save-${id}`
  note.value = ''
  try {
    await $fetch(`/api/services/${encodeURIComponent(id)}`, {
      method: 'PUT',
      body: { raw: editRaw.value },
    })
    note.value = `saved ${id}`
    await refreshAll()
    await loadDetail(id)
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}

async function createService() {
  const id = create.id.trim()
  if (!id || !create.start.trim()) {
    note.value = 'id and start required'
    return
  }
  busy.value = 'create'
  note.value = ''
  try {
    await $fetch(`/api/services/${encodeURIComponent(id)}`, {
      method: 'PUT',
      body: {
        name: create.name || undefined,
        start: create.start,
        cwd: create.cwd || undefined,
        port: create.port === '' ? null : Number(create.port),
      },
    })
    note.value = `created ${id}`
    create.id = ''
    create.name = ''
    create.start = ''
    create.cwd = ''
    create.port = ''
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
      <p>Core (<code>mcp-server</code>), host under $STACKR_DIR/services, and app recipe <code>services:</code> (multiple ports OK). Start/stop — same as desktop.</p>
    </header>
    <div class="content">
      <div class="card">
        <div class="card-row">
          <div>
            <strong>Core · mcp-server</strong>
            <div class="muted" style="margin-top: 0.35rem">
              <template v-if="mcp?.running">
                <span class="ok-dot">running</span> — <code>{{ mcp.url }}</code>
              </template>
              <template v-else>
                stopped — Start below or in the list
              </template>
            </div>
          </div>
          <div class="toolbar">
            <button
              v-if="!mcp?.running"
              type="button"
              class="btn primary"
              :disabled="!!busy"
              @click="act('mcp-server', 'start')"
            >
              Start
            </button>
            <button
              v-else
              type="button"
              class="btn danger"
              :disabled="!!busy"
              @click="act('mcp-server', 'stop')"
            >
              Stop
            </button>
            <NuxtLink class="btn" to="/settings">
              MCP settings
            </NuxtLink>
            <button type="button" class="btn" @click="refreshMcp()">
              Refresh
            </button>
          </div>
        </div>
      </div>

      <div class="card">
        <strong>Add host service</strong>
        <div class="toolbar" style="margin-top: 0.75rem; flex-direction: column; align-items: stretch">
          <input v-model="create.id" class="input" placeholder="id (kebab-case)">
          <input v-model="create.name" class="input" placeholder="name (optional)">
          <input v-model="create.start" class="input" placeholder="start command (required)">
          <div class="toolbar">
            <input v-model="create.cwd" class="input" placeholder="cwd (optional)">
            <input v-model="create.port" class="input" style="max-width: 8rem" placeholder="port">
            <button type="button" class="btn primary" :disabled="!!busy" @click="createService">
              Create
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
      </div>
      <div v-else-if="!services.length" class="card muted">
        No services listed (core mcp-server should always appear after refresh).
      </div>
      <div v-for="s in services" :key="s.id" class="card">
        <div class="card-row">
          <button type="button" class="btn" style="border: none; background: transparent; padding: 0; text-align: left" @click="toggle(s.id)">
            <strong>{{ s.id }}</strong>
            <div class="muted" style="margin-top: 0.25rem">
              <span class="muted" style="margin-right: 0.5rem; font-size: 0.8rem">{{ kindLabel(s) }}</span>
              <span :class="s.running ? 'ok-dot' : ''">{{ s.status }}</span>
              <span class="muted" style="margin-left: 0.5rem; font-size: 0.8rem">{{ expanded === s.id ? 'hide' : (isApp(s) ? 'details' : 'edit config') }}</span>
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
            <NuxtLink v-if="isApp(s)" class="btn" to="/apps">
              Open app
            </NuxtLink>
          </div>
        </div>
        <div v-if="expanded === s.id" style="margin-top: 0.75rem">
          <div class="muted" style="font-size: 0.85rem">
            <code>{{ detail?.path }}</code>
            <span v-if="detail?.note" style="margin-left: 0.5rem">{{ detail.note }}</span>
          </div>
          <template v-if="isApp(s)">
            <pre class="muted" style="margin-top: 0.5rem; white-space: pre-wrap; font-family: var(--mono); font-size: 0.85rem">{{ detail?.raw || '' }}</pre>
          </template>
          <template v-else>
            <textarea v-model="editRaw" class="input" rows="8" style="margin-top: 0.5rem; font-family: var(--mono); max-width: 100%" />
            <div class="toolbar" style="margin-top: 0.5rem">
              <button type="button" class="btn primary" :disabled="!!busy" @click="saveService(s.id)">
                {{ isCore(s) ? 'Save mcp-server.yml' : 'Save service.yml' }}
              </button>
            </div>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>
