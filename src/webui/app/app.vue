<script setup lang="ts">
useHead({
  title: 'stackr',
  link: [
    {
      rel: 'stylesheet',
      href: 'https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500&family=IBM+Plex+Sans:wght@400;500;600;700&display=swap',
    },
  ],
})

const route = useRoute()
const { data: health, refresh: refreshHealth } = await useFetch('/api/health')
const { data: appsPayload, refresh: refreshApps } = await useFetch('/api/apps')
const { data: doctorPayload, refresh: refreshDoctor } = await useFetch('/api/doctor')
const { data: servicesPayload, refresh: refreshServices } = await useFetch('/api/services')

const apps = computed(() => (appsPayload.value?.apps ?? []) as Array<Record<string, unknown>>)
const updateCount = computed(
  () => apps.value.filter(a => hasUpdate(a)).length,
)

function hasUpdate(a: Record<string, unknown>) {
  const latest = String(a.latest ?? '').trim()
  const version = String(a.version ?? '').trim()
  if (!latest || a.installed !== true) return false
  return !version || latest !== version
}
provide('hasUpdate', hasUpdate)
const doctorCount = computed(() => (doctorPayload.value?.issues ?? []).length)
const runningServices = computed(
  () => (servicesPayload.value?.services ?? []).filter((s: { running?: boolean }) => s.running).length,
)

const nav = computed(() => [
  { to: '/', label: 'Dashboard', match: (p: string) => p === '/' },
  { to: '/apps', label: 'Apps', badge: updateCount.value || undefined, match: (p: string) => p.startsWith('/apps') },
  { to: '/setup', label: 'Setup', match: (p: string) => p.startsWith('/setup') },
  { to: '/stacks', label: 'Stacks', match: (p: string) => p.startsWith('/stacks') },
  {
    to: '/services',
    label: 'Services',
    badge: runningServices.value || undefined,
    match: (p: string) => p.startsWith('/services'),
  },
  {
    to: '/doctor',
    label: 'Doctor',
    badge: doctorCount.value || undefined,
    match: (p: string) => p.startsWith('/doctor'),
  },
  { to: '/settings', label: 'Settings', match: (p: string) => p.startsWith('/settings') },
])

provide('stackrRefresh', async () => {
  await Promise.all([
    refreshHealth(),
    refreshApps(),
    refreshDoctor(),
    refreshServices(),
  ])
})
provide('appsPayload', appsPayload)
provide('doctorPayload', doctorPayload)
provide('servicesPayload', servicesPayload)
provide('health', health)
</script>

<template>
  <div class="shell">
    <aside class="sidebar">
      <div class="brand">
        stackr
      </div>
      <NuxtLink
        v-for="item in nav"
        :key="item.to"
        :to="item.to"
        class="nav-link"
        :class="{ active: item.match(route.path) }"
      >
        <span>{{ item.label }}</span>
        <span v-if="item.badge" class="badge">{{ item.badge }}</span>
      </NuxtLink>
      <div class="sidebar-meta">
        <div>{{ health?.dir || '…' }}</div>
        <div class="muted" style="margin-top: 0.35rem">
          {{ health?.bin || 'stackr' }}
        </div>
      </div>
    </aside>
    <div class="main">
      <NuxtPage />
    </div>
  </div>
</template>

<style>
@import "~/assets/css/main.css";
</style>
