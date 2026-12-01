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
  if (!d) return [] as Array<Record<string, unknown>>
  const out: Array<Record<string, unknown>> = []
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
      source: s.source,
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
</script>

<template>
  <div>
    <header class="header">
      <h1>Stacks</h1>
      <p>App collections copied into apps/. Core is built into the CLI.</p>
    </header>
    <div class="content">
      <div class="card">
        <strong>Add a stack</strong>
        <p class="muted" style="margin: 0.35rem 0 0.75rem; font-size: 0.9rem">
          A local directory or a git URL. Apps copy into apps/ disabled unless you enable them here.
        </p>
        <div class="toolbar" style="flex-direction: column; align-items: stretch">
          <input v-model="form.source" class="input" placeholder="~/stacks/dev or https://github.com/org/repo.git">
          <div class="toolbar">
            <input v-model="form.gitRef" class="input" style="max-width: 10rem" placeholder="ref (optional)">
            <input v-model="form.subdir" class="input" style="max-width: 12rem" placeholder="subdir (optional)">
            <input v-model="form.name" class="input" style="max-width: 10rem" placeholder="name (optional)">
          </div>
          <div class="toolbar">
            <span class="muted" style="font-size: 0.85rem; width: 5.5rem">Enable</span>
            <button type="button" class="btn" :class="{ primary: form.enable === 'none' }" @click="form.enable = 'none'; form.install = false">
              None
            </button>
            <button type="button" class="btn" :class="{ primary: form.enable === 'default' }" @click="form.enable = 'default'">
              Stack default
            </button>
            <button type="button" class="btn" :class="{ primary: form.enable === 'all' }" @click="form.enable = 'all'">
              All
            </button>
            <button
              type="button"
              class="btn"
              :class="{ primary: form.install }"
              :disabled="form.enable === 'none'"
              @click="form.install = !form.install"
            >
              Install them: {{ form.install ? 'yes' : 'no' }}
            </button>
          </div>
          <div class="toolbar">
            <span class="muted" style="font-size: 0.85rem; width: 5.5rem">On conflict</span>
            <button type="button" class="btn" :class="{ primary: form.conflict === 'refuse' }" @click="form.conflict = 'refuse'">
              Refuse
            </button>
            <button type="button" class="btn" :class="{ primary: form.conflict === 'keep' }" @click="form.conflict = 'keep'">
              Keep mine
            </button>
            <button type="button" class="btn" :class="{ primary: form.conflict === 'replace' }" @click="form.conflict = 'replace'">
              Replace
            </button>
          </div>
          <div class="toolbar">
            <button type="button" class="btn primary" :disabled="!!busy" @click="previewAdd">
              {{ busy === 'add' ? '…' : 'Preview add' }}
            </button>
            <button type="button" class="btn" :disabled="!!busy" @click="runArgs('sync-all', ['stack', 'sync'], true)">
              Sync all
            </button>
            <button type="button" class="btn" :disabled="pending" @click="refresh()">
              Refresh
            </button>
            <span v-if="note" class="muted" style="font-size: 0.85rem">{{ note }}</span>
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
      <div v-else-if="!rows.length" class="card muted">
        No stacks.
      </div>
      <div v-for="row in rows" :key="String(row.name)" class="card">
        <div class="card-row">
          <div>
            <strong>{{ row.name }}</strong>
            <span class="pill" style="margin-left: 0.5rem">{{ row.isCore ? 'built in' : row.kind }}</span>
            <div class="muted" style="margin-top: 0.35rem; font-size: 0.9rem">
              {{ row.source }}
              <template v-if="row.ref">
                @ {{ row.ref }}
              </template>
              <template v-if="row.subdir">
                / {{ row.subdir }}
              </template>
            </div>
            <div v-if="Array.isArray(row.apps) && row.apps.length" class="muted" style="margin-top: 0.5rem; font-size: 0.85rem">
              {{ row.apps.slice(0, 40).join(', ') }}{{ row.apps.length > 40 ? ` … +${row.apps.length - 40}` : '' }}
            </div>
          </div>
          <div v-if="row.version || row.synced_at" class="muted" style="font-size: 0.85rem">
            {{ row.version || row.synced_at }}
          </div>
        </div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button type="button" class="btn primary" :disabled="!!busy" @click="sync(String(row.name))">
            Sync
          </button>
          <button type="button" class="btn" :disabled="!!busy" @click="sync(String(row.name), true)">
            Sync, replace changed
          </button>
          <template v-if="!row.isCore">
            <button type="button" class="btn" :disabled="!!busy" @click="remove(String(row.name))">
              Remove
            </button>
            <button type="button" class="btn danger" :disabled="!!busy" @click="remove(String(row.name), true)">
              Remove and delete its app files
            </button>
          </template>
        </div>
        <div class="muted" style="margin-top: 0.5rem; font-size: 0.85rem">
          <template v-if="row.isCore">
            Sync keeps app files you changed. Replace changed takes the embedded version, keeps enabled and pin, and writes a backup.
          </template>
          <template v-else>
            Sync keeps app files you changed. Remove stops tracking and leaves the files; delete also removes app dirs that are not enabled or installed.
          </template>
        </div>
      </div>
    </div>
  </div>
</template>
