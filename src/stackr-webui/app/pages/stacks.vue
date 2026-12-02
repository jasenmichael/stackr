<script setup lang="ts">
const { data, refresh, pending } = await useFetch('/api/stacks')
const stackrRefresh = inject('stackrRefresh') as () => Promise<void>

const busy = ref('')
const note = ref('')
const plan = ref('')

const form = reactive({
  source: '',
  gitRef: '',
  subdir: '',
  name: '',
  enable: 'none' as 'none' | 'default' | 'all',
  install: false,
  conflict: 'refuse' as 'refuse' | 'keep' | 'replace',
})

type StackCard = {
  name: string
  kind: string
  source: string
  apps: string[]
  version?: string
  ref?: string
  subdir?: string
  commit?: string
  synced_at?: string
  isCore: boolean
}

const rows = computed(() => {
  const d = data.value?.data as {
    core?: { version?: string; apps?: string[] }
    stacks?: Record<string, {
      kind?: string
      source?: string
      ref?: string
      subdir?: string
      commit?: string
      apps?: string[]
      synced_at?: string
    }>
  } | null
  if (!d) return [] as StackCard[]
  const out: StackCard[] = []
  if (d.core) {
    out.push({
      name: 'core',
      kind: 'core',
      source: 'embedded in the stackr binary',
      apps: d.core.apps ?? [],
      version: d.core.version,
      isCore: true,
    })
  }
  for (const [name, s] of Object.entries(d.stacks ?? {})) {
    out.push({
      name,
      kind: s.kind || 'stack',
      source: s.source || '',
      ref: s.ref,
      subdir: s.subdir,
      commit: s.commit,
      apps: s.apps ?? [],
      synced_at: s.synced_at,
      isCore: false,
    })
  }
  return out
})

const onlyCore = computed(
  () => rows.value.length > 0 && rows.value.every(r => r.isCore),
)

/** Mirror gui `stack_lines`. */
function stackLines(row: StackCard): Array<[string, string]> {
  const out: Array<[string, string]> = [['source', row.source]]
  if (row.version) out.push(['version', row.version])
  if (row.ref) out.push(['ref', row.ref])
  if (row.subdir) out.push(['subdir', row.subdir])
  if (row.commit) out.push(['commit', row.commit.slice(0, 12)])
  if (row.synced_at) out.push(['synced', row.synced_at])
  return out
}

function addArgs(): string[] | string {
  const source = form.source.trim()
  if (!source) return 'Enter a directory or git URL.'
  if (source.startsWith('-')) return 'The source cannot start with \'-\'.'
  for (const t of [form.gitRef, form.subdir, form.name]) {
    if (t.trim().startsWith('-')) return 'Ref, subdir, and name cannot start with \'-\'.'
  }
  const args = ['stack', 'add', source]
  if (form.gitRef.trim()) args.push('--ref', form.gitRef.trim())
  if (form.subdir.trim()) args.push('--subdir', form.subdir.trim())
  if (form.name.trim()) args.push('--name', form.name.trim())
  if (form.enable === 'default') args.push('--enable', 'default')
  if (form.enable === 'all') args.push('--enable', 'all')
  if (form.install && form.enable !== 'none') args.push('--install')
  if (form.conflict !== 'refuse') args.push('--on-conflict', form.conflict)
  return args
}

