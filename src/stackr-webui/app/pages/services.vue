<script setup lang="ts">
const servicesPayload = inject('servicesPayload') as Ref<{
  services?: Array<{ id: string; status: string; running: boolean; kind?: string }>
  ok?: boolean
  error?: string | null
  bin?: string
} | null>
const refreshAll = inject('stackrRefresh') as () => Promise<void>

const busy = ref<string | null>(null)
const note = ref('')
const expanded = ref<string | null>(null)
const composing = ref(false)
const deleteConfirm = ref(false)
const detail = ref<{
  path?: string
  exists?: boolean
  raw?: string | null
  status?: string
  kind?: string
  note?: string
} | null>(null)

const editId = ref('')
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
  return 'standalone'
}
function pathHint(s: Svc) {
  if (isApp(s)) {
    const app = s.id.split('/')[0]
    return app ? `app · config/apps/${app}.yml` : 'app'
  }
  return `standalone · services/${s.id}/service.yml`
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

function clearForm() {
  editId.value = ''
  editName.value = ''
  editStart.value = ''
  editCwd.value = ''
  editPort.value = ''
  editPreStart.value = ''
  editPostStart.value = ''
  editPreStop.value = ''
  editPostStop.value = ''
  deleteConfirm.value = false
}

function applyHostFields(id: string, raw: string) {
  const d = parseHostYaml(raw || '')
  editId.value = id
  editName.value = d.name
  editStart.value = d.start
  editCwd.value = d.cwd
  editPort.value = d.port
  editPreStart.value = d.pre_start
  editPostStart.value = d.post_start
  editPreStop.value = d.pre_stop
  editPostStop.value = d.post_stop
}

const services = computed(() =>
  (servicesPayload.value?.services ?? []).filter(s => !isCore(s)),
)

async function refresh() {
  note.value = ''
  await refreshAll()
}

async function act(id: string, action: 'start' | 'stop') {
  busy.value = id
  note.value = ''
  try {
    await $fetch('/api/services/control', {
      method: 'POST',
      body: { id, action },
      headers: localAuthHeaders(),
    })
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
    if (
      d.kind === 'standalone'
      || d.kind === 'host'
      || (!d.kind && !id.includes('/') && id !== 'mcp-server')
    ) {
      applyHostFields(id, d.raw || '')
    }
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
    detail.value = null
  }
}

async function toggle(id: string) {
  composing.value = false
  deleteConfirm.value = false
  if (expanded.value === id) {
    expanded.value = null
    detail.value = null
    clearForm()
    return
  }
  expanded.value = id
  await loadDetail(id)
}

function beginAdd() {
  expanded.value = null
  detail.value = null
  clearForm()
  composing.value = true
}

function cancelCompose() {
  composing.value = false
  expanded.value = null
  detail.value = null
  clearForm()
}

async function saveHost() {
  const id = editId.value.trim()
  busy.value = `save-${id || 'new'}`
  note.value = ''
  try {
    if (!/^[a-z0-9][a-z0-9_-]*$/.test(id)) {
      throw new Error('id must be a–z / 0–9 / _ / -, starting with a–z or 0–9')
    }
    if (!editStart.value.trim()) {
      throw new Error('start command required')
    }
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
      headers: localAuthHeaders(),
    })
    note.value = `saved ${id}`
    composing.value = false
    expanded.value = id
    deleteConfirm.value = false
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

async function deleteHost() {
  const id = editId.value.trim()
  if (!id) return
  if (!deleteConfirm.value) {
    deleteConfirm.value = true
    note.value = `Click Confirm Delete to remove services/${id}/ (cannot undo)`
    return
  }
  busy.value = `del-${id}`
  note.value = ''
  try {
    await $fetch(`/api/services/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: localAuthHeaders(),
    })
    note.value = `deleted ${id}`
    cancelCompose()
    await refresh()
  }
  catch (e: unknown) {
    deleteConfirm.value = false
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
      <p>App recipe services and standalone processes. MCP is on Settings.</p>
    </header>
    <div class="content">
      <div class="toolbar-row">
        <p class="muted intro">
          App services come from recipes (overrides in User Config). Standalone services are only the process — not a stackr app. Stop manager ≠ stop processes.
        </p>
        <div class="toolbar">
          <button type="button" class="btn primary" :disabled="!!busy || composing" @click="beginAdd">
            Add service
          </button>
          <button type="button" class="btn" @click="refresh">
            Refresh
          </button>
        </div>
      </div>

      <p v-if="note" class="muted note" role="status" aria-live="polite">{{ note }}</p>

      <div v-if="composing" class="card service-card">
        <HostServiceEditor
          path="services/…/service.yml"
          is-new
          :id-value="editId"
          :name="editName"
          :start="editStart"
          :cwd="editCwd"
          :port="editPort"
          :pre-start="editPreStart"
          :post-start="editPostStart"
          :pre-stop="editPreStop"
          :post-stop="editPostStop"
          :busy="!!busy"
          @update:id-value="editId = $event"
          @update:name="editName = $event"
          @update:start="editStart = $event"
          @update:cwd="editCwd = $event"
          @update:port="editPort = $event"
          @update:pre-start="editPreStart = $event"
          @update:post-start="editPostStart = $event"
          @update:pre-stop="editPreStop = $event"
          @update:post-stop="editPostStop = $event"
          @save="saveHost"
          @cancel="cancelCompose"
        />
      </div>

      <div v-if="servicesPayload && servicesPayload.ok === false" class="err">
        <div>Could not list services</div>
        <div style="margin-top: 0.35rem; font-size: 0.85rem">{{ servicesPayload.error }}</div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button type="button" class="btn primary" @click="refresh">
            Retry
          </button>
        </div>
      </div>
      <div v-else-if="!services.length && !composing" class="card empty-card">
        <p class="muted">
          No app or standalone services yet. Add a process that stackr does not install as an app, or enable an app that declares services.
        </p>
        <div class="toolbar">
          <button type="button" class="btn primary" :disabled="!!busy" @click="beginAdd">
            Add service
          </button>
          <NuxtLink class="btn" to="/apps">
            Open Apps
          </NuxtLink>
          <NuxtLink class="btn" to="/settings">
            MCP on Settings
          </NuxtLink>
        </div>
      </div>

      <div v-for="s in services" :key="s.id" class="card service-card">
        <div class="service-main">
          <button
            type="button"
            class="service-id"
            :aria-expanded="expanded === s.id"
            :aria-label="`${s.id}, ${kindOf(s)}, ${s.status}`"
            @click="toggle(s.id)"
          >
            <strong translate="no">{{ s.id }}</strong>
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
            <NuxtLink v-if="isApp(s) && appId(s)" class="btn" :to="{ path: '/apps', query: { q: appId(s)! } }">
              User Config
            </NuxtLink>
            <button
              v-else
              type="button"
              class="btn"
              :aria-expanded="expanded === s.id"
              @click="toggle(s.id)"
            >
              {{ expanded === s.id ? 'Hide Config' : 'Config' }}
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
            v-else
            :path="detail?.path || `services/${s.id}/service.yml`"
            :id-value="editId"
            :name="editName"
            :start="editStart"
            :cwd="editCwd"
            :port="editPort"
            :pre-start="editPreStart"
            :post-start="editPostStart"
            :pre-stop="editPreStop"
            :post-stop="editPostStop"
            :busy="!!busy"
            :delete-confirm="deleteConfirm"
            @update:id-value="editId = $event"
            @update:name="editName = $event"
            @update:start="editStart = $event"
            @update:cwd="editCwd = $event"
            @update:port="editPort = $event"
            @update:pre-start="editPreStart = $event"
            @update:post-start="editPostStart = $event"
            @update:pre-stop="editPreStop = $event"
            @update:post-stop="editPostStop = $event"
            @save="saveHost"
            @cancel="cancelCompose"
            @remove="deleteHost"
          />
        </div>
      </div>
    </div>
    <p class="page-hint muted">
      Start and Stop ask first, then run stackr services. Refresh reloads the list. MCP Start/Stop is on Settings.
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
  padding: 0.15rem;
  margin: -0.15rem;
  min-width: 0;
  border-radius: 6px;
  touch-action: manipulation;
}

.service-id:focus-visible {
  outline: 2px solid var(--green);
  outline-offset: 2px;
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
