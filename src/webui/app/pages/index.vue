<script setup lang="ts">
const appsPayload = inject('appsPayload') as Ref<{ apps?: Array<Record<string, unknown>>; ok?: boolean; error?: string | null } | null>
const doctorPayload = inject('doctorPayload') as Ref<{ issues?: unknown[]; ok?: boolean } | null>
const servicesPayload = inject('servicesPayload') as Ref<{ services?: Array<{ running?: boolean }>; ok?: boolean } | null>
const refresh = inject('stackrRefresh') as () => Promise<void>

const apps = computed(() => appsPayload.value?.apps ?? [])
const total = computed(() => apps.value.length)
const enabled = computed(() => apps.value.filter(a => a.enabled === true).length)
const installed = computed(() => apps.value.filter(a => a.installed === true).length)
const missing = computed(
  () => apps.value.filter(a => a.enabled === true && a.installed !== true).length,
)
const hasUpdate = inject('hasUpdate') as (a: Record<string, unknown>) => boolean
const updates = computed(() => apps.value.filter(a => hasUpdate(a)).length)
const issues = computed(() => doctorPayload.value?.issues?.length ?? 0)
const running = computed(
  () => (servicesPayload.value?.services ?? []).filter(s => s.running).length,
)
</script>

<template>
  <div>
    <header class="header">
      <h1>Dashboard</h1>
      <p>Overview of this machine. Same data the desktop window shows.</p>
    </header>
    <div class="content">
      <div v-if="appsPayload && appsPayload.ok === false" class="err">
        {{ appsPayload.error || 'Could not list apps' }}
      </div>
      <div class="toolbar">
        <button type="button" class="btn" @click="refresh()">
          Refresh
        </button>
      </div>
      <div class="metrics">
        <NuxtLink to="/apps" class="metric">
          <div class="n">
            {{ total }}
          </div>
          <div class="l">
            Apps
          </div>
        </NuxtLink>
        <NuxtLink to="/apps" class="metric">
          <div class="n">
            {{ enabled }}
          </div>
          <div class="l">
            Enabled
          </div>
        </NuxtLink>
        <NuxtLink to="/apps" class="metric">
          <div class="n">
            {{ installed }}
          </div>
          <div class="l">
            Installed
          </div>
        </NuxtLink>
        <NuxtLink to="/apps" class="metric" :class="{ alert: missing > 0 }">
          <div class="n" :class="{ alert: missing > 0 }">
            {{ missing }}
          </div>
          <div class="l">
            Missing
          </div>
        </NuxtLink>
        <NuxtLink to="/apps" class="metric" :class="{ alert: updates > 0 }">
          <div class="n" :class="{ alert: updates > 0 }">
            {{ updates }}
          </div>
          <div class="l">
            Updates
          </div>
        </NuxtLink>
        <NuxtLink to="/doctor" class="metric" :class="{ alert: issues > 0 }">
          <div class="n" :class="{ alert: issues > 0 }">
            {{ issues }}
          </div>
          <div class="l">
            Doctor
          </div>
        </NuxtLink>
        <NuxtLink to="/services" class="metric">
          <div class="n">
            {{ running }}
          </div>
          <div class="l">
            Services up
          </div>
        </NuxtLink>
      </div>
      <div class="card muted">
        Install, enable, and update plans stay in the desktop window for now. This web UI lists
        status and manages host services / MCP.
      </div>
    </div>
  </div>
</template>
