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
      <h1>Setup</h1>
      <p>Pick apps that should be enabled. Review plan before anything changes (same as desktop).</p>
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
        <div class="toolbar" style="margin-top: 1rem">
          <button type="button" class="btn primary" :disabled="busy" @click="runPlan">
            {{ busy ? '…' : 'Review plan' }}
          </button>
          <button type="button" class="btn" @click="refresh()">
            Refresh
          </button>
          <span v-if="note" class="muted" style="font-size: 0.85rem">{{ note }}</span>
        </div>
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
          <span>
            <strong>{{ row.id }}</strong>
            <span v-if="row.description" class="muted" style="margin-left: 0.5rem; font-size: 0.85rem">
              {{ row.description }}
            </span>
          </span>
        </label>
      </div>
    </div>
  </div>
</template>
