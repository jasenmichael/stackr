<script setup lang="ts">
const appsPayload = inject('appsPayload') as Ref<{
  apps?: Array<Record<string, unknown>>
  ok?: boolean
  error?: string | null
  bin?: string
} | null>
const refresh = inject('stackrRefresh') as () => Promise<void>
const hasUpdate = inject('hasUpdate') as (a: Record<string, unknown>) => boolean

const q = ref('')
const filter = ref<'all' | 'installed' | 'enabled' | 'off' | 'updates' | 'pinned'>('all')
const expanded = ref<string | null>(null)
const busy = ref<string | null>(null)
const note = ref('')
const plan = ref('')
const pinDraft = ref('')
const detail = ref<{
  path?: string | null
  info?: Record<string, unknown> | null
  infoError?: string | null
  userConfig?: {
    path: string
    exists: boolean
    raw: string
    parsed: {
      cwd?: string | null
      service_env?: Record<string, string>
      services?: Array<{ id: string; port?: number | null; url?: string | null; cwd?: string | null }>
    }
  }
} | null>(null)
const userForm = reactive({
  cwd: '',
  envText: '',
  servicesText: '',
})
const detailLoading = ref(false)

const apps = computed(() => {
  let all = appsPayload.value?.apps ?? []
  const needle = q.value.trim().toLowerCase()
  if (needle) {
    all = all.filter((a) => {
      const id = String(a.id ?? '')
      const label = String(a.label ?? a.name ?? '')
      const desc = String(a.description ?? '')
      return `${id} ${label} ${desc}`.toLowerCase().includes(needle)
    })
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

async function loadDetail(id: string) {
  detailLoading.value = true
  detail.value = null
  try {
    const d = await $fetch<NonNullable<typeof detail.value>>(`/api/apps/${encodeURIComponent(id)}`)
    detail.value = d
    const p = d.userConfig?.parsed
    userForm.cwd = p?.cwd ? String(p.cwd) : ''
    const env = p?.service_env || {}
    userForm.envText = Object.entries(env).map(([k, v]) => `${k}=${v}`).join('\n')
    userForm.servicesText = (p?.services || [])
      .map((s) => {
        const bits = [`id=${s.id}`]
        if (s.port != null) bits.push(`port=${s.port}`)
        if (s.url) bits.push(`url=${s.url}`)
        if (s.cwd) bits.push(`cwd=${s.cwd}`)
        return bits.join(' ')
      })
      .join('\n')
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    detailLoading.value = false
  }
}

function toggle(id: string) {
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
  pinDraft.value = ''
  void loadDetail(id)
}

type Action = { key: string; label: string; args: string[]; danger?: boolean; plan?: boolean }

function actionsFor(a: Record<string, unknown>): Action[] {
  const id = String(a.id)
  const valid = a.valid !== false
  const platformOk = a.platform_ok !== false
  const runnable = valid && platformOk
  const out: Action[] = []
  if (a.enabled === true) {
    out.push({ key: 'disable', label: 'Disable', args: ['disable', id], plan: true })
  }
  else if (runnable) {
    out.push({ key: 'enable', label: 'Enable', args: ['enable', id], plan: true })
  }
  if (!runnable) {
    if (a.installed === true) {
      out.push({ key: 'uninstall', label: 'Uninstall', args: ['uninstall', id], danger: true, plan: true })
    }
    return out.map(x => ({ ...x, key: `${id}-${x.key}` }))
  }
  if (a.installed === true) {
    out.push({ key: 'check', label: 'Check', args: ['check', id, '--refresh'] })
    out.push({ key: 'update', label: 'Update', args: ['update', id, '--refresh'], plan: true })
    out.push({ key: 'reinstall', label: 'Reinstall', args: ['install', id, '--force'], plan: true })
    out.push({ key: 'uninstall', label: 'Uninstall', args: ['uninstall', id], danger: true, plan: true })
    out.push({ key: 'purge', label: 'Purge', args: ['disable', id, '--purge'], danger: true, plan: true })
    const pin = String(a.pin ?? '').trim()
    const version = String(a.version ?? '').trim()
    if (pin) {
      out.push({ key: 'unpin', label: 'Unpin', args: ['app', 'pin', id, '--clear'] })
    }
    else if (version) {
      out.push({ key: 'pin', label: 'Pin current', args: ['app', 'pin', id, version] })
    }
  }
  else {
    if (a.enabled === true) out.push({ key: 'check', label: 'Check', args: ['check', id, '--refresh'] })
    out.push({ key: 'install', label: 'Install', args: ['install', id], plan: true })
    if (a.enabled === true) {
      out.push({ key: 'purge', label: 'Purge', args: ['disable', id, '--purge'], danger: true, plan: true })
    }
  }
  return out.map(x => ({ ...x, key: `${id}-${x.key}` }))
}

async function runAction(a: Record<string, unknown>, act: Action) {
  const id = String(a.id)
  busy.value = act.key
  note.value = ''
  plan.value = ''
  try {
    if (act.plan) {
      const preview = await stackrAction(act.args, { dryRun: true })
      if (!preview) return
      plan.value = preview.output || '(empty plan)'
      if (!window.confirm(`Plan for stackr ${act.args.join(' ')}:\n\n${plan.value.slice(0, 1500)}\n\nRun it?`)) {
        return
      }
    }
    else if (!window.confirm(`Run stackr ${act.args.join(' ')}?`)) {
      return
    }
    const res = await stackrAction(act.args)
    if (!res) return
    note.value = res.output || `${act.label} ${id} ok`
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

async function pinVersion(a: Record<string, unknown>) {
  const id = String(a.id)
  const v = pinDraft.value.trim()
  if (!v || v.startsWith('-')) {
    note.value = 'Enter a version (no leading -).'
    return
  }
  await runAction(a, { key: `${id}-pin-ver`, label: 'Pin version', args: ['app', 'pin', id, v] })
}

function infoLines(info: Record<string, unknown> | null | undefined): Array<[string, string]> {
  if (!info) return []
  const fm = (info.frontmatter || {}) as Record<string, unknown>
  const resolved = (info.resolved || {}) as Record<string, unknown>
  const cmd = (v: unknown) => {
    if (!v || typeof v !== 'object') return null
    const o = v as Record<string, unknown>
    if (typeof o.script === 'string') return o.script
    if (typeof o.kind === 'string') return String(o.kind)
    return JSON.stringify(v)
  }
  const lines: Array<[string, string]> = []
  if (info.file) lines.push(['file', String(info.file)])
  if (fm.source) lines.push(['source', typeof fm.source === 'object' ? JSON.stringify(fm.source) : String(fm.source)])
  if (Array.isArray(fm.depends)) lines.push(['depends', fm.depends.map(String).join(', ')])
  if (Array.isArray(fm.exposes)) lines.push(['exposes', fm.exposes.map(String).join(', ')])
  if (fm.sudo != null) lines.push(['sudo', fm.sudo ? 'yes' : 'no'])
  for (const [k, key] of [['install', 'install'], ['update', 'update'], ['uninstall', 'uninstall'], ['purge', 'purge']] as const) {
    const t = cmd(resolved[key])
    if (t) lines.push([k, t])
  }
  if (Array.isArray(fm.services) && fm.services.length) {
    lines.push(['services', fm.services.map((s: unknown) => {
      const o = s as Record<string, unknown>
      return `${o.id || '?'} (${o.type || 'service'})`
    }).join(', ')])
  }
  return lines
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
    const services: Array<{ id: string; port?: number | null; url?: string | null; cwd?: string | null }> = []
    for (const line of userForm.servicesText.split('\n')) {
      const t = line.trim()
      if (!t || t.startsWith('#')) continue
      const parts = t.split(/\s+/)
      const row: { id: string; port?: number | null; url?: string | null; cwd?: string | null } = { id: '' }
      for (const p of parts) {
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
      body: {
        cwd: userForm.cwd.trim() || null,
        service_env,
        services,
      },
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
      <p>Expand a row for config, pin, purge, and per-app service overrides (same as desktop).</p>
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
        <span v-if="note" class="muted" style="font-size: 0.85rem">{{ note }}</span>
      </div>
      <div v-if="appsPayload && appsPayload.ok === false" class="err">
        {{ appsPayload.error }}
      </div>
      <div v-else-if="!apps.length" class="card muted">
        No apps match.
      </div>
      <div v-else class="app-list">
        <button
          v-for="a in apps"
          :key="String(a.id)"
          type="button"
          class="app-row"
          :class="{ open: expanded === a.id }"
          :aria-expanded="expanded === a.id"
          @click="toggle(String(a.id))"
        >
          <div class="app-row-main">
            <div class="app-row-text">
              <strong>{{ a.id }}</strong>
              <div v-if="a.description" class="muted" style="font-size: 0.85rem; margin-top: 0.2rem">
                {{ a.description }}
              </div>
            </div>
            <div class="app-row-meta">
              <span class="pill" :class="statusOf(a).cls">{{ statusOf(a).text }}</span>
              <span v-if="hasUpdate(a)" class="pill warn">update</span>
              <span v-if="a.pin" class="pill warn">pin {{ a.pin }}</span>
              <span class="muted" style="font-size: 0.85rem">{{ a.version || '—' }}</span>
              <span class="muted" style="font-size: 0.85rem">{{ a.category || '—' }}</span>
            </div>
          </div>
          <div
            v-if="expanded === a.id"
            class="app-detail"
            @click.stop
          >
            <div class="app-facts muted" style="font-size: 0.85rem">
              <div>enabled: {{ a.enabled ? 'yes' : 'no' }}</div>
              <div>installed: {{ a.installed ? 'yes' : 'no' }}</div>
              <div v-if="a.pin">
                pin: {{ a.pin }}
              </div>
              <div v-if="a.latest">
                latest: {{ a.latest }}
              </div>
              <div v-if="detail?.path">
                path: <code>{{ detail.path }}</code>
              </div>
            </div>

            <div v-if="detailLoading" class="muted" style="margin-top: 0.75rem">
              Loading config…
            </div>
            <div v-else-if="detail?.infoError" class="err" style="margin-top: 0.75rem">
              {{ detail.infoError }}
            </div>
            <div v-else-if="detail?.info" class="app-facts" style="margin-top: 0.75rem; font-size: 0.85rem">
              <div v-for="([k, v]) in infoLines(detail.info)" :key="k">
                <span class="muted">{{ k }}:</span> {{ v }}
              </div>
            </div>

            <div class="toolbar" style="margin-top: 0.75rem">
              <button
                v-for="act in actionsFor(a)"
                :key="act.key"
                type="button"
                class="btn"
                :class="{ primary: act.args[0] === 'install' || act.args[0] === 'enable', danger: act.danger }"
                :disabled="busy === act.key"
                @click="runAction(a, act)"
              >
                {{ busy === act.key ? '…' : act.label }}
              </button>
            </div>

            <div v-if="a.installed === true" class="toolbar" style="margin-top: 0.75rem">
              <input v-model="pinDraft" class="input" style="max-width: 10rem" placeholder="1.8.2">
              <button type="button" class="btn" :disabled="!!busy" @click="pinVersion(a)">
                Pin version
              </button>
            </div>

            <div class="card" style="margin-top: 0.75rem; background: var(--bg)">
              <strong>User config</strong>
              <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
                {{ detail?.userConfig?.path || `config/apps/${a.id}.yml` }}
                — cwd, service_env, per-service port/url. Recipe stays source of truth.
              </div>
              <label class="muted" style="display: block; margin-top: 0.75rem; font-size: 0.8rem">cwd</label>
              <input v-model="userForm.cwd" class="input" placeholder="~/… or leave blank">
              <label class="muted" style="display: block; margin-top: 0.5rem; font-size: 0.8rem">service_env (KEY=value per line)</label>
              <textarea v-model="userForm.envText" class="input" rows="3" style="max-width: 100%; font-family: var(--mono)" />
              <label class="muted" style="display: block; margin-top: 0.5rem; font-size: 0.8rem">services (id=… port=… url=… cwd=… per line)</label>
              <textarea v-model="userForm.servicesText" class="input" rows="3" style="max-width: 100%; font-family: var(--mono)" />
              <div class="toolbar" style="margin-top: 0.5rem">
                <button
                  type="button"
                  class="btn primary"
                  :disabled="busy === `${a.id}-user`"
                  @click="saveUserConfig(String(a.id))"
                >
                  {{ busy === `${a.id}-user` ? '…' : 'Save user config' }}
                </button>
              </div>
            </div>

            <pre v-if="plan && expanded === a.id" class="plan-box">{{ plan }}</pre>
          </div>
        </button>
      </div>
    </div>
  </div>
</template>
