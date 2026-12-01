<script setup lang="ts">
import { infoLines } from '../utils/appInfo'

const appsPayload = inject('appsPayload') as Ref<{
  apps?: Array<Record<string, unknown>>
  ok?: boolean
  error?: string | null
} | null>
const refresh = inject('stackrRefresh') as () => Promise<void>
const hasUpdate = inject('hasUpdate') as (a: Record<string, unknown>) => boolean
const { data: stacksData } = await useFetch('/api/stacks')

const q = ref('')
const filter = ref<'all' | 'installed' | 'enabled' | 'off' | 'updates' | 'pinned'>('all')
const category = ref<string | null>(null)
const stackFilter = ref<'all' | 'user' | string>('all')
const expanded = ref<string | null>(null)
const busy = ref<string | null>(null)
const note = ref('')
const plan = ref('')
const pinDraft = ref('')
const detail = ref<Record<string, unknown> | null>(null)
const detailLoading = ref(false)
const userForm = reactive({ cwd: '', envText: '', servicesText: '' })

const stackOwners = computed(() => {
  const d = stacksData.value?.data as {
    core?: { apps?: string[] }
    stacks?: Record<string, { apps?: string[] }>
  } | null
  const map = new Map<string, string>()
  for (const id of d?.core?.apps ?? []) map.set(id, 'core')
  for (const [name, s] of Object.entries(d?.stacks ?? {})) {
    for (const id of s.apps ?? []) map.set(id, name)
  }
  return map
})

const stackNames = computed(() => {
  const d = stacksData.value?.data as { stacks?: Record<string, unknown> } | null
  return ['core', ...Object.keys(d?.stacks ?? {}).sort()]
})

const categories = computed(() => {
  const set = new Set<string>()
  for (const a of appsPayload.value?.apps ?? []) {
    const c = String(a.category ?? '').trim()
    if (c) set.add(c)
  }
  return [...set].sort()
})

const apps = computed(() => {
  let all = appsPayload.value?.apps ?? []
  const needle = q.value.trim().toLowerCase()
  if (needle) {
    all = all.filter((a) => {
      return `${a.id} ${a.label ?? ''} ${a.description ?? ''}`.toLowerCase().includes(needle)
    })
  }
  if (category.value) {
    all = all.filter(a => String(a.category ?? '') === category.value)
  }
  if (stackFilter.value === 'user') {
    all = all.filter(a => !stackOwners.value.has(String(a.id)))
  }
  else if (stackFilter.value !== 'all') {
    all = all.filter(a => stackOwners.value.get(String(a.id)) === stackFilter.value)
  }
  return all.filter((a) => {
    switch (filter.value) {
      case 'installed': return a.installed === true
      case 'enabled': return a.enabled === true
      case 'off': return a.enabled !== true
      case 'updates': return hasUpdate(a)
      case 'pinned': return !!String(a.pin ?? '').trim()
      default: return true
    }
  })
})

function statusOf(a: Record<string, unknown>) {
  if (a.installed === true) return { text: 'installed', cls: 'on' }
  if (a.enabled === true) return { text: 'enabled', cls: 'warn' }
  return { text: 'off', cls: '' }
}

async function loadDetail(id: string, a?: Record<string, unknown>) {
  detailLoading.value = true
  detail.value = null
  try {
    const d = await $fetch<Record<string, unknown>>(`/api/apps/${encodeURIComponent(id)}`)
    detail.value = d
    const p = (d.userConfig as { parsed?: { cwd?: string; service_env?: Record<string, string>; services?: Array<Record<string, unknown>> } })?.parsed
    userForm.cwd = p?.cwd ? String(p.cwd) : ''
    userForm.envText = Object.entries(p?.service_env || {}).map(([k, v]) => `${k}=${v}`).join('\n')
    userForm.servicesText = (p?.services || [])
      .map((s) => {
        const bits = [`id=${s.id}`]
        if (s.port != null) bits.push(`port=${s.port}`)
        if (s.url) bits.push(`url=${s.url}`)
        if (s.cwd) bits.push(`cwd=${s.cwd}`)
        return bits.join(' ')
      })
      .join('\n')
    const ver = String(a?.version ?? '').trim()
    pinDraft.value = ver
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    detailLoading.value = false
  }
}

function toggle(a: Record<string, unknown>) {
  const id = String(a.id)
  if (expanded.value === id) {
    expanded.value = null
    detail.value = null
    note.value = ''
    plan.value = ''
    return
  }
  expanded.value = id
  note.value = ''
  plan.value = ''
  void loadDetail(id, a)
}

