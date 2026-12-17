<script setup lang="ts">
import type { ProvidersPrefs } from '../utils/providersYml'
import { replaceProvidersBlock } from '../utils/providersYml'

const refreshAll = inject('stackrRefresh') as () => Promise<void>
const { data, refresh, pending } = await useFetch('/api/settings')
const { data: mcpCfg, refresh: refreshMcpCfg } = await useFetch('/api/config/mcp-server')
const { data: mcpRun, refresh: refreshMcpRun } = await useFetch('/api/mcp-server')

const busy = ref('')
const note = ref('')
const ymlDraft = ref('')
const mcpHost = ref('127.0.0.1')
const mcpPort = ref(3921)
const skillPackage = ref('jasenmichael/stackr')
const providersDraft = reactive<ProvidersPrefs>({
  enabled: [],
  prefer: [],
  allow_sudo: [],
  min_trust: 'untrusted',
})
const providersEnabledText = ref('')
const providersPreferText = ref('')
const providersSudoText = ref('')

function listText(items: string[]) {
  return items.join(', ')
}
function parseList(text: string) {
  return text.split(/[,\s]+/).map(s => s.trim()).filter(Boolean)
}
function syncProvidersFromData() {
  const p = (data.value?.settings?.providers || {
    enabled: [],
    prefer: [],
    allow_sudo: [],
    min_trust: 'untrusted',
  }) as ProvidersPrefs
  providersDraft.enabled = [...(p.enabled || [])]
  providersDraft.prefer = [...(p.prefer || [])]
  providersDraft.allow_sudo = [...(p.allow_sudo || [])]
  providersDraft.min_trust = p.min_trust || 'untrusted'
  providersEnabledText.value = listText(providersDraft.enabled)
  providersPreferText.value = listText(providersDraft.prefer)
  providersSudoText.value = listText(providersDraft.allow_sudo)
}

watch(
  () => data.value?.settings?.raw,
  (raw) => {
    ymlDraft.value = raw || `shell: bash\njobs: 8\ncheck_ttl: 6h\npath_refresh_timeout: 10s\nstep_timeout: 1h\n`
    syncProvidersFromData()
  },
  { immediate: true },
)
watch(
  () => mcpCfg.value?.config,
  (c) => {
    if (!c) return
    mcpHost.value = c.host || '127.0.0.1'
    mcpPort.value = c.port || 3921
  },
  { immediate: true },
)

async function act(label: string, args: string[], withPlan = false): Promise<boolean> {
  busy.value = label
  note.value = ''
  try {
    const res = await stackrRun(args, { withPlan })
    if (!res) return false
    note.value = res.output || `${label} ok`
    await Promise.all([refresh(), refreshAll(), refreshMcpCfg(), refreshMcpRun()])
    return res.ok
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
    return false
  }
  finally {
    busy.value = ''
  }
}

