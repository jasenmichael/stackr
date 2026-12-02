<script setup lang="ts">
/** Structured editor for config/apps/<id>.yml — cwd, env rows, per-recipe service overrides. */

export type EnvRow = { key: string; value: string }
export type SvcRow = {
  id: string
  label: string
  port: string
  url: string
  cwd: string
  recipePort?: number | null
  recipeUrl?: string | null
}

const props = defineProps<{
  path: string
  cwd: string
  envRows: EnvRow[]
  svcRows: SvcRow[]
  busy?: boolean
}>()

const emit = defineEmits<{
  'update:cwd': [string]
  'update:envRows': [EnvRow[]]
  'update:svcRows': [SvcRow[]]
  save: []
}>()

function setEnv(i: number, patch: Partial<EnvRow>) {
  const next = props.envRows.map((r, j) => (j === i ? { ...r, ...patch } : r))
  emit('update:envRows', next)
}

function addEnv() {
  emit('update:envRows', [...props.envRows, { key: '', value: '' }])
}

function removeEnv(i: number) {
  const next = props.envRows.filter((_, j) => j !== i)
  emit('update:envRows', next.length ? next : [{ key: '', value: '' }])
}

function setSvc(i: number, patch: Partial<SvcRow>) {
  const next = props.svcRows.map((r, j) => (j === i ? { ...r, ...patch } : r))
  emit('update:svcRows', next)
}
</script>

<template>
  <div class="user-config">
    <strong>User Config</strong>
    <p class="muted path-note">
      <code>{{ path }}</code>
      — overrides only. Recipe stays source of truth.
    </p>

    <div class="field">
      <label class="field-label" for="user-cwd">Working directory</label>
      <input
        id="user-cwd"
        class="input"
        name="user-cwd"
        :value="cwd"
        placeholder="~/… optional default for services"
        autocomplete="off"
        spellcheck="false"
        translate="no"
        @input="emit('update:cwd', ($event.target as HTMLInputElement).value)"
      >
    </div>

    <div class="field">
      <div class="field-head">
        <span class="field-label" id="env-label">Environment variables</span>
        <button type="button" class="btn" @click="addEnv">
          Add Variable
        </button>
      </div>
      <p class="muted hint" id="env-hint">
        Passed to app services when they start. Empty rows are ignored.
      </p>
      <div class="kv-list" role="group" aria-labelledby="env-label" aria-describedby="env-hint">
        <div v-for="(row, i) in envRows" :key="i" class="kv-row">
          <input
            class="input"
            name="env-key"
            :value="row.key"
            placeholder="KEY…"
            aria-label="Variable name"
            autocomplete="off"
            spellcheck="false"
            translate="no"
            @input="setEnv(i, { key: ($event.target as HTMLInputElement).value })"
          >
          <input
            class="input"
            name="env-value"
            :value="row.value"
            placeholder="value…"
            aria-label="Variable value"
            autocomplete="off"
            spellcheck="false"
            @input="setEnv(i, { value: ($event.target as HTMLInputElement).value })"
          >
          <button type="button" class="btn" :aria-label="`Remove ${row.key || 'variable'}`" @click="removeEnv(i)">
            Remove
          </button>
        </div>
      </div>
    </div>

    <div class="field">
      <span class="field-label" id="svc-label">Service overrides</span>
      <p v-if="!svcRows.length" class="muted hint">
        This app has no recipe services to override.
      </p>
      <p v-else class="muted hint" id="svc-hint">
        Leave a field blank to keep the recipe default.
      </p>
      <div
        v-for="(svc, i) in svcRows"
        :key="svc.id"
        class="svc-card"
        role="group"
        :aria-label="`Override ${svc.label}`"
      >
        <div class="svc-title">
          <strong>{{ svc.label }}</strong>
          <span class="muted mono">{{ svc.id }}</span>
        </div>
        <div class="svc-grid">
          <label class="mini">
            <span class="field-label">Port</span>
            <input
              class="input"
              name="svc-port"
              inputmode="numeric"
              :value="svc.port"
              :placeholder="svc.recipePort != null ? `${svc.recipePort}…` : 'optional…'"
              :aria-label="`Port for ${svc.id}`"
              autocomplete="off"
              spellcheck="false"
              @input="setSvc(i, { port: ($event.target as HTMLInputElement).value })"
            >
          </label>
          <label class="mini">
            <span class="field-label">URL</span>
            <input
              class="input"
              name="svc-url"
              :value="svc.url"
              :placeholder="svc.recipeUrl ? `${svc.recipeUrl}…` : 'https://…'"
              :aria-label="`URL for ${svc.id}`"
              autocomplete="off"
              spellcheck="false"
              translate="no"
              @input="setSvc(i, { url: ($event.target as HTMLInputElement).value })"
            >
          </label>
          <label class="mini wide">
            <span class="field-label">Working Directory</span>
            <input
              class="input"
              name="svc-cwd"
              :value="svc.cwd"
              placeholder="~/… optional"
              :aria-label="`Working directory for ${svc.id}`"
              autocomplete="off"
              spellcheck="false"
              translate="no"
              @input="setSvc(i, { cwd: ($event.target as HTMLInputElement).value })"
            >
          </label>
        </div>
      </div>
    </div>

    <div class="toolbar">
      <button type="button" class="btn primary" :disabled="busy" @click="emit('save')">
        {{ busy ? 'Saving…' : 'Save User Config' }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.user-config {
  display: flex;
  flex-direction: column;
  gap: 0.85rem;
  margin-top: 0.85rem;
  padding: 0.85rem 1rem;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--radius);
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

.field-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  flex-wrap: wrap;
}

.field-label {
  font-size: 0.75rem;
  color: var(--muted);
  text-transform: none;
  letter-spacing: 0;
}

.hint {
  margin: 0;
  font-size: 0.8rem;
}

.kv-list {
  display: flex;
  flex-direction: column;
  gap: 0.4rem;
}

.kv-row {
  display: grid;
  grid-template-columns: minmax(6rem, 1fr) minmax(8rem, 2fr) auto;
  gap: 0.4rem;
  align-items: center;
}

.svc-card {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.65rem 0.75rem;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--card);
}

.svc-title {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  flex-wrap: wrap;
}

.mono {
  font-family: var(--mono);
  font-size: 0.8rem;
}

.svc-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(8rem, 1fr));
  gap: 0.5rem;
}

.mini {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  min-width: 0;
}

.mini.wide {
  grid-column: 1 / -1;
}

.mini .input {
  max-width: none;
}
</style>
