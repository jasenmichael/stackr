<script setup lang="ts">
type ServiceRow = { id: string; status: string; running: boolean }

const { data: apps, refresh: refreshApps } = await useFetch('/api/apps')
const { data: mcp, refresh: refreshMcp } = await useFetch('/api/mcp-server')
const { data: health } = await useFetch('/api/health')
const {
  data: servicesPayload,
  refresh: refreshServices,
  pending: servicesPending,
} = await useFetch('/api/services')

const servicesBusy = ref<string | null>(null)
const servicesNote = ref('')

async function serviceAction(id: string, action: 'start' | 'stop') {
  servicesBusy.value = id
  servicesNote.value = ''
  try {
    await $fetch(`/api/services/${encodeURIComponent(id)}`, {
      method: 'POST',
      body: { action },
    })
    servicesNote.value = `${action} ${id}`
    await refreshServices()
  }
  catch (e: unknown) {
    servicesNote.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    servicesBusy.value = null
  }
}

const services = computed(() => servicesPayload.value?.services ?? ([] as ServiceRow[]))
</script>

<template>
  <main style="font-family: system-ui; max-width: 40rem; margin: 2rem auto; padding: 0 1rem">
    <h1>stackr webui</h1>
    <p v-if="health">
      health: {{ health.ok ? 'ok' : 'down' }}
    </p>

    <h2>MCP server</h2>
    <p v-if="mcp">
      <span>{{ mcp.running ? 'running' : 'stopped' }}</span>
      <template v-if="mcp.url">
        — <code>{{ mcp.url }}</code>
        <button type="button" @click="navigator.clipboard.writeText(mcp.url)">
          copy URL
        </button>
      </template>
      <span v-else> — start with <code>stackr mcp-server</code></span>
    </p>
    <p>
      <button type="button" @click="refreshMcp()">
        refresh MCP
      </button>
    </p>

    <h2>Services</h2>
    <p>
      Host services under <code>$STACKR_DIR/services</code>. Uses
      <code>stackr services</code>.
    </p>
    <p v-if="servicesPayload && !servicesPayload.ok" style="color: #b91c1c">
      {{ servicesPayload.error || 'could not list services' }}
    </p>
    <p v-else-if="servicesPending">
      Loading services…
    </p>
    <ul v-else-if="services.length">
      <li
        v-for="s in services"
        :key="s.id"
        style="display: flex; gap: 0.75rem; align-items: center; margin: 0.5rem 0"
      >
        <code>{{ s.id }}</code>
        <span>{{ s.status }}</span>
        <button
          v-if="!s.running"
          type="button"
          :disabled="servicesBusy === s.id"
          @click="serviceAction(s.id, 'start')"
        >
          start
        </button>
        <button
          v-else
          type="button"
          :disabled="servicesBusy === s.id"
          @click="serviceAction(s.id, 'stop')"
        >
          stop
        </button>
      </li>
    </ul>
    <p v-else>
      No host services yet. Add <code>$STACKR_DIR/services/&lt;id&gt;/service.yml</code>.
    </p>
    <p>
      <button type="button" @click="refreshServices()">
        refresh services
      </button>
      <span v-if="servicesNote"> — {{ servicesNote }}</span>
    </p>

    <h2>Apps</h2>
    <ul v-if="Array.isArray(apps) && apps.length">
      <li v-for="(a, i) in apps" :key="i">
        {{ typeof a === 'object' && a && 'id' in a ? a.id : a }}
      </li>
    </ul>
    <p v-else>
      No apps (is <code>stackr</code> on PATH?).
    </p>
    <p>
      <button type="button" @click="refreshApps()">
        refresh apps
      </button>
    </p>

    <h2>First run</h2>
    <p>
      Packages should match the CLI version. Install
      <code>stackr-mcp</code>, <code>stackr-mcp-server</code>, and
      <code>stackr-services</code> from the same release, or build this workspace.
    </p>
  </main>
</template>
