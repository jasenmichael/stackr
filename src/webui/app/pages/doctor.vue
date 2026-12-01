<script setup lang="ts">
const doctorPayload = inject('doctorPayload') as Ref<{
  issues?: Array<Record<string, unknown>>
  ok?: boolean
  error?: string | null
} | null>
const refresh = inject('stackrRefresh') as () => Promise<void>

const issues = computed(() => doctorPayload.value?.issues ?? [])
</script>

<template>
  <div>
    <header class="header">
      <h1>Doctor</h1>
      <p>Problems only. Fixes still run from the CLI or desktop window.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <button type="button" class="btn" @click="refresh()">
          Refresh
        </button>
      </div>
      <div v-if="doctorPayload && doctorPayload.ok === false" class="err">
        {{ doctorPayload.error }}
      </div>
      <div v-else-if="!issues.length" class="card muted">
        No issues.
      </div>
      <div v-for="(issue, i) in issues" :key="i" class="card">
        <strong>{{ issue.kind || issue.id || 'issue' }}</strong>
        <div class="muted" style="margin-top: 0.35rem">
          {{ issue.message || issue.summary || JSON.stringify(issue) }}
        </div>
        <div v-if="issue.fix || issue.argv" class="muted" style="margin-top: 0.5rem; font-size: 0.85rem">
          <code>{{ Array.isArray(issue.fix) ? issue.fix.join(' ') : (issue.argv || issue.fix) }}</code>
        </div>
      </div>
    </div>
  </div>
</template>
