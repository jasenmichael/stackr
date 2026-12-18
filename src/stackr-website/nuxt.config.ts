import { useNuxt } from '@nuxt/kit'

export default defineNuxtConfig({
  extends: ['docus'],
  // Local docs preview only (prod is static GitHub Pages). Port 7438 — not 3000.
  // Override with PORT / NITRO_PORT. Adjacent to stackr-webui (7437).
  devServer: {
    host: '127.0.0.1',
    port: 7438,
  },
  // Build outputs live under the repo's build/, one folder per src/ package.
  // .nuxt stays here: Nuxt Content expects it under the app root.
  nitro: {
    output: { dir: '../../build/stackr-website' },
  },
  site: {
    name: 'stackr',
    url: 'https://jasenmichael.github.io/stackr',
  },
  // Docs site is static (GitHub Pages). No MCP server here — that belongs in stackr-mcp / webui later.
  mcp: false,
  // Pages serves the site under /stackr/; a robots.txt only works at a domain root.
  robots: { robotsTxt: false },
  // Brand fonts (loaded by @nuxt/fonts via Docus / Nuxt UI).
  fonts: {
    families: [
      { name: 'IBM Plex Sans', provider: 'google' },
      { name: 'IBM Plex Mono', provider: 'google' },
    ],
  },
  colorMode: {
    preference: 'dark',
    fallback: 'dark',
    classSuffix: '',
  },
  llms: {
    domain: 'https://jasenmichael.github.io/stackr',
    title: 'stackr',
    description:
      'Search, install, update, and remove tools from desired-state package names and optional app recipes. CLI, packages, and MCP for agents.',
  },
  hooks: {
    // Docus fills `github` from the git remote and builds "Edit this page" links from it.
    // content/docs is generated, so those links would 404. Pages link their real source instead.
    'modules:done'() {
      const nuxt = useNuxt()
      nuxt.options.appConfig.github = false
    },
  },
})
