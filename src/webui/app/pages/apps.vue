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
const expanded = ref<string | null>(null)
const busy = ref<string | null>(null)
const note = ref('')

const apps = computed(() => {
  const all = appsPayload.value?.apps ?? []
  const needle = q.value.trim().toLowerCase()
  if (!needle) return all
  return all.filter((a) => {
    const id = String(a.id ?? '')
    const label = String(a.label ?? a.name ?? '')
    const desc = String(a.description ?? '')
    return `${id} ${label} ${desc}`.toLowerCase().includes(needle)
  })
})

function statusOf(a: Record<string, unknown>) {
  if (a.installed === true) return { text: 'installed', cls: 'on' }
  if (a.enabled === true) return { text: 'enabled', cls: 'warn' }
  return { text: 'off', cls: '' }
}

function toggle(id: string) {
  expanded.value = expanded.value === id ? null : id
  note.value = ''
}

type Action = { key: string; label: string; cmd: string; extra?: string[]; danger?: boolean }

function actionsFor(a: Record<string, unknown>): Action[] {
  const id = String(a.id)
  const valid = a.valid !== false
  const platformOk = a.platform_ok !== false
  const runnable = valid && platformOk
  const out: Action[] = []
  if (a.enabled === true) {
    out.push({ key: 'disable', label: 'Disable', cmd: 'disable' })
  }
  else if (runnable) {
    out.push({ key: 'enable', label: 'Enable', cmd: 'enable' })
  }
  if (!runnable) {
    if (a.installed === true) {
      out.push({ key: 'uninstall', label: 'Uninstall', cmd: 'uninstall', danger: true })
    }
    return out
  }
  if (a.installed === true) {
    out.push({ key: 'check', label: 'Check', cmd: 'check' })
    out.push({ key: 'update', label: 'Update', cmd: 'update', extra: ['--refresh'] })
    out.push({ key: 'reinstall', label: 'Reinstall', cmd: 'install', extra: ['--force'] })
    out.push({ key: 'uninstall', label: 'Uninstall', cmd: 'uninstall', danger: true })
  }
  else {
    if (a.enabled === true) {
      out.push({ key: 'check', label: 'Check', cmd: 'check' })
    }
    out.push({ key: 'install', label: 'Install', cmd: 'install' })
  }
  return out.map(x => ({ ...x, key: `${id}-${x.key}` }))
}

async function runAction(a: Record<string, unknown>, act: Action) {
  const id = String(a.id)
  if (!window.confirm(`Run stackr ${act.cmd} ${id}${act.extra?.length ? ' ' + act.extra.join(' ') : ''}?`)) {
    return
  }
  busy.value = act.key
  note.value = ''
  try {
    const res = await $fetch<{ output?: string }>('/api/run', {
      method: 'POST',
      body: { cmd: act.cmd, id, extra: act.extra ?? [] },
    })
    note.value = res.output || `${act.cmd} ${id} ok`
    await refresh()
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
  <div>
    <header class="header">
      <h1>Apps</h1>
      <p>Click a row for details and actions. Installed means on a fresh login-shell PATH.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <input v-model="q" class="input" type="search" placeholder="Search id, label, description">
        <button type="button" class="btn" @click="refresh()">
          Refresh
        </button>
        <span v-if="note" class="muted" style="font-size: 0.85rem">{{ note }}</span>
      </div>
      <div v-if="appsPayload && appsPayload.ok === false" class="err">
        {{ appsPayload.error }}
        <div class="muted" style="margin-top: 0.35rem">
          bin: {{ appsPayload.bin }}
        </div>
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
              <div v-if="a.valid === false" class="err" style="margin-top: 0.5rem">
                invalid recipe
              </div>
              <div v-if="a.platform_ok === false" class="muted" style="margin-top: 0.35rem; color: var(--amber)">
                not this platform
              </div>
            </div>
            <div class="toolbar" style="margin-top: 0.75rem">
              <button
                v-for="act in actionsFor(a)"
                :key="act.key"
                type="button"
                class="btn"
                :class="{ primary: act.cmd === 'install' || act.cmd === 'enable', danger: act.danger }"
                :disabled="busy === act.key"
                @click="runAction(a, act)"
              >
                {{ busy === act.key ? '…' : act.label }}
              </button>
            </div>
          </div>
        </button>
      </div>
    </div>
  </div>
</template>
