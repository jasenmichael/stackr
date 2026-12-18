<script setup lang="ts">
import { cmdText, infoLines } from '../utils/appInfo'

const appsPayload = inject('appsPayload') as Ref<{
  apps?: Array<Record<string, unknown>>
  ok?: boolean
  error?: string | null
} | null>
const refresh = inject('stackrRefresh') as () => Promise<void>
const hasUpdate = inject('hasUpdate') as (a: Record<string, unknown>) => boolean
const { data: stacksData } = await useFetch('/api/stacks')

const route = useRoute()
const filterIds = ['all', 'installed', 'enabled', 'off', 'updates', 'pinned'] as const
type FilterId = typeof filterIds[number]
function parseFilter(v: unknown): FilterId {
  return typeof v === 'string' && (filterIds as readonly string[]).includes(v)
    ? (v as FilterId)
    : 'all'
}
const q = ref(typeof route.query.q === 'string' ? route.query.q : '')
const filter = ref<FilterId>(parseFilter(route.query.filter))
watch(
  () => route.query.q,
  (v) => {
    if (typeof v === 'string') q.value = v
  },
)
watch(
  () => route.query.filter,
  (v) => {
    filter.value = parseFilter(v)
  },
)

const sort = ref<'name' | 'status' | 'version'>('name')
const category = ref<string | null>(null)
const stackFilter = ref<'all' | 'user' | string>('all')
const expanded = ref<string | null>(null)
const router = useRouter()
function setFilter(id: FilterId) {
  filter.value = id
  const query = { ...route.query } as Record<string, string | string[] | undefined>
  if (id === 'all') delete query.filter
  else query.filter = id
  void router.replace({ query })
}
function clearFilters() {
  filter.value = 'all'
  category.value = null
  stackFilter.value = 'all'
  q.value = ''
  const query = { ...route.query } as Record<string, string | string[] | undefined>
  delete query.filter
  delete query.q
  void router.replace({ query })
}
const busy = ref<string | null>(null)
const note = ref('')
const plan = ref('')
const pinDraft = ref('')
const overrideMode = ref<'provider' | 'local' | 'external'>('provider')
const overrideProvider = ref('')
const overridePath = ref('')
const overrideReason = ref('')
const detail = ref<Record<string, unknown> | null>(null)
const detailLoading = ref(false)
const purgeById = reactive<Record<string, boolean>>({})
type EnvRow = { key: string; value: string }
type SvcRow = {
  id: string
  label: string
  port: string
  url: string
  cwd: string
  recipePort?: number | null
  recipeUrl?: string | null
}
const userForm = reactive<{
  path: string
  cwd: string
  envRows: EnvRow[]
  svcRows: SvcRow[]
}>({
  path: '',
  cwd: '',
  envRows: [{ key: '', value: '' }],
  svcRows: [],
})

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

const updatePending = computed(
  () => (appsPayload.value?.apps ?? []).filter(a => hasUpdate(a)).length,
)

function statusRank(a: Record<string, unknown>) {
  if (a.valid === false) return 0
  if (a.installed === true) return 1
  if (a.enabled === true) return 2
  return 3
}