async function runArgs(label: string, args: string[], withPlan = true) {
  busy.value = label
  note.value = ''
  plan.value = ''
  try {
    if (withPlan) {
      const preview = await stackrAction(args, { dryRun: true })
      if (!preview) return
      plan.value = preview.output || '(empty plan)'
      if (!window.confirm(`Plan for stackr ${args.join(' ')}:\n\n${plan.value.slice(0, 1500)}\n\nRun it?`)) {
        return
      }
    }
    else if (!window.confirm(`Run stackr ${args.join(' ')}?`)) {
      return
    }
    const res = await stackrAction(args)
    if (!res) return
    note.value = res.output || `${label} ok`
    await refresh()
    await stackrRefresh()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}

async function previewAdd() {
  const built = addArgs()
  if (typeof built === 'string') {
    note.value = built
    return
  }
  await runArgs('add', built, true)
}

async function sync(name: string, replaceAll = false) {
  const args = ['stack', 'sync', name]
  if (replaceAll) args.push('--replace-all')
  await runArgs(`sync-${name}`, args, true)
}

async function remove(name: string, purgeFiles = false) {
  const args = ['stack', 'remove', name]
  if (purgeFiles) args.push('--purge-files')
  await runArgs(`remove-${name}`, args, true)
}

function openApp(id: string) {
  navigateTo({ path: '/apps', query: { q: id } })
}
</script>

<template>
  <div class="page-stacks">
    <header class="header">
      <div class="header-row">
        <div>
          <h1>Stacks</h1>
          <p>App collections from a directory or git repo, copied into apps/ disabled.</p>
        </div>
        <div class="header-actions">
          <button
            type="button"
            class="btn primary"
            :disabled="!!busy"
            @click="runArgs('sync-all', ['stack', 'sync'], true)"
          >
            {{ busy === 'sync-all' ? '…' : 'Sync all' }}
          </button>
        </div>
      </div>
    </header>
    <div class="content">
      <div class="card stack-add">
        <strong>Add a Stack</strong>
        <p class="muted add-blurb">
          A local directory or a git URL (https, ssh, file://, or ending in .git). Its apps are copied into apps/ disabled unless you enable them here.
        </p>
        <div class="add-fields">
          <input
            v-model="form.source"
            class="input input-wide"
            name="stack-source"
            placeholder="~/stacks/dev or https://github.com/org/repo.git…"
            aria-label="Stack source"
            autocomplete="off"
            spellcheck="false"
          >
          <div class="toolbar">
            <input v-model="form.gitRef" class="input input-sm" name="stack-ref" placeholder="ref (optional)…" aria-label="Git ref" autocomplete="off" spellcheck="false">
            <input v-model="form.subdir" class="input input-md" name="stack-subdir" placeholder="subdir (optional)…" aria-label="Subdir" autocomplete="off" spellcheck="false">
            <input v-model="form.name" class="input input-sm" name="stack-name" placeholder="name (optional)…" aria-label="Stack name" autocomplete="off" spellcheck="false">
          </div>
          <div class="toolbar">
            <span class="field-label">Enable</span>
            <button type="button" class="chip" :class="{ active: form.enable === 'none' }" @click="form.enable = 'none'; form.install = false">
              None
            </button>
            <button type="button" class="chip" :class="{ active: form.enable === 'default' }" @click="form.enable = 'default'">
              Stack default
            </button>
            <button type="button" class="chip" :class="{ active: form.enable === 'all' }" @click="form.enable = 'all'">
              All
            </button>
            <button
              type="button"
              class="chip"
              :class="{ active: form.install }"
              :disabled="form.enable === 'none'"
              @click="form.install = !form.install"
            >
              Install them: {{ form.install ? 'yes' : 'no' }}
            </button>
          </div>
          <div class="toolbar">
            <span class="field-label">On conflict</span>
            <button type="button" class="chip" :class="{ active: form.conflict === 'refuse' }" @click="form.conflict = 'refuse'">
              Refuse
            </button>
            <button type="button" class="chip" :class="{ active: form.conflict === 'keep' }" @click="form.conflict = 'keep'">
              Keep mine
            </button>
            <button type="button" class="chip" :class="{ active: form.conflict === 'replace' }" @click="form.conflict = 'replace'">
              Replace
            </button>
          </div>
          <div class="toolbar">
            <button type="button" class="btn primary" :disabled="!!busy" @click="previewAdd">
              {{ busy === 'add' ? '…' : 'Preview add' }}
            </button>
            <span v-if="note" class="muted note" role="status" aria-live="polite">{{ note }}</span>
          </div>
          <pre v-if="plan" class="plan-box">{{ plan }}</pre>
        </div>
      </div>

      <div v-if="data && data.ok === false" class="err">
        {{ data.error }}
      </div>
      <div v-else-if="pending" class="muted">
        Loading stacks…
      </div>
      <div v-else-if="!rows.length" class="muted">
        No stacks.
      </div>
      <p v-if="onlyCore" class="muted only-core">
        Only the built-in core stack. Add a directory or git repo above to bring in more apps.
      </p>

      <div v-for="row in rows" :key="row.name" class="card stack-card">
        <div class="stack-head">
          <strong class="stack-name">{{ row.name }}</strong>
          <span class="muted kind">{{ row.isCore ? 'built in' : row.kind }}</span>
          <span class="muted app-count">
            {{ row.apps.length }} app{{ row.apps.length === 1 ? '' : 's' }}
          </span>
        </div>
        <div v-for="[k, v] in stackLines(row)" :key="k" class="kv">
          <span class="muted kv-k">{{ k }}</span>
          <span class="kv-v">{{ v }}</span>
        </div>
        <div v-if="row.apps.length" class="app-chips">
          <button
            v-for="id in row.apps.slice(0, 40)"
            :key="id"
            type="button"
            class="chip"
            @click="openApp(id)"
          >
            {{ id }}
          </button>
          <span v-if="row.apps.length > 40" class="muted">… {{ row.apps.length - 40 }} more</span>
        </div>
        <div class="toolbar">
          <button type="button" class="btn primary" :disabled="!!busy" @click="sync(row.name)">
            Sync
          </button>
          <button type="button" class="btn" :disabled="!!busy" @click="sync(row.name, true)">
            Sync, replace changed
          </button>
          <template v-if="!row.isCore">
            <button type="button" class="btn" :disabled="!!busy" @click="remove(row.name)">
              Remove
            </button>
            <button type="button" class="btn" :disabled="!!busy" @click="remove(row.name, true)">
              Remove and delete its app files
            </button>
          </template>
        </div>
        <p class="muted foot-note">
          <template v-if="row.isCore">
            Sync keeps app files you changed. Replace changed takes the embedded version, keeps enabled and pin, and writes a backup.
          </template>
          <template v-else>
            Sync keeps app files you changed. Remove stops tracking and leaves the files; delete also removes app dirs that are not enabled or installed.
          </template>
        </p>
      </div>
    </div>
    <p class="page-hint muted">
      Enter in the Add form shows the plan. Nothing is copied until Run.
    </p>
  </div>
</template>

<style scoped>
.header-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: center;
  flex-shrink: 0;
}

.stack-add,
.stack-card,
.add-fields {
  display: flex;
  flex-direction: column;
  gap: 0.65rem;
}

.add-blurb {
  margin: 0;
  font-size: 0.85rem;
}

.input-wide {
  max-width: none;
}

.input-sm {
  max-width: 10rem;
}

.input-md {
  max-width: 12rem;
}

.field-label {
  width: 5.5rem;
  flex-shrink: 0;
  font-size: 0.8rem;
  color: var(--muted);
}

.note {
  font-size: 0.85rem;
}

.only-core {
  margin: 0;
  font-size: 0.9rem;
}

.stack-head {
  display: flex;
  align-items: center;
  gap: 0.75rem;
}

.stack-name {
  flex: 1;
  min-width: 0;
}

.kind {
  font-size: 0.75rem;
}

.app-count {
  font-size: 0.9rem;
}

.kv {
  display: flex;
  gap: 0.75rem;
  font-size: 0.85rem;
}

.kv-k {
  width: 4.5rem;
  flex-shrink: 0;
}

.kv-v {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
}

.foot-note {
  margin: 0;
  font-size: 0.75rem;
}

.page-hint {
  margin: 0;
  padding: 0.75rem 1.75rem 1.25rem;
  font-size: 0.85rem;
  border-top: 1px solid var(--border);
}
</style>
