<script setup lang="ts">
/** Structured editor for standalone `$STACKR_DIR/services/<id>/service.yml` */

const props = defineProps<{
  path: string
  title?: string
  hint?: string
  isNew?: boolean
  idValue: string
  name: string
  start: string
  cwd: string
  port: string
  preStart: string
  postStart: string
  preStop: string
  postStop: string
  busy?: boolean
  deleteConfirm?: boolean
}>()

const emit = defineEmits<{
  'update:idValue': [string]
  'update:name': [string]
  'update:start': [string]
  'update:cwd': [string]
  'update:port': [string]
  'update:preStart': [string]
  'update:postStart': [string]
  'update:preStop': [string]
  'update:postStop': [string]
  save: []
  cancel: []
  remove: []
}>()
</script>

<template>
  <div class="host-svc">
    <strong>{{ title || (isNew ? 'Add Service' : 'Standalone Service') }}</strong>
    <p class="muted path-note">
      <template v-if="isNew">
        Not saved yet — fill the form, then Save. Cancel discards.
      </template>
      <template v-else>
        <code translate="no">{{ path }}</code>
      </template>
      <span v-if="hint">
        {{ hint }}
      </span>
    </p>

    <div class="field">
      <label class="field-label" for="host-id">Id</label>
      <input
        id="host-id"
        class="input"
        name="service-id"
        :value="idValue"
        :readonly="!isNew"
        :placeholder="isNew ? 'my-service…' : 'id…'"
        autocomplete="off"
        spellcheck="false"
        translate="no"
        @input="emit('update:idValue', ($event.target as HTMLInputElement).value)"
      >
    </div>

    <div class="field">
      <label class="field-label" for="host-name">Name</label>
      <input
        id="host-name"
        class="input"
        name="service-name"
        :value="name"
        placeholder="optional label…"
        autocomplete="off"
        @input="emit('update:name', ($event.target as HTMLInputElement).value)"
      >
    </div>

    <div class="field">
      <label class="field-label" for="host-start">Start Command</label>
      <input
        id="host-start"
        class="input"
        name="service-start"
        :value="start"
        placeholder="e.g. npm start…"
        autocomplete="off"
        spellcheck="false"
        translate="no"
        @input="emit('update:start', ($event.target as HTMLInputElement).value)"
      >
    </div>

    <div class="row">
      <div class="field grow">
        <label class="field-label" for="host-cwd">Working Directory</label>
        <input
          id="host-cwd"
          class="input"
          name="service-cwd"
          :value="cwd"
          placeholder="~/… optional"
          autocomplete="off"
          spellcheck="false"
          translate="no"
          @input="emit('update:cwd', ($event.target as HTMLInputElement).value)"
        >
      </div>
      <div class="field port">
        <label class="field-label" for="host-port">Port</label>
        <input
          id="host-port"
          class="input"
          name="service-port"
          :value="port"
          placeholder="8080…"
          inputmode="numeric"
          autocomplete="off"
          spellcheck="false"
          @input="emit('update:port', ($event.target as HTMLInputElement).value)"
        >
      </div>
    </div>

    <div class="field">
      <span class="field-label" id="hooks-label">Hooks</span>
      <p class="muted hint" id="hooks-hint">
        Optional shell snippets around start/stop.
      </p>
      <div class="hooks" role="group" aria-labelledby="hooks-label" aria-describedby="hooks-hint">
        <input
          class="input"
          name="pre_start"
          :value="preStart"
          placeholder="pre_start…"
          aria-label="pre_start"
          autocomplete="off"
          spellcheck="false"
          translate="no"
          @input="emit('update:preStart', ($event.target as HTMLInputElement).value)"
        >
        <input
          class="input"
          name="post_start"
          :value="postStart"
          placeholder="post_start…"
          aria-label="post_start"
          autocomplete="off"
          spellcheck="false"
          translate="no"
          @input="emit('update:postStart', ($event.target as HTMLInputElement).value)"
        >
        <input
          class="input"
          name="pre_stop"
          :value="preStop"
          placeholder="pre_stop…"
          aria-label="pre_stop"
          autocomplete="off"
          spellcheck="false"
          translate="no"
          @input="emit('update:preStop', ($event.target as HTMLInputElement).value)"
        >
        <input
          class="input"
          name="post_stop"
          :value="postStop"
          placeholder="post_stop…"
          aria-label="post_stop"
          autocomplete="off"
          spellcheck="false"
          translate="no"
          @input="emit('update:postStop', ($event.target as HTMLInputElement).value)"
        >
      </div>
    </div>

    <div class="toolbar">
      <button type="button" class="btn primary" :disabled="!!busy" @click="emit('save')">
        {{ busy ? 'Saving…' : 'Save' }}
      </button>
      <button type="button" class="btn" :disabled="!!busy" @click="emit('cancel')">
        Cancel
      </button>
      <button
        v-if="!isNew"
        type="button"
        class="btn danger"
        :disabled="!!busy"
        @click="emit('remove')"
      >
        {{ deleteConfirm ? 'Confirm Delete' : 'Delete' }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.host-svc {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.path-note {
  margin: 0;
  font-size: 0.85rem;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
}

.field-label {
  font-size: 0.8rem;
  color: var(--muted);
}

.hint {
  margin: 0;
  font-size: 0.8rem;
}

.row {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
}

.grow {
  flex: 1;
  min-width: 12rem;
}

.port {
  width: 7rem;
}

.hooks {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
  gap: 0.5rem;
}

.toolbar {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}

.btn.danger {
  color: var(--danger, #f87171);
  border-color: var(--danger, #f87171);
}
</style>