type Action = { key: string; label: string; args: string[]; danger?: boolean; plan?: boolean; primary?: boolean }

function actionsFor(a: Record<string, unknown>): Action[] {
  const id = String(a.id)
  const valid = a.valid !== false
  const platformOk = a.platform_ok !== false
  const runnable = valid && platformOk
  const out: Action[] = []
  out.push({ key: 'validate', label: 'Validate', args: ['app', 'validate', id] })
  if (a.enabled === true) {
    out.push({ key: 'disable', label: 'Disable', args: ['disable', id], plan: true })
  }
  else if (runnable) {
    out.push({ key: 'enable', label: 'Enable', args: ['enable', id], plan: true, primary: true })
    out.push({ key: 'enable-install', label: 'Enable + install', args: ['enable', id, '--install'], plan: true })
  }
  if (!runnable) {
    if (a.installed === true) {
      out.push({ key: 'uninstall', label: 'Uninstall', args: ['uninstall', id], danger: true, plan: true })
    }
    return out.map(x => ({ ...x, key: `${id}-${x.key}` }))
  }
  if (a.installed === true) {
    out.push({ key: 'check', label: 'Check', args: ['check', id, '--refresh'] })
    out.push({ key: 'update', label: 'Update', args: ['update', id, '--refresh'], plan: true, primary: hasUpdate(a) })
    out.push({ key: 'reinstall', label: 'Reinstall', args: ['install', id, '--force'], plan: true })
    out.push({ key: 'uninstall', label: 'Uninstall', args: ['uninstall', id], danger: true, plan: true })
    out.push({ key: 'purge', label: 'Purge', args: ['disable', id, '--purge'], danger: true, plan: true })
    const pin = String(a.pin ?? '').trim()
    const version = String(a.version ?? '').trim()
    if (pin) out.push({ key: 'unpin', label: 'Unpin', args: ['app', 'pin', id, '--clear'] })
    else if (version) out.push({ key: 'pin', label: 'Pin current', args: ['app', 'pin', id, version] })
  }
  else {
    if (a.enabled === true) out.push({ key: 'check', label: 'Check', args: ['check', id, '--refresh'] })
    out.push({ key: 'install', label: 'Install', args: ['install', id], plan: true, primary: true })
    if (a.enabled === true) {
      out.push({ key: 'purge', label: 'Purge', args: ['disable', id, '--purge'], danger: true, plan: true })
    }
  }
  out.push({ key: 'diff', label: 'Diff core', args: ['app', 'diff', id] })
  out.push({ key: 'reset', label: 'Reset from core', args: ['app', 'reset', id], plan: true, danger: true })
  return out.map(x => ({ ...x, key: `${id}-${x.key}` }))
}

