<script setup lang="ts">
useHead({
  title: 'stackr',
  link: [
    { rel: 'icon', type: 'image/x-icon', href: '/favicon.ico?v=11' },
    { rel: 'icon', type: 'image/png', href: '/favicon.png?v=11' },
    { rel: 'apple-touch-icon', href: '/apple-touch-icon.png?v=11' },
    {
      rel: 'stylesheet',
      href: 'https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500&family=IBM+Plex+Sans:wght@400;500;600;700&display=swap',
    },
  ],
})

const REPO_URL = 'https://github.com/jasenmichael/stackr'
const SIDEBAR_KEY = 'stackr.sidebarWidth'
const THEME_KEY = 'stackr.theme'
const SIDEBAR_MIN = 56
const SIDEBAR_MAX = 360
/** Icon rail below this — keep high enough that labels never wrap vertically. */
const SIDEBAR_ICON = 148
const SIDEBAR_DEFAULT = 220
const SIDEBAR_SNAP_OPEN = 180

const route = useRoute()
const { data: health, refresh: refreshHealth } = await useFetch('/api/health')
const { data: appsPayload, refresh: refreshApps } = await useFetch('/api/apps')
const { data: doctorPayload, refresh: refreshDoctor } = await useFetch('/api/doctor')
const { data: servicesPayload, refresh: refreshServices } = await useFetch('/api/services')

const apps = computed(() => (appsPayload.value?.apps ?? []) as Array<Record<string, unknown>>)
const updateCount = computed(
  () => apps.value.filter(a => hasUpdate(a)).length,
)
const enabledCount = computed(() => apps.value.filter(a => a.enabled === true).length)
const installedCount = computed(() => apps.value.filter(a => a.installed === true).length)
const sidebarStatus = computed(() => {
  const n = apps.value.length
  if (!n && appsPayload.value?.ok === false) return 'App list unavailable'
  return `${n} apps · ${enabledCount.value} enabled · ${installedCount.value} installed`
})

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

const mainNav = computed(() => [
  { to: '/', label: 'Dashboard', icon: 'dashboard', match: (p: string) => p === '/' },
  { to: '/apps', label: 'Apps', icon: 'apps', badge: updateCount.value || undefined, match: (p: string) => p.startsWith('/apps') },
  { to: '/setup', label: 'Setup', icon: 'setup', match: (p: string) => p.startsWith('/setup') },
  { to: '/stacks', label: 'Stacks', icon: 'stacks', match: (p: string) => p.startsWith('/stacks') },
  {
    to: '/services',
    label: 'Services',
    icon: 'services',
    badge: runningServices.value || undefined,
    match: (p: string) => p.startsWith('/services'),
  },
  {
    to: '/doctor',
    label: 'Doctor',
    icon: 'doctor',
    badge: doctorCount.value || undefined,
    match: (p: string) => p.startsWith('/doctor'),
  },
])

const sidebarWidth = ref(SIDEBAR_DEFAULT)
const dragging = ref(false)
const iconOnly = computed(() => sidebarWidth.value <= SIDEBAR_ICON)
const theme = ref<'dark' | 'light'>('dark')

function applyTheme(next: 'dark' | 'light') {
  theme.value = next
  if (import.meta.client) {
    document.documentElement.setAttribute('data-theme', next)
    localStorage.setItem(THEME_KEY, next)
  }
}

function toggleTheme() {
  applyTheme(theme.value === 'dark' ? 'light' : 'dark')
}

function persistWidth() {
  localStorage.setItem(SIDEBAR_KEY, String(sidebarWidth.value))
}

function toggleSidebar() {
  sidebarWidth.value = iconOnly.value ? SIDEBAR_DEFAULT : SIDEBAR_MIN
  persistWidth()
}

function onResizeStart(ev: PointerEvent) {
  dragging.value = true
  const startX = ev.clientX
  const startW = sidebarWidth.value
  const target = ev.currentTarget as HTMLElement
  target.setPointerCapture(ev.pointerId)

  function onMove(e: PointerEvent) {
    const next = Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, startW + (e.clientX - startX)))
    sidebarWidth.value = next
  }
  function onUp(e: PointerEvent) {
    dragging.value = false
    target.releasePointerCapture(e.pointerId)
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
    if (sidebarWidth.value <= SIDEBAR_ICON) sidebarWidth.value = SIDEBAR_MIN
    else if (sidebarWidth.value < SIDEBAR_SNAP_OPEN) sidebarWidth.value = SIDEBAR_DEFAULT
    persistWidth()
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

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

const {
  lines: liveLogLines,
  open: liveLogOpen,
  running: liveLogRunning,
  clear: clearLiveLog,
} = useStackrLiveLog()
const liveLogEl = ref<HTMLElement | null>(null)

watch(
  () => liveLogLines.value.length,
  async () => {
    await nextTick()
    const el = liveLogEl.value
    if (el) el.scrollTop = el.scrollHeight
  },
)

function onGlobalKeydown(ev: KeyboardEvent) {
  if (ev.key === 'Escape' && liveLogOpen.value && !liveLogRunning.value) {
    liveLogOpen.value = false
  }
}

onMounted(() => {
  const raw = localStorage.getItem(SIDEBAR_KEY)
  const n = raw ? Number(raw) : NaN
  if (Number.isFinite(n)) {
    sidebarWidth.value = Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, n))
  }
  const t = localStorage.getItem(THEME_KEY)
  applyTheme(t === 'light' ? 'light' : 'dark')
  window.addEventListener('keydown', onGlobalKeydown)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onGlobalKeydown)
})
</script>

