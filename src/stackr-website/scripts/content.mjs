// Writes content/docs from the human docs in /docs and the core apps.
// content/docs is generated (gitignored); edit /docs or the app files instead.
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, posix, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parse } from 'yaml'

const site = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const repo = resolve(site, '../..')
const out = join(site, 'content/docs')
const blob = 'https://github.com/jasenmichael/stackr/blob/main'
const appsDir = join(repo, 'src/stackr-core/core-apps')

const guide = [
  ['docs/guide.md', 'index', 'i-lucide-book-open'],
  ['docs/cli.md', 'cli', 'i-lucide-terminal'],
  ['docs/apps.md', 'apps', 'i-lucide-file-code'],
  ['docs/stacks.md', 'stacks', 'i-lucide-layers'],
  ['docs/packages.md', 'packages', 'i-lucide-boxes'],
  ['docs/desktop.md', 'desktop', 'i-lucide-app-window'],
  ['docs/webui.md', 'webui', 'i-lucide-globe'],
  ['docs/agents.md', 'agents', 'i-lucide-bot'],
  ['docs/services.md', 'services', 'i-lucide-server'],
  ['docs/skills.md', 'skills', 'i-lucide-sparkles'],
  ['docs/docker.md', 'docker', 'i-lucide-container'],
  ['docs/development.md', 'development', 'i-lucide-hammer'],
  ['docs/release.md', 'release', 'i-lucide-rocket'],
  ['CHANGELOG.md', 'changelog', 'i-lucide-history'],
]

const categories = {
  runtime: ['Runtimes', 'i-lucide-cpu'],
  cli: ['CLI tools', 'i-lucide-terminal'],
  ai: ['AI agents', 'i-lucide-bot'],
  network: ['Network', 'i-lucide-network'],
}

const pageOf = Object.fromEntries(guide.map(([src, slug]) => [src, slug === 'index' ? '/docs/guide' : `/docs/guide/${slug}`]))

const yamlString = s => JSON.stringify(String(s))

function frontmatter(fields) {
  const lines = ['---']
  for (const [k, v] of Object.entries(fields)) {
    if (v === undefined) continue
    lines.push(`${k}: ${typeof v === 'string' ? yamlString(v) : JSON.stringify(v)}`)
  }
  lines.push('---', '')
  return lines.join('\n')
}

function splitTitle(md) {
  const m = md.match(/^# (.+)\n+/)
  if (!m) return { title: undefined, body: md }
  return { title: m[1].trim(), body: md.slice(m[0].length) }
}

function firstParagraph(md) {
  const para = md.split(/\n\s*\n/).find(p => p.trim() && !/^[#|`>\-*\d]/.test(p.trim()))
  if (!para) return undefined
  return para.replace(/\s+/g, ' ').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/[`*]/g, '').trim()
}

// Links between repo files become site links when the target has a page, GitHub links otherwise.
function rewriteLinks(md, srcFile) {
  return md.replace(/\]\((?!https?:|#|mailto:)([^)\s#]+)(#[^)]*)?\)/g, (all, href, hash = '') => {
    const target = posix.normalize(posix.join(posix.dirname(srcFile), href))
    if (pageOf[target]) return `](${pageOf[target]}${hash})`
    if (target === 'README.md') return `](/${hash})`
    return `](${blob}/${target}${hash})`
  })
}

function writePage(path, fields, body) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, frontmatter(fields) + body.trimEnd() + '\n')
}

function guidePages() {
  writeFileSync(join(out, '1.guide/.navigation.yml'), 'title: Guide\nicon: i-lucide-book-open\n')
  guide.forEach(([src, slug, icon], i) => {
    const { title, body } = splitTitle(readFileSync(join(repo, src), 'utf8'))
    writePage(join(out, '1.guide', `${i}.${slug}.md`), {
      title: slug === 'index' ? 'Getting started' : title,
      description: firstParagraph(body),
      navigation: { icon },
      links: [{ label: 'Source', icon: 'i-simple-icons-github', to: `${blob}/${src}`, target: '_blank' }],
    }, rewriteLinks(body, src))
  })
}

function readApps() {
  return readdirSync(appsDir).sort().map((id) => {
    const text = readFileSync(join(appsDir, id, `${id}.md`), 'utf8')
    const m = text.match(/^---\n([\s\S]*?)\n---\n?([\s\S]*)$/)
    if (!m) throw new Error(`${id}: no frontmatter`)
    return { id, text, meta: parse(m[1]), body: m[2] }
  })
}

function sourceSummary(source) {
  const { type, ...rest } = source
  const detail = rest.package ?? rest.repo ?? rest.crate ?? rest.url ?? ''
  return detail ? `${type} · ${detail}` : type
}

/** Format one `exposes` entry for the Commands glance field (string or structured). */
function exposeLabel(e) {
  if (typeof e === 'string') return e
  if (e && typeof e === 'object') {
    if (e.name) return e.kind && e.kind !== 'cli' ? `${e.name} (${e.kind})` : e.name
    if (e.service) return `${e.kind ?? 'service'}:${e.service}`
  }
  return String(e)
}

const fence = (lang, code, label) => {
  const ticks = code.includes('```') ? '````' : '```'
  return `${ticks}${lang}${label ? ` [${label}]` : ''}\n${code.trimEnd()}\n${ticks}`
}

function appPage(app, byId) {
  const { id, meta, body, text } = app
  const [catTitle] = categories[meta.category] ?? [meta.category]
  const depends = [].concat(meta.depends ?? [])
  const appPath = a => `/docs/apps/${byId[a]?.meta.category ?? ''}/${a}`
  const links = [
    meta.repo && { label: 'Repository', icon: 'i-simple-icons-github', to: meta.repo, target: '_blank' },
    meta.website && { label: 'Website', icon: 'i-lucide-globe', to: meta.website, target: '_blank' },
    { label: 'App file', icon: 'i-lucide-file-code', to: `${blob}/src/stackr-core/core-apps/${id}/${id}.md`, target: '_blank' },
  ].filter(Boolean)

  const s = []
  s.push([
    `:badge[${catTitle}]{color="neutral" variant="subtle"}`,
    `:badge[${meta.source.type}]{variant="subtle"}`,
    ...(meta.tags ?? []).map(t => `:badge[${t}]{color="neutral" variant="outline"}`),
  ].join(' '))
  s.push('## Install')
  s.push(`::code-group\n${fence('bash', `stackr install ${id} --yes`, 'stackr')}\n${fence('bash', `stackr info ${id}\nstackr check`, 'check')}\n${fence('bash', `stackr uninstall ${id}`, 'remove')}\n::`)
  if (depends.length) {
    s.push(`::note\n\`stackr install ${id}\` enables and installs ${depends.map(d => `[${byId[d]?.meta.label ?? d}](${appPath(d)})`).join(', ')} first.\n::`)
  }
  s.push('## At a glance')
  const fields = [
    ['Source', `\`${sourceSummary(meta.source)}\``],
    ['Commands', (meta.exposes ?? []).map(e => `\`${exposeLabel(e)}\``).join(' ')],
    ['Platforms', (meta.platforms ?? []).map(p => `\`${p}\``).join(' ')],
    meta.version && ['Version check', `\`${meta.version}\``],
    depends.length && ['Depends on', depends.map(d => `[${d}](${appPath(d)})`).join(', ')],
  ].filter(Boolean)
  s.push(`::field-group\n${fields.map(([n, v]) => `  ::field{name="${n}"}\n  ${v}\n  ::`).join('\n')}\n::`)
  const notes = splitTitle(body).body.trim().replace(/^#/gm, '##')
  if (notes) s.push('## Notes', notes)
  const docs = [].concat(meta.docs ?? [])
  if (docs.length) s.push('## Upstream docs', docs.map(d => `- [${d.replace(/^https?:\/\//, '')}](${d})`).join('\n'))
  s.push('## App file', `::collapsible{name="${id}.md"}\n${fence('md', text, `${id}.md`)}\n::`)

  return {
    fields: {
      title: meta.label ?? id,
      description: meta.description,
      navigation: { title: meta.label ?? id },
      links,
    },
    body: s.join('\n\n'),
  }
}

