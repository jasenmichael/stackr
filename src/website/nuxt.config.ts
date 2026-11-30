import { useNuxt } from '@nuxt/kit'

export default defineNuxtConfig({
  extends: ['docus'],
  // Build outputs live under the repo's build/, one folder per src/ package.
  // .nuxt stays here: Nuxt Content expects it under the app root.
  nitro: {
    output: { dir: '../../build/website' },
  },
  site: {
    name: 'stackr',
    url: 'https://jasenmichael.github.io/stackr',
  },
  // GitHub Pages serves static files, so the MCP server only runs under `nuxt dev`.
  $development: {
    mcp: { enabled: true, name: 'stackr docs' },
  },
  $production: {
    mcp: { enabled: false },
  },
  // Pages serves the site under /stackr/; a robots.txt only works at a domain root.
  robots: { robotsTxt: false },
  llms: {
    domain: 'https://jasenmichael.github.io/stackr',
    title: 'stackr',
    description: 'stackr installs, updates, and removes the tools on your machine from a folder of Markdown files.',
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
