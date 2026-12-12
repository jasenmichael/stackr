<script setup lang="ts">
import { fixesForIssue, kindLabel } from '../utils/doctorFixes'

const doctorPayload = inject('doctorPayload') as Ref<{
  issues?: Array<Record<string, unknown>>
  ok?: boolean
  error?: string | null
} | null>
const refresh = inject('stackrRefresh') as () => Promise<void>
const { data: settings, refresh: refreshSettings } = await useFetch('/api/settings')

const issues = computed(() => doctorPayload.value?.issues ?? [])
const busy = ref('')
const note = ref('')
const checking = ref(false)
const host = computed(() => (settings.value?.host || null) as Record<string, unknown> | null)

function hostLine(h: Record<string, unknown> | null) {
  if (!h) return 'No host profile yet.'
  const distro = (h.distro || {}) as Record<string, unknown>
  const distroBit = distro.id ? `${distro.id}${distro.version_id ? ` ${distro.version_id}` : ''}` : ''
  return [h.os, h.arch, distroBit, h.libc, h.env].filter(Boolean).join(' · ')
}
function hostManagers(h: Record<string, unknown> | null) {
  const managers = (h?.managers || {}) as Record<string, { available?: boolean }>
  return Object.entries(managers).filter(([, v]) => v?.available).map(([id]) => id).sort()
}

const heading = computed(() => {
  if (checking.value) return 'Checking the stack…'
  return `Diagnosis · ${issues.value.length} issues`
})

async function check() {
  checking.value = true
  note.value = ''
  try {
    await Promise.all([refresh(), refreshSettings()])
  }
  finally {
    checking.value = false
  }
}

async function rescanHost() {
  busy.value = 'host-scan'
  note.value = ''
  try {
    const res = await stackrRun(['host', 'scan'], { withPlan: false })
    if (!res) return
    note.value = res.output || 'host scan ok'
    await refreshSettings()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}

async function runFix(key: string, args: string[]) {
  busy.value = key
  note.value = ''
  try {
    const wantsPlan = ['enable', 'disable', 'install', 'uninstall', 'update', 'setup', 'core', 'adopt', 'init'].includes(args[0] || '')
      || (args[0] === 'stack')
    const res = await stackrRun(args, { withPlan: wantsPlan })
    if (!res) return
    note.value = res.output || 'ok'
    await refresh()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}

function detailOf(issue: Record<string, unknown>): string {
  const errors = Array.isArray(issue.errors)
    ? issue.errors.map(String).filter(Boolean).join('\n')
    : ''
  const choices = Array.isArray(issue.choices) ? issue.choices.map(String) : []
  const forget = choices.includes('forget-record')
    ? 'Forgetting the install record has no separate stackr command.'
    : ''
  return [errors, forget].filter(Boolean).join('\n')
}
</script>

<template>
  <div class="page-doctor">
    <header class="header">
      <h1>Doctor</h1>
      <p>Problems only. One fix at a time.</p>
    </header>
    <div class="content doctor-content">
      <div class="diag-row">
        <span class="muted diag-heading">{{ heading }}</span>
        <button type="button" class="btn" :disabled="checking" @click="check">
          {{ checking ? '…' : 'Check' }}
        </button>
      </div>
      <div class="card host-card">
        <strong>Host</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">{{ hostLine(host) }}</div>
        <div v-if="hostManagers(host).length" class="muted" style="margin-top: 0.25rem; font-size: 0.8rem">
          Managers: {{ hostManagers(host).join(', ') }}
        </div>
        <div class="toolbar" style="margin-top: 0.65rem">
          <button type="button" class="btn" :disabled="!!busy" @click="rescanHost">
            {{ busy === 'host-scan' ? '…' : 'Rescan host' }}
          </button>
          <NuxtLink class="btn" to="/settings">Settings</NuxtLink>
        </div>
      </div>
      <p v-if="note" class="muted note" role="status" aria-live="polite">{{ note }}</p>
      <div v-if="doctorPayload && doctorPayload.ok === false" class="err">
        {{ doctorPayload.error }}
      </div>
      <div v-else-if="!issues.length" class="card empty-card">
        <p class="muted">No issues found. Enabled apps look healthy.</p>
        <NuxtLink class="btn" to="/">
          Back to Dashboard
        </NuxtLink>
      </div>
      <div
        v-for="(issue, i) in issues"
        :key="i"
        class="card issue-card"
        :class="{ warn: fixesForIssue(issue).length > 0 }"
      >
        <div class="kind">
          {{ kindLabel(issue) }}
        </div>
        <div class="msg">
          {{ issue.message || issue.summary || JSON.stringify(issue) }}
        </div>
        <div v-if="issue.app" class="toolbar app-row">
          <span class="muted app-id">{{ issue.app }}</span>
          <NuxtLink class="btn" :to="{ path: '/apps', query: { q: String(issue.app) } }">
            Show app
          </NuxtLink>
        </div>
        <div v-if="detailOf(issue)" class="muted detail">
          {{ detailOf(issue) }}
        </div>
        <div v-if="fixesForIssue(issue).length" class="fix-row">
          <div
            v-for="(fix, j) in fixesForIssue(issue)"
            :key="j"
            class="fix-col"
          >
            <button
              type="button"
              class="btn"
              :class="{ primary: j === 0 }"
              :disabled="busy === `${i}-${j}`"
              @click="runFix(`${i}-${j}`, fix.args)"
            >
              {{ busy === `${i}-${j}` ? '…' : fix.label }}
            </button>
            <code class="muted cmd">stackr {{ fix.args.join(' ') }}</code>
          </div>
        </div>
      </div>
    </div>
    <p class="page-hint muted">
      Check reloads issues. A fix asks before it runs.
    </p>
  </div>
</template>

<style scoped>
.doctor-content {
  gap: 0.5rem;
}

.diag-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  flex-wrap: wrap;
}

.diag-heading {
  font-size: 0.9rem;
}

.note {
  margin: 0;
  font-size: 0.85rem;
}

.issue-card {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 1rem;
}

.kind {
  font-size: 0.75rem;
  color: var(--turquoise);
}

.msg {
  font-size: 0.9rem;
}

.app-row {
  margin: 0;
}

.app-id {
  font-size: 0.85rem;
}

.detail {
  font-size: 0.85rem;
  white-space: pre-wrap;
}

.fix-row {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: flex-start;
}

.fix-col {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 0.25rem;
}

.cmd {
  font-size: 0.75rem;
  font-family: var(--mono);
}

.page-hint {
  margin: 0;
  padding: 0.75rem 1.75rem 1.25rem;
  font-size: 0.85rem;
  border-top: 1px solid var(--border);
}
</style>