function appPages() {
  const apps = readApps()
  const byId = Object.fromEntries(apps.map(a => [a.id, a]))
  writeFileSync(join(out, '2.apps/.navigation.yml'), 'title: Core apps\nicon: i-lucide-boxes\n')

  const groups = Object.entries(categories).map(([cat, [title, icon]], i) => {
    const list = apps.filter(a => a.meta.category === cat)
    return { cat, title, icon, i, list }
  }).filter(g => g.list.length)
  const known = new Set(groups.map(g => g.cat))
  const stray = apps.filter(a => !known.has(a.meta.category))
  if (stray.length) throw new Error(`unknown category for: ${stray.map(a => a.id).join(', ')}`)

  const overview = [
    `stackr ships ${apps.length} core apps. Each one is a Markdown file that is copied into your stackr directory on first run, disabled. \`stackr install <id>\` enables an app and its dependencies, then installs them as your user.`,
    ...groups.map(g => [
      `## ${g.title}`,
      `::card-group\n${g.list.map(a => `  ::card{title="${a.meta.label ?? a.id}" icon="${g.icon}" to="/docs/apps/${g.cat}/${a.id}"}\n  ${a.meta.description ?? ''}\n  ::`).join('\n')}\n::`,
    ].join('\n\n')),
  ].join('\n\n')
  writePage(join(out, '2.apps/0.index.md'), {
    title: 'Core apps',
    description: 'Every app stackr can install out of the box.',
    navigation: { title: 'Overview', icon: 'i-lucide-layout-grid' },
  }, overview)

  for (const g of groups) {
    const dir = join(out, '2.apps', `${g.i + 1}.${g.cat}`)
    mkdirSync(dir, { recursive: true })
    writeFileSync(join(dir, '.navigation.yml'), `title: ${g.title}\nicon: ${g.icon}\n`)
    for (const a of g.list) {
      const { fields, body } = appPage(a, byId)
      writePage(join(dir, `${a.id}.md`), fields, body)
    }
  }
  return apps.length
}

rmSync(out, { recursive: true, force: true })
mkdirSync(join(out, '1.guide'), { recursive: true })
mkdirSync(join(out, '2.apps'), { recursive: true })
guidePages()
const n = appPages()
console.log(`content: ${guide.length} guide pages, ${n} core apps -> ${relative(repo, out)}`)
