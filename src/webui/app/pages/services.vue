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

const editName = ref('')
const editStart = ref('')
const editCwd = ref('')
const editPort = ref('')
const editPreStart = ref('')
const editPostStart = ref('')
const editPreStop = ref('')
const editPostStop = ref('')

type Svc = { id: string; status: string; running: boolean; kind?: string }

function isApp(s: Svc) {
  return s.kind === 'app' || (!s.kind && s.id.includes('/'))
}
function isCore(s: Svc) {
  return s.kind === 'core' || s.id === 'mcp-server'
}
function kindOf(s: Svc) {
  if (s.kind) return s.kind
  if (isCore(s)) return 'core'
  if (isApp(s)) return 'app'
  return 'host'
}
function pathHint(s: Svc) {
  if (isCore(s)) return 'core · mcp-server.yml + run/mcp-server.yml'
  if (isApp(s)) {
    const app = s.id.split('/')[0]
    return app ? `app · config/apps/${app}.yml` : 'app'
  }
  return `host · services/${s.id}/service.yml`
}
function appId(s: Svc) {
  return s.id.includes('/') ? s.id.split('/')[0] : null
}

function parseHostYaml(raw: string) {
  const out = {
    name: '',
    start: '',
    cwd: '',
    port: '',
    pre_start: '',
    post_start: '',
    pre_stop: '',
    post_stop: '',
  }
  for (const line of raw.split('\n')) {
    const bare = line.split('#')[0]?.trim() || ''
    const i = bare.indexOf(':')
    if (i < 0) continue
    const key = bare.slice(0, i).trim()
    let val = bare.slice(i + 1).trim()
    if (
      (val.startsWith('"') && val.endsWith('"'))
      || (val.startsWith("'") && val.endsWith("'"))
    ) {
      val = val.slice(1, -1)
    }
    if (key in out) (out as Record<string, string>)[key] = val
  }
  return out
}

function applyHostFields(raw: string) {
  const d = parseHostYaml(raw || '')
  editName.value = d.name
  editStart.value = d.start
  editCwd.value = d.cwd
  editPort.value = d.port
  editPreStart.value = d.pre_start
  editPostStart.value = d.post_start
  editPreStop.value = d.pre_stop
  editPostStop.value = d.post_stop
}

const services = computed(() => servicesPayload.value?.services ?? [])

const mcpLine = computed(() => {
  if (mcp.value?.running) {
    return `running — ${mcp.value.url || 'mcp-server'}`
  }
  return 'stopped — configure on Settings'
})

async function refresh() {
  note.value = ''
  await refreshAll()
  await refreshMcp()
}