const apps = computed(() => {
  let all = [...(appsPayload.value?.apps ?? [])]
  const needle = q.value.trim().toLowerCase()
  if (needle) {
    all = all.filter(a =>
      `${a.id} ${a.label ?? ''} ${a.description ?? ''}`.toLowerCase().includes(needle),
    )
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
  all = all.filter((a) => {
    switch (filter.value) {
      case 'installed': return a.installed === true
      case 'enabled': return a.enabled === true
      case 'off': return a.enabled !== true
      case 'updates': return hasUpdate(a)
      case 'pinned': return !!String(a.pin ?? '').trim()
      default: return true
    }
  })
  all.sort((a, b) => {
    const an = String(a.label || a.id).toLowerCase()
    const bn = String(b.label || b.id).toLowerCase()
    if (sort.value === 'status') {
      const d = statusRank(a) - statusRank(b)
      return d || an.localeCompare(bn)
    }
    if (sort.value === 'version') {
      const av = String(a.version ?? '')
      const bv = String(b.version ?? '')
      if (!av && !bv) return an.localeCompare(bn)
      if (!av) return 1
      if (!bv) return -1
      return av.localeCompare(bv) || an.localeCompare(bn)
    }
    return an.localeCompare(bn)
  })
  return all
})

function statusOf(a: Record<string, unknown>) {
  if (a.valid === false) return { text: 'Invalid', cls: 'err' }
  if (a.installed === true) return { text: 'Installed', cls: 'on' }
  if (a.enabled === true) return { text: 'Enabled', cls: 'warn' }
  return { text: 'Off', cls: '' }
}

function versionLabel(a: Record<string, unknown>) {
  const v = String(a.version ?? '').trim()
  const latest = String(a.latest ?? '').trim()
  if (hasUpdate(a) && latest) return v ? `${v} → ${latest}` : latest
  return v || '—'
}

function oneLine(text: unknown, max: number) {
  const flat = String(text ?? '').split(/\s+/).filter(Boolean).join(' ')
  if (flat.length <= max) return flat
  return `${flat.slice(0, Math.max(0, max - 1))}…`
}

function runnable(a: Record<string, unknown>) {
  return a.valid !== false && a.platform_ok !== false
}

function overrideLabel(a: Record<string, unknown>): string | null {
  const ov = a.override as Record<string, unknown> | undefined
  if (!ov || typeof ov !== 'object') return null
  const mode = String(ov.mode || '').toLowerCase()
  if (!mode) return null
  const detail = mode === 'provider'
    ? (ov.provider != null ? String(ov.provider) : '')
    : (ov.path != null ? String(ov.path) : '')
  return detail ? `${mode} (${detail})` : mode
}

function howLabel(a: Record<string, unknown>): string | null {
  const how = a.how
  if (how == null || how === '') return null
  return String(how)
}

function ownerLabel(a: Record<string, unknown>): string | null {
  const owner = a.owner as Record<string, unknown> | undefined
  if (!owner || typeof owner !== 'object') return null
  const provider = owner.provider != null ? String(owner.provider) : ''
  const pkg = owner.package != null ? String(owner.package) : ''
  const ref = owner.ref != null ? String(owner.ref) : ''
  if (!provider && !pkg) return null
  const base = [provider, pkg].filter(Boolean).join('/')
  return ref ? `${base}@${ref}` : base
}

function canAdopt(a: Record<string, unknown>) {
  return a.installed === true && a.installed_by_stackr !== true && runnable(a)
}

/** Same primary row buttons as gui `card_actions`. */
function cardActions(a: Record<string, unknown>) {
  const id = String(a.id)
  const out: Action[] = [
    { key: `${id}-config`, label: expanded.value === id ? 'Hide Config' : 'Config', kind: 'config' },
  ]
  const ok = runnable(a)
  if (a.enabled === true) {
    out.push({ key: `${id}-disable`, label: 'Disable', args: ['disable', id], plan: true })
  }
  else if (ok) {
    out.push({ key: `${id}-enable`, label: 'Enable', args: ['enable', id], plan: true })
  }
  if (!ok) {
    if (a.installed === true) {
      out.push({ key: `${id}-uninstall`, label: 'Uninstall', args: ['uninstall', id], danger: true, plan: true })
    }
    return out
  }
  if (canAdopt(a)) {
    out.push({ key: `${id}-adopt`, label: 'Adopt', args: ['adopt', id], plan: true })
  }
  if (a.installed === true) {
    out.push({ key: `${id}-uninstall`, label: 'Uninstall', args: ['uninstall', id], danger: true, plan: true })
    if (purgeById[id]) {
      out.push({ key: `${id}-purge`, label: 'Purge', args: ['disable', id, '--purge'], danger: true, plan: true })
    }
    out.push({ key: `${id}-check`, label: 'Check', args: ['check', id, '--refresh'] })
    out.push({
      key: `${id}-update`,
      label: 'Update',
      args: ['update', id, '--refresh'],
      plan: true,
      primary: hasUpdate(a),
    })
    out.push({ key: `${id}-reinstall`, label: 'Reinstall', args: ['install', id, '--force'], plan: true })
    const pin = String(a.pin ?? '').trim()
    const version = String(a.version ?? '').trim()
    if (pin) out.push({ key: `${id}-unpin`, label: 'Unpin', args: ['app', 'pin', id, '--clear'] })
    else if (version) out.push({ key: `${id}-pin`, label: 'Pin current', args: ['app', 'pin', id, version] })
  }
  else {
    if (a.enabled === true) {
      if (purgeById[id]) {
        out.push({ key: `${id}-purge`, label: 'Purge', args: ['disable', id, '--purge'], danger: true, plan: true })
      }
      out.push({ key: `${id}-check`, label: 'Check', args: ['check', id, '--refresh'] })
    }
    out.push({ key: `${id}-install`, label: 'Install', args: ['install', id], plan: true, primary: true })
  }
  return out
}

/** Extra actions shown only when the card is expanded (gui detail + web extras). */
function expandActions(a: Record<string, unknown>): Action[] {
  const id = String(a.id)
  const out: Action[] = [
    { key: `${id}-validate`, label: 'Validate', args: ['app', 'validate', id] },
  ]
  if (a.enabled !== true && runnable(a)) {
    out.push({
      key: `${id}-enable-install`,
      label: 'Enable + install',
      args: ['enable', id, '--install'],
      plan: true,
    })
  }
  if (canAdopt(a)) {
    out.push({
      key: `${id}-adopt-reinstall`,
      label: 'Adopt + reinstall',
      args: ['adopt', id, '--reinstall'],
      plan: true,
      danger: true,
    })
  }
  out.push({ key: `${id}-diff`, label: 'Diff core', args: ['app', 'diff', id] })
  out.push({
    key: `${id}-reset`,
    label: 'Reset from core',
    args: ['app', 'reset', id],
    plan: true,
    danger: true,
  })
  return out
}

type Action = {
  key: string
  label: string
  args?: string[]
  danger?: boolean
  plan?: boolean
  primary?: boolean
  kind?: 'config'
}

async function loadDetail(id: string, a?: Record<string, unknown>) {
  detailLoading.value = true
  detail.value = null
  try {
    const d = await $fetch<Record<string, unknown>>(`/api/apps/${encodeURIComponent(id)}`)
    detail.value = d
    const resolved = ((d.info as { resolved?: Record<string, unknown> } | undefined)?.resolved) || {}
    purgeById[id] = !!cmdText(resolved.purge)
    const uc = d.userConfig as {
      path?: string
      parsed?: {
        cwd?: string | null
        service_env?: Record<string, string>
        services?: Array<Record<string, unknown>>
      }
    } | undefined
    const p = uc?.parsed
    userForm.path = String(uc?.path || `config/apps/${id}.yml`)
    userForm.cwd = p?.cwd ? String(p.cwd) : ''
    const envEntries = Object.entries(p?.service_env || {})
    userForm.envRows = envEntries.length
      ? envEntries.map(([key, value]) => ({ key, value: String(value) }))
      : [{ key: '', value: '' }]
    const overrides = new Map(
      (p?.services || [])
        .filter(s => s && s.id)
        .map(s => [String(s.id), s] as const),
    )
    const fm = ((d.info as { frontmatter?: Record<string, unknown> } | undefined)?.frontmatter) || {}
    const recipe = Array.isArray(fm.services) ? fm.services as Array<Record<string, unknown>> : []
    userForm.svcRows = recipe
      .filter(s => s && s.id)
      .map((s) => {
        const sid = String(s.id)
        const ov = overrides.get(sid)
        return {
          id: sid,
          label: String(s.label || sid),
          port: ov?.port != null ? String(ov.port) : '',
          url: ov?.url != null ? String(ov.url) : '',
          cwd: ov?.cwd != null ? String(ov.cwd) : '',
          recipePort: typeof s.port === 'number' ? s.port : null,
          recipeUrl: s.url != null ? String(s.url) : null,
        }
      })
    pinDraft.value = String(a?.version ?? '').trim()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    detailLoading.value = false
  }
}

function toggleConfig(a: Record<string, unknown>) {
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

async function runAction(a: Record<string, unknown>, act: Action) {
  if (act.kind === 'config') {
    toggleConfig(a)
    return
  }
  if (!act.args) return
  busy.value = act.key
  note.value = ''
  plan.value = ''
  try {
    const res = act.plan
      ? await stackrRun(act.args)
      : await stackrRun(act.args, { withPlan: false })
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

async function applyOverride(a: Record<string, unknown>) {
  const id = String(a.id)
  const args = ['override', id, '--mode', overrideMode.value]
  if (overrideMode.value === 'provider') {
    const provider = overrideProvider.value.trim()
    if (!provider) {
      note.value = 'Provider override needs a provider id (e.g. nix, npm).'
      return
    }
    args.push('--provider', provider)
  }
  else if (overrideMode.value === 'local') {
    const path = overridePath.value.trim()
    if (!path) {
      note.value = 'Local override needs a path.'
      return
    }
    args.push('--path', path)
  }
  else if (overridePath.value.trim()) {
    args.push('--path', overridePath.value.trim())
  }
  if (overrideReason.value.trim()) {
    args.push('--reason', overrideReason.value.trim())
  }
  await runAction(a, {
    key: `${id}-override`,
    label: 'Set override',
    args,
    plan: true,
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
    for (const row of userForm.envRows) {
      const k = row.key.trim()
      if (!k) continue
      service_env[k] = row.value
    }
    const services: Array<{ id: string; port?: number; url?: string; cwd?: string }> = []
    for (const s of userForm.svcRows) {
      const portRaw = s.port.trim()
      const url = s.url.trim()
      const cwd = s.cwd.trim()
      if (!portRaw && !url && !cwd) continue
      const row: { id: string; port?: number; url?: string; cwd?: string } = { id: s.id }
      if (portRaw) {
        const n = Number.parseInt(portRaw, 10)
        if (!Number.isFinite(n)) {
          note.value = `Port for ${s.id} must be a number.`
          return
        }
        row.port = n
      }
      if (url) row.url = url
      if (cwd) row.cwd = cwd
      services.push(row)
    }
    await $fetch(`/api/apps/${encodeURIComponent(id)}/user-config`, {
      method: 'PUT',
      body: { cwd: userForm.cwd.trim() || null, service_env, services },
      headers: localAuthHeaders(),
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

async function refreshVersions() {
  busy.value = 'refresh-versions'
  note.value = ''
  try {
    const res = await stackrAction(['check', '--refresh'])
    if (!res) return
    note.value = res.output || 'versions refreshed'
    await refresh()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = null
  }
}

async function updateAll() {
  busy.value = 'update-all'
  note.value = ''
  plan.value = ''
  try {
    const res = await stackrRun(['update', '--refresh'])
    if (!res) return
    note.value = res.output || 'update all ok'
    await refresh()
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

const sorts = [
  { id: 'name', label: 'Name' },
  { id: 'status', label: 'Status' },
  { id: 'version', label: 'Version' },
] as const

const emptyMsg = computed(() => {
  if (filter.value === 'updates') return 'No cached updates. Refresh versions looks up every enabled app.'
  if (filter.value === 'pinned') return 'No pinned apps.'
  if (stackFilter.value === 'user') return 'No apps outside a stack. Apps you add with stackr app new show up here.'
  return 'No apps match.'
})
</script>

<template>
  <div class="page-apps">
    <header class="header">
      <div class="header-row">
        <div>
          <h1>Apps</h1>
          <p>Each card acts. Confirm shows the plan before anything changes.</p>
        </div>
        <div class="header-actions">
          <input
            v-model="q"
            class="input search"
            type="search"
            name="apps-search"
            placeholder="Search id, label, description…"
            aria-label="Search apps"
            autocomplete="off"
            spellcheck="false"
          >
          <button type="button" class="btn primary" @click="refresh()">
            Refresh
          </button>
        </div>
      </div>
    </header>

    <div class="content apps-content">
      <div class="toolbar">
        <button
          v-for="f in filters"
          :key="f.id"
          type="button"
          class="chip"
          :class="{ active: filter === f.id }"
          @click="setFilter(f.id)"
        >
          {{ f.label }}
        </button>
        <button type="button" class="btn" :disabled="busy === 'refresh-versions'" @click="refreshVersions">
          {{ busy === 'refresh-versions' ? '…' : 'Refresh versions' }}
        </button>
        <button
          type="button"
          class="btn"
          :class="{ primary: updatePending > 0 }"
          :disabled="busy === 'update-all'"
          @click="updateAll"
        >
          {{ busy === 'update-all' ? '…' : 'Update all' }}
        </button>
        <span class="toolbar-spacer" />
        <span class="muted shown-count">{{ apps.length }} shown</span>
      </div>

      <div class="toolbar">
        <span class="muted row-label">Category</span>
        <button type="button" class="chip" :class="{ active: !category }" @click="category = null">
          All
        </button>
        <button
          v-for="c in categories"
          :key="c"
          type="button"
          class="chip"
          :class="{ active: category === c }"
          @click="category = c"
        >
          {{ c }}
        </button>
      </div>

      <div class="toolbar">
        <span class="muted row-label">Sort</span>
        <button
          v-for="s in sorts"
          :key="s.id"
          type="button"
          class="chip"
          :class="{ active: sort === s.id }"
          @click="sort = s.id"
        >
          {{ s.label }}
        </button>
        <template v-if="stackNames.length">
          <span class="stack-gap" />
          <span class="muted row-label">Stack</span>
          <button type="button" class="chip" :class="{ active: stackFilter === 'all' }" @click="stackFilter = 'all'">
            All
          </button>
          <button
            v-for="n in stackNames"
            :key="n"
            type="button"
            class="chip"
            :class="{ active: stackFilter === n }"
            @click="stackFilter = n"
          >
            {{ n }}
          </button>
          <button type="button" class="chip" :class="{ active: stackFilter === 'user' }" @click="stackFilter = 'user'">
            Yours
          </button>
        </template>
        <span v-if="note" class="muted note" role="status" aria-live="polite">{{ note }}</span>
      </div>

      <div v-if="appsPayload && appsPayload.ok === false" class="err">
        {{ appsPayload.error }}
      </div>
      <div v-else-if="!(appsPayload?.apps?.length)" class="card empty-card">
        <p class="muted">No app files yet. Add a stack, or create an app with the CLI.</p>
        <div class="toolbar">
          <NuxtLink class="btn primary" to="/stacks">
            Open Stacks
          </NuxtLink>
          <NuxtLink class="btn" to="/setup">
            Open Setup
          </NuxtLink>
        </div>
      </div>
      <div v-else-if="!apps.length" class="card empty-card">
        <p class="muted">{{ emptyMsg }}</p>
        <button
          v-if="filter !== 'all' || category || stackFilter !== 'all' || q.trim()"
          type="button"
          class="btn"
          @click="clearFilters"
        >
          Clear filters
        </button>
      </div>
      <div v-else class="app-list">
        <div
          v-for="a in apps"
          :key="String(a.id)"
          class="app-card"
          :class="{ open: expanded === a.id, update: hasUpdate(a) }"
        >
          <div class="app-card-top">
            <div class="app-card-text">
              <strong>{{ a.label || a.id }}</strong>
              <div class="muted meta-line">
                <template v-if="a.category">{{ a.id }} · {{ a.category }}</template>
                <template v-else>{{ a.id }}</template>
              </div>
              <div v-if="a.description" class="muted desc">
                {{ oneLine(a.description, 140) }}
              </div>
              <div v-if="a.valid === false" class="err inline-err">
                invalid app file
              </div>
              <div v-else-if="a.platform_ok === false" class="platform-note">
                not this platform
              </div>
            </div>
            <div class="app-card-badges">
              <span class="pill" :class="statusOf(a).cls">{{ statusOf(a).text }}</span>
              <span v-if="overrideLabel(a)" class="pill warn">override {{ overrideLabel(a) }}</span>
              <span v-if="howLabel(a)" class="pill">
                {{ howLabel(a) }}<template v-if="ownerLabel(a)"> · {{ ownerLabel(a) }}</template>
              </span>
            </div>
            <div class="app-card-ver" :class="{ warn: hasUpdate(a) }">
              <div>{{ versionLabel(a) }}</div>
              <div v-if="a.pin" class="pin-line">pin {{ a.pin }}</div>
            </div>
          </div>

          <div class="toolbar card-actions">
            <button
              v-for="act in cardActions(a)"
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

          <div v-if="expanded === a.id" class="app-detail">
            <div class="kv">
              <div><span class="muted">enabled</span><span>{{ a.enabled ? 'yes' : 'no' }}</span></div>
              <div><span class="muted">installed</span><span>{{ a.installed ? 'yes' : 'no' }}</span></div>
              <div v-if="howLabel(a)"><span class="muted">how</span><span>{{ howLabel(a) }}</span></div>
              <div v-if="ownerLabel(a)"><span class="muted">owner</span><span>{{ ownerLabel(a) }}</span></div>
              <div v-if="overrideLabel(a)"><span class="muted">override</span><span>{{ overrideLabel(a) }}</span></div>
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

            <div class="section-label">Override</div>
            <div class="toolbar" style="margin-top: 0.35rem; flex-wrap: wrap">
              <select id="ov-mode" v-model="overrideMode" class="input" name="ov-mode" style="max-width: 8rem">
                <option value="provider">provider</option>
                <option value="local">local</option>
                <option value="external">external</option>
              </select>
              <input v-if="overrideMode === 'provider'" v-model="overrideProvider" class="input" name="ov-provider" placeholder="nix, npm, apt…" autocomplete="off" spellcheck="false" translate="no">
              <input v-if="overrideMode !== 'provider'" v-model="overridePath" class="input" name="ov-path" placeholder="path…" autocomplete="off" spellcheck="false" translate="no">
              <input v-model="overrideReason" class="input" name="ov-reason" placeholder="reason (optional)…" autocomplete="off" spellcheck="false">
              <button type="button" class="btn" :disabled="!!busy" @click="applyOverride(a)">Set override</button>
            </div>

            <div class="section-label">
              Config
            </div>
            <div v-if="detailLoading" class="muted">
              Loading config…
            </div>
            <template v-else-if="detail?.info">
              <div class="kv">
                <div v-for="([k, v]) in infoLines(detail.info as Record<string, unknown>)" :key="k">
                  <span class="muted">{{ k }}</span>
                  <span class="mono-val">{{ v }}</span>
                </div>
              </div>
            </template>
            <div v-else-if="detail?.infoError" class="err" style="margin-top: 0.5rem">
              {{ detail.infoError }}
            </div>

            <div class="toolbar" style="margin-top: 0.85rem">
              <button
                v-for="act in expandActions(a)"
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
                class="input pin-input"
                :placeholder="`${a.version || a.latest || 'version'}…`"
                name="pin-version"
                autocomplete="off"
                spellcheck="false"
              >
              <button type="button" class="btn" :disabled="!!busy" @click="pinVersion(a)">
                Pin version
              </button>
            </div>

            <UserConfigEditor
              :path="userForm.path || `config/apps/${a.id}.yml`"
              :cwd="userForm.cwd"
              :env-rows="userForm.envRows"
              :svc-rows="userForm.svcRows"
              :busy="busy === `${a.id}-user`"
              @update:cwd="userForm.cwd = $event"
              @update:env-rows="userForm.envRows = $event"
              @update:svc-rows="userForm.svcRows = $event"
              @save="saveUserConfig(String(a.id))"
            />

            <pre v-if="plan" class="plan-box">{{ plan }}</pre>
          </div>
        </div>
      </div>
    </div>

    <footer class="page-foot muted">
      Uninstall removes the tool. Purge also deletes its data. Both show a plan first.
    </footer>
  </div>
</template>

<style scoped>
.page-apps {
  display: flex;
  flex-direction: column;
  min-height: 100%;
}
.header-actions {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  flex-shrink: 0;
  flex-wrap: wrap;
}
.header-actions .search {
  width: 14rem;
  max-width: min(40vw, 16rem);
}
@media (max-width: 640px) {
  .header-row {
    flex-direction: column;
    align-items: stretch;
  }
  .header-actions {
    width: 100%;
  }
  .header-actions .search {
    width: 100%;
    max-width: none;
    flex: 1;
  }
}
.apps-content {
  flex: 1;
  gap: 0.65rem;
}
.toolbar-spacer {
  flex: 1;
}
.shown-count,
.row-label,
.note {
  font-size: 0.85rem;
}
.stack-gap {
  width: 1rem;
}
.app-card {
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1rem;
  display: flex;
  flex-direction: column;
  gap: 0.55rem;
}
.app-card.update {
  border-color: var(--amber);
}
.app-card-top {
  display: flex;
  align-items: flex-start;
  gap: 0.75rem;
  flex-wrap: wrap;
}
.app-card-text {
  flex: 1;
  min-width: 0;
}
.meta-line,
.desc {
  font-size: 0.85rem;
  margin-top: 0.15rem;
}
.inline-err {
  margin-top: 0.35rem;
  padding: 0.35rem 0.5rem;
}
.platform-note {
  margin-top: 0.25rem;
  color: var(--amber);
  font-size: 0.85rem;
}
.app-card-ver {
  text-align: end;
  font-size: 0.9rem;
  color: var(--muted);
  flex-shrink: 0;
}
.app-card-ver.warn {
  color: var(--amber);
}
.pin-line {
  font-size: 0.75rem;
  color: var(--amber);
}
.card-actions {
  margin-top: 0.15rem;
}
.app-detail {
  margin-top: 0.35rem;
  padding: 0.75rem 1rem;
  background: var(--panel);
  border-radius: 8px;
}
.section-label {
  margin-top: 0.75rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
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
.pin-input {
  max-width: 12rem;
}
.page-foot {
  padding: 1rem 1.75rem;
  border-top: 1px solid var(--border);
  font-size: 0.9rem;
}
.pill.err {
  background: var(--red-bg);
  color: var(--red);
}
</style>