async function runAction(a: Record<string, unknown>, act: Action) {
  busy.value = act.key
  note.value = ''
  plan.value = ''
  try {
    if (act.plan) {
      const preview = await stackrAction(act.args, { dryRun: true })
      if (!preview) return
      plan.value = preview.output || '(empty plan)'
      if (!window.confirm(`Plan for stackr ${act.args.join(' ')}:\n\n${plan.value.slice(0, 1500)}\n\nRun it?`)) return
    }
    else if (!window.confirm(`Run stackr ${act.args.join(' ')}?`)) {
      return
    }
    const res = await stackrAction(act.args)
    if (!res) return
    note.value = res.output || `${act.label} ok`
    await refresh()
    if (expanded.value === String(a.id)) await loadDetail(String(a.id), a)
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}

async function pinVersion(a: Record<string, unknown>) {
  const v = pinDraft.value.trim()
  if (!v || v.startsWith('-')) {
    note.value = 'Enter a version (no leading -).'
    return
  }
  await runAction(a, {
    key: `${a.id}-pin-ver`,
    label: 'Pin version',
    args: ['app', 'pin', String(a.id), v],
  })
}

async function copyPath(path: string) {
  try {
    await navigator.clipboard.writeText(path)
    note.value = 'path copied'
  }
  catch {
    note.value = path
  }
}

async function saveUserConfig(id: string) {
  busy.value = `${id}-user`
  note.value = ''
  try {
    const service_env: Record<string, string> = {}
    for (const line of userForm.envText.split('\n')) {
      const t = line.trim()
      if (!t || t.startsWith('#')) continue
      const eq = t.indexOf('=')
      if (eq <= 0) continue
      service_env[t.slice(0, eq).trim()] = t.slice(eq + 1)
    }
    const services: Array<{ id: string; port?: number; url?: string; cwd?: string }> = []
    for (const line of userForm.servicesText.split('\n')) {
      const t = line.trim()
      if (!t || t.startsWith('#')) continue
      const row: { id: string; port?: number; url?: string; cwd?: string } = { id: '' }
      for (const p of t.split(/\s+/)) {
        const eq = p.indexOf('=')
        if (eq <= 0) continue
        const k = p.slice(0, eq)
        const v = p.slice(eq + 1)
        if (k === 'id') row.id = v
        else if (k === 'port') row.port = Number.parseInt(v, 10)
        else if (k === 'url') row.url = v
        else if (k === 'cwd') row.cwd = v
      }
      if (row.id) services.push(row)
    }
    await $fetch(`/api/apps/${encodeURIComponent(id)}/user-config`, {
      method: 'PUT',
      body: { cwd: userForm.cwd.trim() || null, service_env, services },
    })
    note.value = 'saved user config'
    await loadDetail(id)
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}

const filters = [
  { id: 'all', label: 'All' },
  { id: 'installed', label: 'Installed' },
  { id: 'enabled', label: 'Enabled' },
  { id: 'off', label: 'Off' },
  { id: 'updates', label: 'Updates' },
  { id: 'pinned', label: 'Pinned' },
] as const
</script>

<template>
  <div>
    <header class="header">
      <h1>Apps</h1>
      <p>Same actions as the desktop window. Expand a card for config, pin, validate, and user overrides.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <input v-model="q" class="input" type="search" placeholder="Search id, label, description">
        <button
          v-for="f in filters"
          :key="f.id"
          type="button"
          class="btn"
          :class="{ primary: filter === f.id }"
          @click="filter = f.id"
        >
          {{ f.label }}
        </button>
        <button type="button" class="btn" @click="refresh()">
          Refresh
        </button>
        <span class="muted" style="font-size: 0.85rem">{{ apps.length }} shown</span>
      </div>
      <div class="toolbar">
        <button type="button" class="btn" :class="{ primary: !category }" @click="category = null">
          All categories
        </button>
        <button
          v-for="c in categories"
          :key="c"
          type="button"
          class="btn"
          :class="{ primary: category === c }"
          @click="category = c"
        >
          {{ c }}
        </button>
      </div>
      <div class="toolbar">
        <span class="muted" style="font-size: 0.85rem">Stack</span>
        <button type="button" class="btn" :class="{ primary: stackFilter === 'all' }" @click="stackFilter = 'all'">
          All
        </button>
        <button
          v-for="n in stackNames"
          :key="n"
          type="button"
          class="btn"
          :class="{ primary: stackFilter === n }"
          @click="stackFilter = n"
        >
          {{ n }}
        </button>
        <button type="button" class="btn" :class="{ primary: stackFilter === 'user' }" @click="stackFilter = 'user'">
          Yours
        </button>
        <span v-if="note" class="muted" style="font-size: 0.85rem">{{ note }}</span>
      </div>

      <div v-if="appsPayload && appsPayload.ok === false" class="err">
        {{ appsPayload.error }}
      </div>
      <div v-else-if="!apps.length" class="card muted">
        No apps match.
      </div>
      <div v-else class="app-list">
        <div
          v-for="a in apps"
          :key="String(a.id)"
          class="app-row"
          :class="{ open: expanded === a.id }"
        >
          <button type="button" class="app-row-hit" :aria-expanded="expanded === a.id" @click="toggle(a)">
            <div class="app-row-main">
              <div class="app-row-text">
                <strong>{{ a.label || a.id }}</strong>
                <span v-if="a.label && a.label !== a.id" class="muted" style="margin-left: 0.5rem; font-size: 0.85rem">{{ a.id }}</span>
                <div v-if="a.description" class="muted" style="font-size: 0.85rem; margin-top: 0.2rem">
                  {{ a.description }}
                </div>
                <div v-if="a.valid === false" class="err" style="margin-top: 0.35rem; padding: 0.35rem 0.5rem">
                  invalid app file
                </div>
                <div v-else-if="a.platform_ok === false" class="muted" style="margin-top: 0.25rem; color: var(--amber); font-size: 0.85rem">
                  not this platform
                </div>
              </div>
              <div class="app-row-meta">
                <span class="pill" :class="statusOf(a).cls">{{ statusOf(a).text }}</span>
                <span v-if="hasUpdate(a)" class="pill warn">update</span>
                <span v-if="a.pin" class="pill warn">pin {{ a.pin }}</span>
                <span class="muted" style="font-size: 0.85rem">{{ a.version || '—' }}</span>
                <span v-if="stackOwners.get(String(a.id))" class="muted" style="font-size: 0.8rem">{{ stackOwners.get(String(a.id)) }}</span>
              </div>
            </div>
          </button>

          <div v-if="expanded === a.id" class="app-detail">
            <div class="kv">
              <div><span class="muted">enabled</span><span>{{ a.enabled ? 'yes' : 'no' }}</span></div>
              <div><span class="muted">installed</span><span>{{ a.installed ? 'yes' : 'no' }}</span></div>
              <div v-if="a.pin"><span class="muted">pin</span><span>{{ a.pin }}</span></div>
              <div v-if="a.latest"><span class="muted">latest</span><span>{{ a.latest }}</span></div>
              <div v-if="detail?.path">
                <span class="muted">path</span>
                <span>
                  <code>{{ detail.path }}</code>
                  <button type="button" class="btn" style="margin-left: 0.35rem" @click="copyPath(String(detail.path))">
                    Copy
                  </button>
                </span>
              </div>
            </div>

            <div v-if="detailLoading" class="muted" style="margin-top: 0.75rem">
              Loading config…
            </div>
            <template v-else-if="detail?.info">
              <div class="muted" style="margin-top: 0.75rem; font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.04em">
                Config
              </div>
              <div class="kv" style="margin-top: 0.35rem">
                <div v-for="([k, v]) in infoLines(detail.info as Record<string, unknown>)" :key="k">
                  <span class="muted">{{ k }}</span>
                  <span class="mono-val">{{ v }}</span>
                </div>
              </div>
            </template>
            <div v-else-if="detail?.infoError" class="err" style="margin-top: 0.75rem">
              {{ detail.infoError }}
            </div>

            <div class="toolbar" style="margin-top: 0.85rem">
              <button
                v-for="act in actionsFor(a)"
                :key="act.key"
                type="button"
                class="btn"
                :class="{ primary: act.primary, danger: act.danger }"
                :disabled="busy === act.key"
                @click="runAction(a, act)"
              >
                {{ busy === act.key ? '…' : act.label }}
              </button>
            </div>

            <div v-if="a.installed === true" class="toolbar" style="margin-top: 0.75rem">
              <input
                v-model="pinDraft"
                class="input"
                style="max-width: 12rem"
                :placeholder="String(a.version || a.latest || 'version')"
              >
              <button type="button" class="btn" :disabled="!!busy" @click="pinVersion(a)">
                Pin version
              </button>
            </div>

            <div class="card" style="margin-top: 0.85rem; background: var(--bg)">
              <strong>User config</strong>
              <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
                <code>{{ (detail?.userConfig as { path?: string })?.path || `config/apps/${a.id}.yml` }}</code>
                — overrides only. Recipe stays source of truth.
              </div>
              <label class="field-label">cwd</label>
              <input v-model="userForm.cwd" class="input" placeholder="~/… optional">
              <label class="field-label">service_env (KEY=value per line)</label>
              <textarea v-model="userForm.envText" class="input" rows="2" />
              <label class="field-label">services (id=… port=… url=… cwd=… per line)</label>
              <textarea v-model="userForm.servicesText" class="input" rows="2" />
              <div class="toolbar" style="margin-top: 0.5rem">
                <button type="button" class="btn primary" :disabled="busy === `${a.id}-user`" @click="saveUserConfig(String(a.id))">
                  {{ busy === `${a.id}-user` ? '…' : 'Save user config' }}
                </button>
              </div>
            </div>

            <pre v-if="plan" class="plan-box">{{ plan }}</pre>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.app-row-hit {
  appearance: none;
  width: 100%;
  text-align: left;
  font: inherit;
  color: inherit;
  cursor: pointer;
  background: transparent;
  border: none;
  padding: 0;
}
.kv {
  display: grid;
  gap: 0.35rem;
  font-size: 0.85rem;
}
.kv > div {
  display: grid;
  grid-template-columns: 7rem 1fr;
  gap: 0.75rem;
  align-items: start;
}
.mono-val {
  font-family: var(--mono);
  word-break: break-word;
}
.field-label {
  display: block;
  margin-top: 0.65rem;
  font-size: 0.75rem;
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
</style>