async function act(id: string, action: 'start' | 'stop') {
  busy.value = id
  note.value = ''
  try {
    await $fetch('/api/services/control', { method: 'POST', body: { id, action } })
    note.value = `${action} ${id}`
    await refresh()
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
    if (d.kind === 'host' || (!d.kind && !id.includes('/') && id !== 'mcp-server')) {
      applyHostFields(d.raw || '')
    }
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

async function saveHost(id: string) {
  busy.value = `save-${id}`
  note.value = ''
  try {
    const portTrim = editPort.value.trim()
    const port = portTrim ? Number(portTrim) : null
    if (portTrim && (!Number.isFinite(port) || port! <= 0 || port! > 65535)) {
      throw new Error('port must be 1–65535')
    }
    await $fetch(`/api/services/${encodeURIComponent(id)}`, {
      method: 'PUT',
      body: {
        name: editName.value,
        start: editStart.value,
        cwd: editCwd.value,
        port,
        pre_start: editPreStart.value,
        post_start: editPostStart.value,
        pre_stop: editPreStop.value,
        post_stop: editPostStop.value,
      },
    })
    note.value = `saved ${id}`
    await refresh()
    await loadDetail(id)
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}

/** Match gui create_host_service_stub. */
async function newHostStub() {
  busy.value = 'stub'
  note.value = ''
  try {
    await $fetch('/api/services/new-service', {
      method: 'PUT',
      body: {
        name: 'new-service',
        start: 'sleep 3600',
      },
    })
    note.value = 'created services/new-service/service.yml'
    expanded.value = 'new-service'
    await refresh()
    await loadDetail('new-service')
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}
</script>

<template>
  <div class="page-services">
    <header class="header">
      <h1>Services</h1>
      <p>Host services under $STACKR_DIR/services. Start and stop via the CLI.</p>
    </header>
    <div class="content">
      <div class="toolbar-row">
        <p class="muted intro">
          Core (mcp-server), host ($STACKR_DIR/services), and app recipe services:. Stop manager ≠ stop processes.
        </p>
        <div class="toolbar">
          <button type="button" class="btn" :disabled="!!busy" @click="newHostStub">
            {{ busy === 'stub' ? '…' : 'New host stub' }}
          </button>
          <button type="button" class="btn" @click="refresh">
            Refresh
          </button>
        </div>
      </div>

      <div class="card mcp-card">
        <div>
          <strong>MCP server</strong>
          <div class="muted status-line" :class="{ ok: mcp?.running }">
            {{ mcpLine }}
          </div>
        </div>
        <NuxtLink class="btn" to="/settings">
          MCP settings
        </NuxtLink>
      </div>

      <p v-if="note" class="muted note">{{ note }}</p>

      <div v-if="servicesPayload && servicesPayload.ok === false" class="err">
        <div>Could not list services</div>
        <div style="margin-top: 0.35rem; font-size: 0.85rem">{{ servicesPayload.error }}</div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button type="button" class="btn primary" @click="refresh">
            Retry
          </button>
        </div>
      </div>
      <div v-else-if="!services.length" class="muted">
        Loading finished with an empty list (unexpected — core mcp-server should always appear).
      </div>

      <div v-for="s in services" :key="s.id" class="card service-card">
        <div class="service-main">
          <button type="button" class="service-id" @click="!isCore(s) && toggle(s.id)">
            <strong>{{ s.id }}</strong>
            <span class="muted meta">{{ kindOf(s) }} · {{ s.status }}</span>
            <span class="muted path">{{ pathHint(s) }}</span>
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
            <NuxtLink v-if="isCore(s)" class="btn" to="/settings">
              MCP settings
            </NuxtLink>
            <NuxtLink v-else-if="isApp(s) && appId(s)" class="btn" :to="{ path: '/apps', query: { q: appId(s)! } }">
              User config
            </NuxtLink>
            <button v-else type="button" class="btn" @click="toggle(s.id)">
              {{ expanded === s.id ? 'Hide config' : 'Config' }}
            </button>
          </div>
        </div>
        <div v-if="expanded === s.id" class="service-detail">
          <template v-if="isApp(s)">
            <div class="muted" style="font-size: 0.85rem">
              <code>{{ detail?.path }}</code>
              <span v-if="detail?.note" style="margin-inline-start: 0.5rem">{{ detail.note }}</span>
            </div>
            <pre class="detail-pre">{{ detail?.raw || '' }}</pre>
          </template>
          <HostServiceEditor
            v-else-if="!isCore(s)"
            :path="detail?.path || `services/${s.id}/service.yml`"
            :name="editName"
            :start="editStart"
            :cwd="editCwd"
            :port="editPort"
            :pre-start="editPreStart"
            :post-start="editPostStart"
            :pre-stop="editPreStop"
            :post-stop="editPostStop"
            :busy="!!busy"
            @update:name="editName = $event"
            @update:start="editStart = $event"
            @update:cwd="editCwd = $event"
            @update:port="editPort = $event"
            @update:pre-start="editPreStart = $event"
            @update:post-start="editPostStart = $event"
            @update:pre-stop="editPreStop = $event"
            @update:post-stop="editPostStop = $event"
            @save="saveHost(s.id)"
          />
        </div>
      </div>
    </div>
    <p class="page-hint muted">
      Start and Stop ask first, then run stackr services. Refresh reloads the list.
    </p>
  </div>
</template>

<style scoped>
.toolbar-row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
}

.intro {
  margin: 0;
  flex: 1;
  min-width: 12rem;
  font-size: 0.9rem;
}

.mcp-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
}

.status-line {
  margin-top: 0.35rem;
  font-size: 0.8rem;
}

.status-line.ok {
  color: var(--accent);
}

.note {
  margin: 0;
  font-size: 0.85rem;
}

.service-card {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.service-main {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
}

.service-id {
  appearance: none;
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  text-align: start;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  gap: 0.2rem;
  padding: 0;
  min-width: 0;
}

.meta,
.path {
  font-size: 0.8rem;
}

.service-detail {
  margin-top: 0.25rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--border);
}

.detail-pre {
  margin: 0.5rem 0 0;
  white-space: pre-wrap;
  font-family: var(--mono);
  font-size: 0.85rem;
  color: var(--muted);
}

.page-hint {
  margin: 0;
  padding: 0.75rem 1.75rem 1.25rem;
  font-size: 0.85rem;
  border-top: 1px solid var(--border);
}
</style>
