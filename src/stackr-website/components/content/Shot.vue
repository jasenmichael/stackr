<script setup lang="ts">
const props = defineProps<{ src: string; alt?: string }>()
const url = computed(() => {
  const base = useRuntimeConfig().app.baseURL || '/'
  const path = props.src.startsWith('/') ? props.src.slice(1) : props.src
  return `${base}${path}`.replace(/\/{2,}/g, '/')
})
</script>

<template>
  <img
    :src="url"
    :alt="alt || ''"
    class="mx-auto w-full max-w-full rounded-xl border border-default shadow-md"
    loading="lazy"
  >
</template>
