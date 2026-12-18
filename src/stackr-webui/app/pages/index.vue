<script setup lang="ts">
const appsPayload = inject('appsPayload') as Ref<{ apps?: Array<Record<string, unknown>>; ok?: boolean; error?: string | null } | null>
const doctorPayload = inject('doctorPayload') as Ref<{ issues?: unknown[]; ok?: boolean } | null>
const servicesPayload = inject('servicesPayload') as Ref<{ services?: Array<{ running?: boolean }>; ok?: boolean } | null>
const refresh = inject('stackrRefresh') as () => Promise<void>
const hasUpdate = inject('hasUpdate') as (a: Record<string, unknown>) => boolean
const { data: settings } = await useFetch('/api/settings')

const busy = ref('')
const note = ref('')
const host = computed(() => (settings.value?.host || null) as Record<string, unknown> | null)

function hostLine(h: Record<string, unknown> | null) {
  if (!h) return 'No host profile yet — open Settings to rescan or run init.'
  const distro = (h.distro || {}) as Record<string, unknown>
  const distroBit = distro.id ? `${distro.id}${distro.version_id ? ` ${distro.version_id}` : ''}` : ''
  return [h.os, h.arch, distroBit, h.libc, h.env].filter(Boolean).join(' · ')
}

const apps = computed(() => appsPayload.value?.apps ?? [])
const total = computed(() => apps.value.length)
const enabled = computed(() => apps.value.filter(a => a.enabled === true).length)
const installed = computed(() => apps.value.filter(a => a.installed === true).length)
const missing = computed(
  () => apps.value.filter(a => a.enabled === true && a.installed !== true && a.valid !== false).length,
)
const updates = computed(() => apps.value.filter(a => hasUpdate(a)).length)
const issues = computed(() => doctorPayload.value?.issues?.length ?? 0)
const running = computed(
  () => (servicesPayload.value?.services ?? []).filter(s => s.running).length,
)

const attention = computed(() =>
  apps.value.filter(a => a.valid === false || (a.enabled === true && a.installed !== true)),
)

function canInstall(a: Record<string, unknown>) {
  return a.enabled === true && a.valid !== false && a.installed !== true && a.platform_ok !== false
}

function why(a: Record<string, unknown>) {
  if (a.valid === false) return 'invalid app file'
  if (a.platform_ok === false) return 'wrong platform'
  return 'enabled, not installed'
}

async function act(label: string, args: string[], withPlan = true) {
  busy.value = label
  note.value = ''
  try {
    const res = await stackrRun(args, { withPlan })
    if (!res) return
    note.value = res.output || `${label} ok`
    await refresh()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}
</script>

<template>
  <div>
    <header class="header header-row">
      <div>
        <h1>Dashboard</h1>
        <p>Counts, versions, and what needs attention.</p>
      </div>
      <button type="button" class="btn primary" :disabled="!!busy" @click="refresh()">
        Refresh
      </button>
    </header>
    <div class="content">
      <div v-if="appsPayload && appsPayload.ok === false" class="err">
        {{ appsPayload.error || 'Could not list apps' }}
      </div>
      <div class="card">
        <strong>Host</strong>
        <p class="muted" style="margin: 0.35rem 0 0.75rem; font-size: 0.9rem">{{ hostLine(host) }}</p>
        <div class="toolbar">
          <NuxtLink class="btn" to="/settings">Settings / init</NuxtLink>
          <NuxtLink class="btn" to="/doctor">Doctor</NuxtLink>
        </div>
      </div>
      <div class="card">
        <strong>Versions</strong>
        <p class="muted" style="margin: 0.35rem 0 0.75rem; font-size: 0.9rem">
          Refresh versions looks up every enabled app and does not install. Update all installs the ones that are behind, after you confirm the plan.
        </p>
        <div class="toolbar">
          <button type="button" class="btn" :disabled="!!busy" @click="act('check', ['check', '--refresh'], false)">
            {{ busy === 'check' ? '…' : 'Refresh versions' }}
          </button>
          <button
            type="button"
            class="btn"
            :class="{ primary: updates > 0 }"
            :disabled="!!busy"
            @click="act('update', ['update', '--refresh'], true)"
          >
            {{ busy === 'update' ? '…' : 'Update all' }}
          </button>
          <button type="button" class="btn" :disabled="!!busy" @click="refresh()">
            Reload
          </button>
          <span v-if="note" class="muted" role="status" aria-live="polite" style="font-size: 0.85rem">{{ note }}</span>
        </div>
      </div>
      <div class="metrics">
        <NuxtLink to="/apps" class="metric" title="Open Apps">
          <div class="n">
            {{ total }}
          </div>
          <div class="l">
            Apps
          </div>
        </NuxtLink>
        <NuxtLink to="/apps?filter=enabled" class="metric" title="Enabled apps">
          <div class="n">
            {{ enabled }}
          </div>
          <div class="l">
            Enabled
          </div>
        </NuxtLink>
        <NuxtLink to="/apps?filter=installed" class="metric" title="Installed apps">
          <div class="n">
            {{ installed }}
          </div>
          <div class="l">
            Installed
          </div>
        </NuxtLink>
        <NuxtLink to="/apps?filter=enabled" class="metric" :class="{ alert: missing > 0 }" title="Enabled apps (includes missing)">
          <div class="n" :class="{ alert: missing > 0 }">
            {{ missing }}
          </div>
          <div class="l">
            Missing
          </div>
        </NuxtLink>
        <NuxtLink to="/apps?filter=updates" class="metric" :class="{ alert: updates > 0 }" title="Apps with updates">
          <div class="n" :class="{ alert: updates > 0 }">
            {{ updates }}
          </div>
          <div class="l">
            Updates
          </div>
        </NuxtLink>
        <NuxtLink to="/doctor" class="metric" :class="{ alert: issues > 0 }" title="Doctor">
          <div class="n" :class="{ alert: issues > 0 }">
            {{ issues }}
          </div>
          <div class="l">
            Doctor
          </div>
        </NuxtLink>
        <NuxtLink to="/services" class="metric" title="Services">
          <div class="n">
            {{ running }}
          </div>
          <div class="l">
            Services up
          </div>
        </NuxtLink>
      </div>

      <div class="card-row" style="align-items: center">
        <div class="muted">
          <template v-if="!attention.length">
            Nothing waiting. Enabled apps are installed, and app files are valid.
          </template>
          <template v-else>
            {{ attention.length }} need attention
          </template>
        </div>
        <button
          v-if="missing > 0"
          type="button"
          class="btn primary"
          :disabled="!!busy"
          @click="act('install', ['install'], true)"
        >
          {{ busy === 'install' ? '…' : 'Install missing' }}
        </button>
      </div>

      <div
        v-for="a in attention"
        :key="String(a.id)"
        class="card"
      >
        <div class="card-row">
          <div>
            <strong>{{ a.label || a.id }}</strong>
            <div class="muted" style="margin-top: 0.25rem; font-size: 0.85rem">
              {{ why(a) }}
            </div>
          </div>
          <div class="toolbar">
            <NuxtLink class="btn" :to="{ path: '/apps', query: { q: String(a.id) } }">
              Open
            </NuxtLink>
            <button
              v-if="canInstall(a)"
              type="button"
              class="btn primary"
              :disabled="!!busy"
              @click="act(`install-${a.id}`, ['install', String(a.id)], true)"
            >
              Install
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
