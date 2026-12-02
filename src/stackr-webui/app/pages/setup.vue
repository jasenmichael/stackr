<script setup lang="ts">
import {
  currentSelection,
  diff,
  groups,
  isEmptyDiff,
  setupArgs,
  type AppRow,
} from '../utils/setupDiff'

const appsPayload = inject('appsPayload') as Ref<{
  apps?: AppRow[]
  ok?: boolean
  error?: string | null
} | null>
const refresh = inject('stackrRefresh') as () => Promise<void>

const apps = computed(() => appsPayload.value?.apps ?? [])
const sel = ref<Set<string>>(new Set())
const purge = ref<Set<string>>(new Set())
const dirty = ref(false)
const busy = ref(false)
const note = ref('')
const plan = ref('')

watch(
  apps,
  (list) => {
    if (!dirty.value) sel.value = currentSelection(list)
  },
  { immediate: true },
)

const d = computed(() => diff(apps.value, sel.value))
const grouped = computed(() => groups(apps.value))

function appLabel(row: AppRow) {
  return String(row.label || row.id)
}

function oneLine(text: unknown, max: number) {
  const flat = String(text ?? '').split(/\s+/).filter(Boolean).join(' ')
  if (flat.length <= max) return flat
  return `${flat.slice(0, Math.max(0, max - 1))}…`
}

function statusOf(row: AppRow) {
  if (row.valid === false) return { text: 'Invalid', cls: 'err' }
  if (row.installed === true) return { text: 'Installed', cls: 'on' }
  if (row.enabled === true) return { text: 'Enabled', cls: 'warn' }
  return { text: 'Off', cls: '' }
}

function toggle(id: string) {
  dirty.value = true
  const next = new Set(sel.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  sel.value = next
  note.value = ''
  plan.value = ''
}

function setGroup(ids: string[], on: boolean) {
  dirty.value = true
  const next = new Set(sel.value)
  for (const id of ids) {
    if (on) next.add(id)
    else next.delete(id)
  }
  sel.value = next
}

function togglePurge(id: string) {
  const next = new Set(purge.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  purge.value = next
}

function resetSetup() {
  sel.value = currentSelection(apps.value)
  purge.value = new Set()
  dirty.value = false
  note.value = ''
  plan.value = ''
}

async function runPlan() {
  busy.value = true
  note.value = ''
  plan.value = ''
  try {
    const args = setupArgs(sel.value, purge.value, d.value)
    const preview = await stackrAction(args, { dryRun: true })
    if (!preview) return
    plan.value = preview.output || '(empty plan)'
    if (!window.confirm(`Plan for stackr setup:\n\n${plan.value.slice(0, 1500)}\n\nRun it?`)) {
      return
    }
    const res = await stackrAction(args)
    if (!res) return
    note.value = res.output || 'setup ok'
    dirty.value = false
    await refresh()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <div>
    <header class="header">
      <div class="header-row">
        <div>
          <h1>Setup</h1>
          <p>Choose what should be enabled. The plan shows installs and uninstalls first.</p>
        </div>
        <div class="header-actions">
          <button type="button" class="btn" :disabled="busy" @click="resetSetup">
            Reset
          </button>
          <button type="button" class="btn primary" :disabled="busy" @click="runPlan">
            {{ busy ? '…' : 'Review plan' }}
          </button>
        </div>
      </div>
    </header>
    <div class="content">
      <div v-if="appsPayload && appsPayload.ok === false" class="err">
        {{ appsPayload.error }}
      </div>
      <div class="card" :class="{ warn: !isEmptyDiff(d) }">
        <template v-if="isEmptyDiff(d)">
          <div class="muted">
            {{ sel.size }} selected, same as now. Check or uncheck apps below.
            Review plan also installs enabled apps that are missing.
          </div>
        </template>
        <template v-else>
          <div v-if="d.enable.length">
            <span class="muted">enable:</span> {{ d.enable.join(', ') }}
          </div>
          <div v-if="d.disable.length" style="margin-top: 0.35rem">
            <span class="muted">disable:</span> {{ d.disable.join(', ') }}
          </div>
          <div v-if="d.uninstall.length" style="margin-top: 0.35rem">
            <span class="muted">uninstall:</span> {{ d.uninstall.join(', ') }}
          </div>
          <div v-if="d.uninstall.length" class="toolbar" style="margin-top: 0.75rem">
            <span class="muted" style="font-size: 0.85rem">Also purge data for</span>
            <button
              v-for="id in d.uninstall"
              :key="id"
              type="button"
              class="btn"
              :class="{ primary: purge.has(id) }"
              @click="togglePurge(id)"
            >
              {{ id }}
            </button>
          </div>
          <div class="muted" style="margin-top: 0.75rem; font-size: 0.85rem">
            Dependencies are added by the plan. Nothing is pre-selected for purge.
          </div>
        </template>
        <p v-if="note" class="muted" role="status" aria-live="polite" style="margin: 0.75rem 0 0; font-size: 0.85rem">
          {{ note }}
        </p>
        <pre v-if="plan" class="plan-box">{{ plan }}</pre>
      </div>

      <div v-for="g in grouped" :key="g.cat" class="card">
        <div class="card-row">
          <strong>{{ g.cat }} · {{ g.rows.filter(r => sel.has(String(r.id))).length }} of {{ g.rows.length }}</strong>
          <div class="toolbar">
            <button type="button" class="btn" @click="setGroup(g.rows.map(r => String(r.id)), true)">
              All
            </button>
            <button type="button" class="btn" @click="setGroup(g.rows.map(r => String(r.id)), false)">
              None
            </button>
          </div>
        </div>
        <label
          v-for="row in g.rows"
          :key="String(row.id)"
          class="setup-row"
        >
          <input
            type="checkbox"
            :checked="sel.has(String(row.id))"
            @change="toggle(String(row.id))"
          >
          <span class="setup-name">{{ appLabel(row) }}</span>
          <span class="setup-desc muted">{{ oneLine(row.description, 90) }}</span>
          <span class="pill" :class="statusOf(row).cls">{{ statusOf(row).text }}</span>
        </label>
      </div>
    </div>
  </div>
</template>

<style scoped>
.header-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: center;
  flex-shrink: 0;
}

.setup-name {
  width: 11.25rem;
  flex-shrink: 0;
  font-weight: 600;
  font-size: 0.9rem;
}

.setup-desc {
  flex: 1;
  min-width: 0;
  font-size: 0.8rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.setup-row .pill {
  flex-shrink: 0;
  margin-left: auto;
}

.pill.err {
  background: var(--red-bg);
  color: var(--red);
}
</style>
