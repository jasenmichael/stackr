<script setup lang="ts">
const { data: apps } = await useFetch('/api/apps')
const { data: mcp } = await useFetch('/api/mcp-server')
const { data: health } = await useFetch('/api/health')
</script>

<template>
  <main style="font-family: system-ui; max-width: 40rem; margin: 2rem auto; padding: 0 1rem">
    <h1>stackr webui</h1>
    <p v-if="health">health: {{ health.ok ? 'ok' : 'down' }}</p>

    <h2>MCP server</h2>
    <p v-if="mcp">
      <span>{{ mcp.running ? 'running' : 'stopped' }}</span>
      <template v-if="mcp.url">
        — <code>{{ mcp.url }}</code>
        <button type="button" @click="navigator.clipboard.writeText(mcp.url)">copy URL</button>
      </template>
      <span v-else> — start with <code>stackr mcp-server</code></span>
    </p>

    <h2>Apps</h2>
    <ul v-if="Array.isArray(apps) && apps.length">
      <li v-for="(a, i) in apps" :key="i">
        {{ typeof a === 'object' && a && 'id' in a ? a.id : a }}
      </li>
    </ul>
    <p v-else>No apps (is <code>stackr</code> on PATH?).</p>

    <h2>First run</h2>
    <p>
      Companions should match the CLI version. Install
      <code>stackr-mcp</code>, <code>stackr-mcp-server</code>, and
      <code>stackr-services</code> from the same release, or build this workspace.
    </p>
  </main>
</template>
