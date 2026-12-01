<script setup lang="ts">
const health = inject('health') as Ref<{ ok?: boolean; bin?: string; dir?: string } | null>
const refresh = inject('stackrRefresh') as () => Promise<void>
</script>

<template>
  <div>
    <header class="header">
      <h1>Settings</h1>
      <p>Directory and CLI the web UI talks to. Set STACKR_DIR / STACKR_BIN in the process env.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <button type="button" class="btn" @click="refresh()">
          Refresh
        </button>
      </div>
      <div class="card">
        <div class="muted" style="font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.04em">
          STACKR_DIR
        </div>
        <div style="margin-top: 0.35rem">
          <code>{{ health?.dir || '—' }}</code>
        </div>
      </div>
      <div class="card">
        <div class="muted" style="font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.04em">
          stackr binary
        </div>
        <div style="margin-top: 0.35rem">
          <code>{{ health?.bin || '—' }}</code>
        </div>
      </div>
      <div class="card muted">
        Prefer <code>cargo run -p stackr-cli -- webui</code> or
        <code>STACKR_BIN=/path/to/stackr pnpm run dev</code> so the API finds the CLI.
      </div>
    </div>
  </div>
</template>
