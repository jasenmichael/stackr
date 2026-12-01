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
</script>

<template>
  <div>
    <header class="header">
      <h1>Apps</h1>
      <p>Each row is a recipe under apps/. Installed means on a fresh login-shell PATH.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <input v-model="q" class="input" type="search" placeholder="Search id, label, description">
        <button type="button" class="btn" @click="refresh()">
          Refresh
        </button>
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
      <div v-else class="card" style="padding: 0.35rem 0.75rem">
        <table class="table">
          <thead>
            <tr>
              <th>Id</th>
              <th>Status</th>
              <th>Version</th>
              <th>Category</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="a in apps" :key="String(a.id)">
              <td>
                <strong>{{ a.id }}</strong>
                <div v-if="a.description" class="muted" style="font-size: 0.85rem">
                  {{ a.description }}
                </div>
              </td>
              <td>
                <span class="pill" :class="statusOf(a).cls">{{ statusOf(a).text }}</span>
                <span v-if="hasUpdate(a)" class="pill warn" style="margin-left: 0.35rem">update</span>
              </td>
              <td class="muted">
                {{ a.version || '—' }}
              </td>
              <td class="muted">
                {{ a.category || '—' }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </div>
</template>
