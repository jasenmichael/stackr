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
const plan = ref('')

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
  plan.value = ''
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
    out.push({ key: 'check', label: 'Check', args: ['check', id] })
    out.push({ key: 'update', label: 'Update', args: ['update', id, '--refresh'], plan: true })
    out.push({ key: 'reinstall', label: 'Reinstall', args: ['install', id, '--force'], plan: true })
    out.push({ key: 'uninstall', label: 'Uninstall', args: ['uninstall', id], danger: true, plan: true })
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
    if (a.enabled === true) out.push({ key: 'check', label: 'Check', args: ['check', id] })
    out.push({ key: 'install', label: 'Install', args: ['install', id], plan: true })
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
      <p>Click a row for details and actions (same commands as the desktop window).</p>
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
            <pre v-if="plan && expanded === a.id" class="plan-box">{{ plan }}</pre>
          </div>
        </button>
      </div>
    </div>
  </div>
</template>