async function saveYml() {
  busy.value = 'yml'
  note.value = ''
  try {
    await $fetch('/api/config/stackr-yml', {
      method: 'PUT',
      body: { raw: ymlDraft.value },
      headers: localAuthHeaders(),
    })
    note.value = 'saved stackr.yml'
    await refresh()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}

async function saveProviders() {
  providersDraft.enabled = parseList(providersEnabledText.value)
  providersDraft.prefer = parseList(providersPreferText.value)
  providersDraft.allow_sudo = parseList(providersSudoText.value)
  ymlDraft.value = replaceProvidersBlock(ymlDraft.value, { ...providersDraft })
  await saveYml()
}

function hostManagers(h: Record<string, unknown> | null | undefined) {
  const managers = (h?.managers || {}) as Record<string, { available?: boolean }>
  return Object.entries(managers)
    .filter(([, v]) => v?.available)
    .map(([id]) => id)
    .sort()
}

function hostLine(h: Record<string, unknown> | null | undefined) {
  if (!h) return 'No host profile yet. Run Rescan or stackr init.'
  const distro = (h.distro || {}) as Record<string, unknown>
  const distroBit = distro.id
    ? `${distro.id}${distro.version_id ? ` ${distro.version_id}` : ''}`
    : ''
  return [h.os, h.arch, distroBit, h.libc, h.env].filter(Boolean).join(' · ')
}

function cacheLine(c: Record<string, unknown> | null | undefined) {
  if (!c) return 'Cache status unavailable (needs a stackr with cache status --json).'
  return `${c.root || '—'} · ${c.blobs ?? '—'} blobs · ${c.blob_bytes ?? '—'} bytes`
}

async function saveMcp() {
  busy.value = 'mcp-cfg'
  note.value = ''
  try {
    await $fetch('/api/config/mcp-server', {
      method: 'PUT',
      body: { host: mcpHost.value, port: mcpPort.value },
      headers: localAuthHeaders(),
    })
    note.value = 'saved mcp-server.yml'
    await refreshMcpCfg()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}

async function mcpAction(action: 'start' | 'stop') {
  busy.value = `mcp-${action}`
  note.value = ''
  try {
    await $fetch('/api/mcp-server', {
      method: 'POST',
      body: { action },
      headers: localAuthHeaders(),
    })
    note.value = `${action} mcp-server`
    await refreshMcpRun()
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    busy.value = ''
  }
}

const packageName = ref('')

function packageInput(): string | null {
  const name = packageName.value.trim()
  if (!name) {
    note.value = 'Enter a package name, for example ripgrep.'
    return null
  }
  return name
}

async function addPackage() {
  const name = packageInput()
  if (!name) return
  if (await act('packages', ['packages', 'add', name], false)) packageName.value = ''
}

async function removePackage(name: string) {
  await act('packages', ['packages', 'remove', name], false)
}

async function installPackageNow() {
  const name = packageInput()
  if (!name) return
  await act('install-package', ['install-package', name], true)
}

type PackageHit = {
  name: string
  provider: string
  version?: string
  description?: string
  managerInstalled: boolean
  kind: 'registry' | 'recipe'
}

const searchQuery = ref('')
const searching = ref(false)
const searchError = ref('')
const searchedFor = ref('')
const searchHits = ref<PackageHit[]>([])

async function searchPackages() {
  const q = searchQuery.value.trim()
  if (!q) {
    searchError.value = 'Enter a package name to search for.'
    return
  }
  searching.value = true
  searchError.value = ''
  try {
    const res = await $fetch<{ ok: boolean; query: string; hits: PackageHit[]; error: string | null }>(
      '/api/packages/search',
      { query: { q } },
    )
    searchedFor.value = res.query
    searchHits.value = res.hits
    if (!res.ok) searchError.value = res.error || 'Search failed. Try again.'
  }
  catch (e: unknown) {
    searchError.value = e instanceof Error ? e.message : String(e)
  }
  finally {
    searching.value = false
  }
}

async function addHit(hit: PackageHit) {
  await act('packages', ['packages', 'add', hit.name], false)
}

async function installHit(hit: PackageHit) {
  if (hit.kind === 'recipe') {
    await act('install-package', ['enable', hit.name, '--install'], true)
    return
  }
  await act('install-package', ['install-package', hit.name, '--provider', hit.provider], true)
}

async function applyPackages() {
  await act('apply', ['apply'], true)
}

async function syncSkills() {
  await act('skills', ['skills', 'sync'], false)
}

async function updateSkills() {
  await act('skills', ['skills', 'update'], false)
}

async function addSkillPackage() {
  const pkg = skillPackage.value.trim()
  if (!pkg) {
    note.value = 'Enter a skill package (e.g. jasenmichael/stackr)'
    return
  }
  await act('skills', ['skills', 'add', pkg], false)
}

async function removeSkillPackage(pkg: string) {
  await act('skills', ['skills', 'remove', pkg], false)
}

const effective = computed(() => data.value?.settings?.effective ?? {})
const desiredPackages = computed(() => (data.value?.settings?.packages as string[] | undefined) ?? [])
const skillPackages = computed(() => (data.value?.settings?.skills as string[] | undefined) ?? [])
const host = computed(() => (data.value?.host || null) as Record<string, unknown> | null)
const cache = computed(() => (data.value?.cache || null) as Record<string, unknown> | null)
</script>

<template>
  <div>
    <header class="header">
      <h1>Settings</h1>
      <p>Host, providers, packages, cache, stackr.yml, MCP, skills, and CLI. Same surfaces as the desktop window.</p>
    </header>
    <div class="content">
      <div class="toolbar">
        <button type="button" class="btn" :disabled="pending" @click="() => { refresh(); refreshMcpCfg(); refreshMcpRun() }">
          Refresh
        </button>
        <span v-if="note" class="muted" role="status" aria-live="polite" style="font-size: 0.85rem; white-space: pre-wrap">{{ note }}</span>
      </div>

      <div v-if="data && data.ok === false" class="err">
        {{ data.error }}
      </div>

      <div class="card">
        <strong>Appearance</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          Dark is default. Use Light/Dark in the sidebar. Brand mark: pink, turquoise, ginger.
        </div>
      </div>

      <div class="card">
        <strong>Entry points</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          Launch surfaces from the CLI. This page configures them; it does not replace them.
        </div>
        <div class="settings-grid" style="margin-top: 0.75rem">
          <div class="settings-row">
            <span class="muted">Web UI</span>
            <code translate="no">stackr webui</code>
          </div>
          <div class="settings-row">
            <span class="muted">Desktop</span>
            <code translate="no">stackr gui</code>
          </div>
          <div class="settings-row">
            <span class="muted">MCP stdio</span>
            <code translate="no">stackr mcp</code>
          </div>
          <div class="settings-row">
            <span class="muted">MCP HTTP</span>
            <span class="muted">Start/Stop in the card below</span>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="muted" style="font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.04em">
          Stack directory
        </div>
        <div style="margin-top: 0.35rem">
          <code>{{ data?.dir || '—' }}</code>
        </div>
      </div>


      <div class="card">
        <strong>Host profile</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          From <code>cache/host.json</code> (<code>stackr host scan --json</code>). Used for provider selection.
        </div>
        <div style="margin-top: 0.65rem">{{ hostLine(host) }}</div>
        <div v-if="hostManagers(host).length" class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          Managers: {{ hostManagers(host).join(', ') }}
        </div>
        <div v-if="host?.scanned_at" class="muted" style="margin-top: 0.25rem; font-size: 0.8rem">
          Scanned {{ host.scanned_at }}
        </div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button type="button" class="btn" :disabled="!!busy" @click="act('host-scan', ['host', 'scan'], false)">
            {{ busy === 'host-scan' ? '…' : 'Rescan host' }}
          </button>
          <button type="button" class="btn primary" :disabled="!!busy" @click="act('init', ['init'], true)">
            {{ busy === 'init' ? '…' : 'Run stackr init' }}
          </button>
        </div>
      </div>

      <div class="card">
        <strong>Provider preferences</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          <code>providers:</code> in stackr.yml. Init writes a host-aware baseline; Save writes your edit.
        </div>
        <div class="settings-grid" style="margin-top: 0.75rem">
          <label class="muted" for="prov-enabled">enabled</label>
          <input id="prov-enabled" v-model="providersEnabledText" class="input" name="prov-enabled" placeholder="npm, nix, cargo…" autocomplete="off" spellcheck="false" translate="no">
          <label class="muted" for="prov-prefer">prefer</label>
          <input id="prov-prefer" v-model="providersPreferText" class="input" name="prov-prefer" placeholder="npm, nix…" autocomplete="off" spellcheck="false" translate="no">
          <label class="muted" for="prov-sudo">allow_sudo</label>
          <input id="prov-sudo" v-model="providersSudoText" class="input" name="prov-sudo" placeholder="apt…" autocomplete="off" spellcheck="false" translate="no">
          <label class="muted" for="prov-trust">min_trust</label>
          <select id="prov-trust" v-model="providersDraft.min_trust" class="input" name="prov-trust">
            <option value="official">official</option>
            <option value="community">community</option>
            <option value="untrusted">untrusted</option>
          </select>
        </div>
        <div class="toolbar" style="margin-top: 0.5rem">
          <button type="button" class="btn primary" :disabled="!!busy" @click="saveProviders">
            {{ busy === 'yml' ? 'Saving…' : 'Save providers' }}
          </button>
        </div>
      </div>

      <div class="card">
        <strong>Packages</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          <code>packages:</code> in stackr.yml. Apply installs each one with the first available
          manager in <code>prefer</code> order. Remove takes a package off the list; it does not uninstall it.
          Search finds a package across managers. Install on a result uses that result's manager; Add saves only the name, so Apply still picks the manager from <code>prefer</code>.
        </div>
        <div v-if="!desiredPackages.length" class="muted" style="margin-top: 0.65rem; font-size: 0.85rem">
          No packages yet. Add one by name, then Apply.
        </div>
        <ul v-else style="list-style: none; margin: 0.65rem 0 0; padding: 0" aria-label="Desired packages">
          <li
            v-for="pkg in desiredPackages"
            :key="pkg"
            class="settings-row"
            style="margin-top: 0.45rem"
          >
            <code translate="no" style="overflow-wrap: anywhere">{{ pkg }}</code>
            <button
              type="button"
              class="btn"
              :disabled="!!busy"
              :aria-label="`Remove ${pkg} from packages`"
              @click="removePackage(pkg)"
            >
              Remove
            </button>
          </li>
        </ul>
        <form class="toolbar" style="margin-top: 0.75rem; flex-wrap: wrap" @submit.prevent="addPackage">
          <label class="sr-only" for="package-name">Package name</label>
          <input
            id="package-name"
            v-model="packageName"
            class="input"
            name="package-name"
            placeholder="ripgrep…"
            autocomplete="off"
            spellcheck="false"
            translate="no"
          >
          <button type="submit" class="btn" :disabled="!!busy">
            {{ busy === 'packages' ? 'Saving…' : 'Add package' }}
          </button>
          <button type="button" class="btn" :disabled="!!busy" @click="installPackageNow">
            {{ busy === 'install-package' ? 'Installing…' : 'Install now' }}
          </button>
          <button type="button" class="btn primary" :disabled="!!busy || !desiredPackages.length" @click="applyPackages">
            {{ busy === 'apply' ? 'Applying…' : 'Apply packages' }}
          </button>
        </form>
        <div class="muted" style="margin-top: 0.4rem; font-size: 0.8rem">
          Install now installs the typed name without adding it to the list. Install and Apply show the plan first.
        </div>

        <form role="search" class="toolbar" style="margin-top: 1rem; flex-wrap: wrap" @submit.prevent="searchPackages">
          <label class="sr-only" for="package-search">Search package managers</label>
          <input
            id="package-search"
            v-model="searchQuery"
            class="input"
            type="search"
            name="package-search"
            placeholder="Search packages, e.g. ripgrep…"
            autocomplete="off"
            spellcheck="false"
            translate="no"
          >
          <button type="submit" class="btn" :disabled="searching">
            {{ searching ? 'Searching…' : 'Search' }}
          </button>
        </form>
        <div class="muted" role="status" aria-live="polite" style="margin-top: 0.4rem; font-size: 0.8rem">
          <template v-if="searching">
            Searching host and portable package managers. This can take up to a minute.
          </template>
          <template v-else-if="searchedFor && !searchError">
            {{ searchHits.length ? `${searchHits.length} result${searchHits.length === 1 ? '' : 's'} for “${searchedFor}”.` : `No matches for “${searchedFor}”. Check the spelling or try a shorter name.` }}
          </template>
        </div>
        <div v-if="searchError" class="err" style="margin-top: 0.5rem">
          {{ searchError }}
        </div>
        <ul v-if="searchHits.length" style="list-style: none; margin: 0.5rem 0 0; padding: 0" aria-label="Search results">
          <li
            v-for="hit in searchHits"
            :key="`${hit.provider}:${hit.name}`"
            class="settings-row"
            style="align-items: start; margin-top: 0.45rem"
          >
            <div style="min-width: 0">
              <code translate="no" style="overflow-wrap: anywhere">{{ hit.name }}</code>
              <span class="pill" style="margin-left: 0.4rem" translate="no">{{ hit.kind === 'recipe' ? 'stackr app' : hit.provider }}</span>
              <span v-if="hit.version" class="muted" style="margin-left: 0.4rem; font-size: 0.8rem; font-variant-numeric: tabular-nums" translate="no">{{ hit.version }}</span>
              <span v-if="!hit.managerInstalled" class="muted" style="margin-left: 0.4rem; font-size: 0.8rem">{{ hit.provider }} not installed</span>
              <div v-if="hit.description && hit.description !== hit.name" class="muted" style="font-size: 0.8rem; margin-top: 0.15rem">
                {{ hit.description }}
              </div>
            </div>
            <div class="toolbar" style="flex-shrink: 0">
              <button
                v-if="hit.kind === 'registry'"
                type="button"
                class="btn"
                :disabled="!!busy || desiredPackages.includes(hit.name)"
                :aria-label="desiredPackages.includes(hit.name) ? `${hit.name} is already in packages` : `Add ${hit.name} to packages`"
                @click="addHit(hit)"
              >
                {{ desiredPackages.includes(hit.name) ? 'In packages' : 'Add' }}
              </button>
              <button
                type="button"
                class="btn"
                :disabled="!!busy"
                :aria-label="hit.kind === 'recipe' ? `Enable and install the ${hit.name} app` : `Install ${hit.name} with ${hit.provider}`"
                @click="installHit(hit)"
              >
                {{ hit.kind === 'recipe' ? 'Enable and install' : 'Install' }}
              </button>
            </div>
          </li>
        </ul>
      </div>

      <div class="card">
        <strong>Download cache</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          Content-addressed cache (<code>stackr cache status</code>).
        </div>
        <div style="margin-top: 0.65rem; font-size: 0.9rem">{{ cacheLine(cache) }}</div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button type="button" class="btn" :disabled="pending || !!busy" @click="refresh()">Refresh status</button>
          <button type="button" class="btn" :disabled="!!busy" @click="act('cache-prune', ['cache', 'prune'], true)">
            {{ busy === 'cache-prune' ? '…' : 'Prune cache' }}
          </button>
        </div>
      </div>

      <div class="card">
        <strong>stackr CLI</strong>
        <div style="margin-top: 0.5rem">
          <code>{{ data?.bin || '—' }}</code>
        </div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <button type="button" class="btn" :disabled="!!busy" @click="act('check', ['check', 'stackr'])">
            Check stackr
          </button>
          <button type="button" class="btn primary" :disabled="!!busy" @click="act('update', ['update', 'stackr'], true)">
            Update stackr
          </button>
        </div>
      </div>

      <div class="card">
        <strong>Global settings</strong>
        <span class="pill" style="margin-left: 0.5rem">{{ data?.settings?.exists ? 'stackr.yml' : 'defaults' }}</span>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          {{ data?.settings?.note || 'The CLI edits stackr.yml only surgically (skills:, packages:, providers). Save here is your intentional full-file edit.' }}
        </div>
        <div class="settings-grid" style="margin-top: 0.75rem">
          <div v-for="(val, key) in effective" :key="String(key)" class="settings-row">
            <span class="muted">{{ key }}</span>
            <code>{{ val === null || val === undefined ? '—' : val }}</code>
          </div>
        </div>
        <label class="muted" for="stackr-yml" style="display: block; margin-top: 0.75rem; font-size: 0.75rem; text-transform: uppercase">Edit stackr.yml</label>
        <textarea
          id="stackr-yml"
          v-model="ymlDraft"
          class="input"
          name="stackr-yml"
          rows="8"
          autocomplete="off"
          spellcheck="false"
          translate="no"
          style="font-family: var(--mono); max-width: 100%"
        />
        <div class="toolbar" style="margin-top: 0.5rem">
          <button type="button" class="btn primary" :disabled="busy === 'yml'" @click="saveYml">
            {{ busy === 'yml' ? 'Saving…' : 'Save stackr.yml' }}
          </button>
        </div>
      </div>

      <div class="card">
        <strong>MCP HTTP Server</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          <code translate="no">mcp-server.yml</code> · same tools as stdio MCP (apps, plans, packages, search, stacks, skills).
          Stdio MCP: run <code translate="no">stackr mcp</code> from the agent config (not a long-lived UI process).
        </div>
        <div class="toolbar" style="margin-top: 0.75rem">
          <label class="sr-only" for="mcp-host">MCP host</label>
          <input
            id="mcp-host"
            v-model="mcpHost"
            class="input"
            name="mcp-host"
            style="max-width: 10rem"
            placeholder="127.0.0.1…"
            autocomplete="off"
            spellcheck="false"
            translate="no"
          >
          <label class="sr-only" for="mcp-port">MCP port</label>
          <input
            id="mcp-port"
            v-model.number="mcpPort"
            class="input"
            name="mcp-port"
            style="max-width: 6rem"
            type="number"
            min="1"
            max="65535"
            placeholder="3921…"
            inputmode="numeric"
            autocomplete="off"
          >
          <button type="button" class="btn" :disabled="!!busy" @click="saveMcp">
            {{ busy === 'mcp-cfg' ? 'Saving…' : 'Save mcp-server.yml' }}
          </button>
        </div>
        <div class="toolbar" style="margin-top: 0.5rem">
          <span v-if="mcpRun?.running" class="ok-dot">running {{ mcpRun.url }}</span>
          <span v-else class="muted">stopped</span>
          <button
            v-if="!mcpRun?.running"
            type="button"
            class="btn primary"
            :disabled="!!busy"
            @click="mcpAction('start')"
          >
            Start mcp-server
          </button>
          <button
            v-else
            type="button"
            class="btn danger"
            :disabled="!!busy"
            @click="mcpAction('stop')"
          >
            Stop mcp-server
          </button>
          <button
            v-if="mcpRun?.url"
            type="button"
            class="btn"
            @click="navigator.clipboard.writeText(mcpRun.url)"
          >
            Copy URL
          </button>
        </div>
      </div>

      <div class="card">
        <strong>Skills</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          Managed via <code>stackr.yml</code> <code>skills:</code> and <code>npx skills</code>.
          Needs Node on PATH (<code>stackr install node</code> if missing).
        </div>
        <div v-if="!skillPackages.length" class="muted" style="margin-top: 0.65rem; font-size: 0.85rem">
          No packages yet. Add <code>jasenmichael/stackr</code> (or Sync) to install stackr’s skills.
        </div>
        <ul v-else style="list-style: none; margin: 0.65rem 0 0; padding: 0">
          <li
            v-for="pkg in skillPackages"
            :key="pkg"
            class="settings-row"
            style="margin-top: 0.45rem"
          >
            <code>{{ pkg }}</code>
            <button
              type="button"
              class="btn"
              :disabled="!!busy"
              @click="removeSkillPackage(pkg)"
            >
              Remove
            </button>
          </li>
        </ul>
        <div class="toolbar" style="margin-top: 0.75rem; flex-wrap: wrap">
          <label class="sr-only" for="skill-package">Skill package</label>
          <input
            id="skill-package"
            v-model="skillPackage"
            class="input"
            name="skill-package"
            placeholder="jasenmichael/stackr"
            autocomplete="off"
            spellcheck="false"
            translate="no"
          >
          <button type="button" class="btn" :disabled="!!busy" @click="addSkillPackage">
            Add package
          </button>
          <button type="button" class="btn" :disabled="!!busy" @click="updateSkills">
            Update
          </button>
          <button type="button" class="btn primary" :disabled="!!busy" @click="syncSkills">
            Sync skills
          </button>
        </div>
      </div>

      <div class="card">
        <strong>Config paths</strong>
        <div class="muted" style="margin-top: 0.35rem; font-size: 0.85rem">
          Inventory under <code>$STACKR_DIR</code>. Edit <code>stackr.yml</code> and
          <code>mcp-server.yml</code> in the cards above. Per-app overrides live on Apps;
          standalone services on Services. <code>webui.yml</code> is reserved (unused). Copy a path
          for your editor.
        </div>
        <div
          v-for="p in (data?.paths ?? [])"
          :key="p.rel"
          class="settings-row"
          style="align-items: start; margin-top: 0.65rem"
        >
          <div>
            <code>{{ p.rel }}</code>
            <div v-if="p.blurb" class="muted" style="font-size: 0.8rem; margin-top: 0.15rem">
              {{ p.blurb }}
            </div>
          </div>
          <div class="toolbar" style="flex-shrink: 0">
            <span class="pill" :class="p.exists ? 'on' : ''">{{ p.exists ? 'present' : 'missing' }}</span>
            <button
              type="button"
              class="btn"
              @click="navigator.clipboard.writeText(p.path); note = `copied ${p.path}`"
            >
              Copy path
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
