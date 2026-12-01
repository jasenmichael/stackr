<script setup lang="ts">
defineProps<{
  name: string
  label: string
}>()
</script>

<template>
  <svg
    class="nav-icon"
    viewBox="0 0 24 24"
    width="18"
    height="18"
    aria-hidden="true"
    focusable="false"
  >
    <template v-if="name === 'dashboard'">
      <rect x="3" y="3" width="7" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="14" y="3" width="7" height="5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="14" y="12" width="7" height="9" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="3" y="16" width="7" height="5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.75" />
    </template>
    <template v-else-if="name === 'apps'">
      <rect x="3" y="3" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="9.75" y="3" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="16.5" y="3" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="3" y="9.75" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="9.75" y="9.75" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="16.5" y="9.75" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="3" y="16.5" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="9.75" y="16.5" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
      <rect x="16.5" y="16.5" width="4.5" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.75" />
    </template>
    <template v-else-if="name === 'setup'">
      <g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round">
        <path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1" />
        <circle cx="12" cy="12" r="3.5" />
      </g>
    </template>
    <template v-else-if="name === 'stacks'">
      <g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
        <path d="M4 8l8-4 8 4-8 4-8-4z" />
        <path d="M4 12l8 4 8-4" />
        <path d="M4 16l8 4 8-4" />
      </g>
    </template>
    <template v-else-if="name === 'services'">
      <g fill="none" stroke="currentColor" stroke-width="1.75">
        <rect x="3" y="4" width="18" height="6" rx="1.5" />
        <rect x="3" y="14" width="18" height="6" rx="1.5" />
        <circle cx="7" cy="7" r="1" fill="currentColor" stroke="none" />
        <circle cx="7" cy="17" r="1" fill="currentColor" stroke="none" />
      </g>
    </template>
    <template v-else-if="name === 'doctor'">
      <path d="M9 3h6v4h4v6h-4v4H9v-4H5V7h4V3z" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round" />
    </template>
    <template v-else-if="name === 'settings'">
      <g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round">
        <circle cx="12" cy="12" r="3" />
        <path d="M12 3v2.2M12 18.8V21M4.9 4.9l1.6 1.6M17.5 17.5l1.6 1.6M3 12h2.2M18.8 12H21M4.9 19.1l1.6-1.6M17.5 6.5l1.6-1.6" />
      </g>
    </template>
    <template v-else-if="name === 'github'">
      <path
        fill="currentColor"
        d="M12 2C6.48 2 2 6.58 2 12.26c0 4.52 2.87 8.35 6.84 9.71.5.1.68-.22.68-.48 0-.24-.01-.87-.01-1.71-2.78.62-3.37-1.37-3.37-1.37-.46-1.2-1.12-1.52-1.12-1.52-.91-.64.07-.63.07-.63 1 .07 1.53 1.06 1.53 1.06.9 1.57 2.36 1.12 2.94.85.09-.67.35-1.12.63-1.38-2.22-.26-4.56-1.14-4.56-5.07 0-1.12.39-2.03 1.03-2.75-.1-.26-.45-1.32.1-2.75 0 0 .84-.27 2.75 1.05A9.3 9.3 0 0 1 12 6.84c.85.01 1.71.12 2.51.34 1.9-1.32 2.74-1.05 2.74-1.05.55 1.43.2 2.49.1 2.75.64.72 1.03 1.63 1.03 2.75 0 3.94-2.34 4.8-4.57 5.06.36.32.68.94.68 1.9 0 1.37-.01 2.47-.01 2.81 0 .26.18.59.69.48A10.03 10.03 0 0 0 22 12.26C22 6.58 17.52 2 12 2z"
      />
    </template>
    <template v-else-if="name === 'collapse'">
      <g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round">
        <rect x="3" y="4" width="18" height="16" rx="2.5" />
        <path d="M9 4v16" />
        <path d="M3.75 5.5h4.5v13h-4.5z" fill="currentColor" stroke="none" />
      </g>
    </template>
  </svg>
</template>
