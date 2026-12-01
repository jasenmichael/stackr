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
  <div>
    <header class="header">
      <h1>Doctor</h1>
      <p>Problems only. One fix at a time.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <button type="button" class="btn" @click="refresh()">
          Check
        </button>
        <span v-if="note" class="muted" style="font-size: 0.85rem">{{ note }}</span>
      </div>
      <div v-if="doctorPayload && doctorPayload.ok === false" class="err">
        {{ doctorPayload.error }}
      </div>
      <div v-else-if="!issues.length" class="card muted">
        No issues found.
      </div>
      <div
        v-for="(issue, i) in issues"
        :key="i"
        class="card"
        :class="{ warn: fixesForIssue(issue).length > 0 }"
      >
        <div class="pill warn">
          {{ kindLabel(issue) }}
        </div>
        <div style="margin-top: 0.5rem">
          {{ issue.message || issue.summary || JSON.stringify(issue) }}
        </div>
        <div v-if="issue.app" class="toolbar" style="margin-top: 0.5rem">
          <span class="muted" style="font-size: 0.85rem">{{ issue.app }}</span>
          <NuxtLink class="btn" :to="`/apps`">
            Show app
          </NuxtLink>
        </div>
        <div v-if="detailOf(issue)" class="muted" style="margin-top: 0.5rem; font-size: 0.85rem; white-space: pre-wrap">
          {{ detailOf(issue) }}
        </div>
        <div v-if="fixesForIssue(issue).length" class="toolbar" style="margin-top: 0.75rem; align-items: flex-start">
          <div
            v-for="(fix, j) in fixesForIssue(issue)"
            :key="j"
            style="display: flex; flex-direction: column; gap: 0.25rem"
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
            <code class="muted" style="font-size: 0.75rem">stackr {{ fix.args.join(' ') }}</code>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
