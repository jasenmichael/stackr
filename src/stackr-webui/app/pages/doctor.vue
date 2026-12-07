<script setup lang="ts">
import { fixesForIssue, kindLabel } from '../utils/doctorFixes'

const doctorPayload = inject('doctorPayload') as Ref<{
  issues?: Array<Record<string, unknown>>
  ok?: boolean
  error?: string | null
} | null>
const refresh = inject('stackrRefresh') as () => Promise<void>

const issues = computed(() => doctorPayload.value?.issues ?? [])
const busy = ref('')
const note = ref('')
const checking = ref(false)

const heading = computed(() => {
  if (checking.value) return 'Checking the stack…'
  return `Diagnosis · ${issues.value.length} issues`
})

async function check() {
  checking.value = true
  note.value = ''
  try {
    await refresh()
  }
  finally {
    checking.value = false
  }
}

async function runFix(key: string, args: string[]) {
  busy.value = key
  note.value = ''
  try {
    const wantsPlan = ['enable', 'disable', 'install', 'uninstall', 'update', 'setup', 'core'].includes(args[0] || '')
      || (args[0] === 'stack')
    if (wantsPlan) {
      const preview = await stackrAction(args, { dryRun: true })
      if (!preview) return
      if (!window.confirm(`Plan for stackr ${args.join(' ')}:\n\n${(preview.output || '').slice(0, 1500)}\n\nRun it?`)) {
        return
      }
    }
    else if (!window.confirm(`Run stackr ${args.join(' ')}?`)) {
      return
    }
    const res = await stackrAction(args)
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
      <p v-if="note" class="muted note" role="status" aria-live="polite">{{ note }}</p>
      <div v-if="doctorPayload && doctorPayload.ok === false" class="err">
        {{ doctorPayload.error }}
      </div>
      <div v-else-if="!issues.length" class="muted">
        No issues found.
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
