<script setup lang="ts">
const { data, refresh, pending } = await useFetch('/api/stacks')

const rows = computed(() => {
  const d = data.value?.data as {
    core?: { version?: string; apps?: string[] }
    stacks?: Record<string, {
      kind?: string
      source?: string
      ref?: string
      apps?: string[]
      synced_at?: string
    }>
  } | null
  if (!d) return [] as Array<Record<string, unknown>>
  const out: Array<Record<string, unknown>> = []
  if (d.core) {
    out.push({
      name: 'core',
      kind: 'core',
      source: 'embedded in the stackr binary',
      apps: d.core.apps ?? [],
      version: d.core.version,
    })
  }
  for (const [name, s] of Object.entries(d.stacks ?? {})) {
    out.push({
      name,
      kind: s.kind || 'stack',
      source: s.source,
      ref: s.ref,
      apps: s.apps ?? [],
      synced_at: s.synced_at,
    })
  }
  return out
})
</script>

<template>
  <div>
    <header class="header">
      <h1>Stacks</h1>
      <p>App collections copied into apps/. Core is built into the CLI.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <button type="button" class="btn" :disabled="pending" @click="refresh()">
          Refresh
        </button>
      </div>
      <div v-if="data && data.ok === false" class="err">
        {{ data.error }}
      </div>
      <div v-else-if="pending" class="muted">
        Loading stacks…
      </div>
      <div v-else-if="!rows.length" class="card muted">
        No stacks.
      </div>
      <div v-for="row in rows" :key="String(row.name)" class="card">
        <div class="card-row">
          <div>
            <strong>{{ row.name }}</strong>
            <span class="pill" style="margin-left: 0.5rem">{{ row.kind }}</span>
            <div class="muted" style="margin-top: 0.35rem; font-size: 0.9rem">
              {{ row.source }}
              <template v-if="row.ref">
                @ {{ row.ref }}
              </template>
            </div>
            <div v-if="Array.isArray(row.apps) && row.apps.length" class="muted" style="margin-top: 0.5rem; font-size: 0.85rem">
              {{ row.apps.join(', ') }}
            </div>
          </div>
          <div v-if="row.version || row.synced_at" class="muted" style="font-size: 0.85rem">
            {{ row.version || row.synced_at }}
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
