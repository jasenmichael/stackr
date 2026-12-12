<script setup lang="ts">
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

watch(
  () => data.value?.settings?.raw,
  (raw) => {
    ymlDraft.value = raw || `shell: bash\njobs: 8\ncheck_ttl: 6h\npath_refresh_timeout: 10s\nstep_timeout: 1h\n`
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

async function act(label: string, args: string[], withPlan = false) {
  busy.value = label
  note.value = ''
  try {
    const res = await stackrRun(args, { withPlan })
    if (!res) return
    note.value = res.output || `${label} ok`
    await Promise.all([refresh(), refreshAll(), refreshMcpCfg(), refreshMcpRun()])
  }
  catch (e: unknown) {
    note.value = e instanceof Error ? e.message : String(e)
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
const skillPackages = computed(() => (data.value?.settings?.skills as string[] | undefined) ?? [])
</script>

<template>
  <div>
    <header class="header">
      <h1>Settings</h1>
      <p>stackr.yml, MCP, skills, paths, and CLI. Same surfaces as the desktop window.</p>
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
          {{ data?.settings?.note || 'CLI writes only surgical skills: edits and the providers: block from stackr init. Save here is your intentional edit.' }}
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
          <code translate="no">mcp-server.yml</code> · tools today: <code translate="no">list_apps</code>, <code translate="no">info_app</code>.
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