<template>
  <div
    class="shell"
    :class="{ 'sidebar-collapsed': iconOnly, dragging }"
    :style="{ '--sidebar-width': `${sidebarWidth}px` }"
  >
    <a class="skip-link" href="#main-content">Skip to content</a>
    <aside class="sidebar" :aria-label="iconOnly ? 'Navigation (icons)' : 'Navigation'">
      <div class="brand">
        <img src="/icon.png?v=11" width="28" height="28" alt="" class="brand-icon" fetchpriority="high">
        <span v-if="!iconOnly" class="brand-text">stackr</span>
        <button
          type="button"
          class="sidebar-toggle"
          :aria-expanded="!iconOnly"
          :aria-label="iconOnly ? 'Expand sidebar' : 'Collapse sidebar'"
          :title="iconOnly ? 'Expand sidebar' : 'Collapse sidebar'"
          @click="toggleSidebar"
        >
          <NavIcon name="collapse" label="Sidebar" />
        </button>
      </div>
      <nav class="nav-main" aria-label="Primary">
        <NuxtLink
          v-for="item in mainNav"
          :key="item.to"
          :to="item.to"
          class="nav-link"
          :class="{ active: item.match(route.path) }"
          :title="item.label"
          :aria-label="iconOnly ? item.label : undefined"
          :aria-current="item.match(route.path) ? 'page' : undefined"
        >
          <NavIcon :name="item.icon" :label="item.label" />
          <span v-if="!iconOnly" class="nav-label">{{ item.label }}</span>
          <span v-if="item.badge" class="badge">{{ item.badge }}</span>
        </NuxtLink>
      </nav>
      <div class="sidebar-foot">
        <button
          type="button"
          class="nav-link"
          :title="theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'"
          :aria-label="theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'"
          @click="toggleTheme"
        >
          <span class="nav-theme-glyph" aria-hidden="true">{{ theme === 'dark' ? '☀' : '☾' }}</span>
          <span v-if="!iconOnly" class="nav-label">{{ theme === 'dark' ? 'Light' : 'Dark' }}</span>
        </button>
        <NuxtLink
          to="/settings"
          class="nav-link"
          :class="{ active: route.path.startsWith('/settings') }"
          title="Settings"
          :aria-label="iconOnly ? 'Settings' : undefined"
          :aria-current="route.path.startsWith('/settings') ? 'page' : undefined"
        >
          <NavIcon name="settings" label="Settings" />
          <span v-if="!iconOnly" class="nav-label">Settings</span>
        </NuxtLink>
        <a
          class="nav-link"
          :href="REPO_URL"
          target="_blank"
          rel="noopener noreferrer"
          title="GitHub repository"
          :aria-label="iconOnly ? 'GitHub repository' : undefined"
        >
          <NavIcon name="github" label="GitHub" />
          <span v-if="!iconOnly" class="nav-label">GitHub</span>
        </a>
        <div v-if="!iconOnly" class="sidebar-meta">
          <div class="truncate" :title="health?.dir || ''">
            {{ health?.dir || '…' }}
          </div>
          <div class="muted truncate" style="margin-top: 0.35rem">
            {{ sidebarStatus }}
          </div>
        </div>
      </div>
    </aside>
    <div
      class="sidebar-resizer"
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize sidebar"
      tabindex="0"
      @pointerdown="onResizeStart"
      @keydown.left.prevent="sidebarWidth = Math.max(SIDEBAR_MIN, sidebarWidth - 16); persistWidth()"
      @keydown.right.prevent="sidebarWidth = Math.min(SIDEBAR_MAX, sidebarWidth + 16); persistWidth()"
    />
    <div id="main-content" class="main" tabindex="-1">
      <NuxtPage />
    </div>
    <aside
      v-if="liveLogOpen"
      class="live-log"
      aria-label="Run log"
    >
      <div class="live-log-bar">
        <span class="live-log-title">
          {{ liveLogRunning ? 'Running…' : 'Run log' }}
        </span>
        <div class="live-log-actions">
          <button
            type="button"
            class="btn"
            :disabled="!liveLogLines.length"
            @click="clearLiveLog()"
          >
            Clear
          </button>
          <button
            type="button"
            class="btn"
            aria-label="Hide run log"
            :aria-expanded="liveLogOpen"
            @click="liveLogOpen = false"
          >
            Hide
          </button>
        </div>
      </div>
      <pre
        ref="liveLogEl"
        class="live-log-body"
        role="log"
        aria-live="polite"
        aria-relevant="additions"
      >{{ liveLogLines.join('\n') || 'Waiting for output…' }}</pre>
    </aside>
  </div>
</template>

<style>
@import "~/assets/css/main.css";
</style>
