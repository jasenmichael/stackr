export default defineAppConfig({
  seo: {
    title: 'stackr',
    description:
      'Search, install, update, and remove tools from desired-state package names and optional app recipes. CLI, Linux window, web UI, and MCP for agents.',
  },
  header: {
    title: 'stackr',
  },
  navigation: {
    sub: 'header',
  },
  // Dark default; header color-mode toggle can switch to light (pink/turquoise/ginger).
  docus: {
    colorMode: 'dark',
  },
  // No `github` key: it adds "Edit this page" links, and content/docs is generated.
  // Each generated page links to its source file in the page header instead.
  socials: {
    github: 'https://github.com/jasenmichael/stackr',
  },
  ui: {
    colors: {
      primary: 'orange',
      neutral: 'zinc',
      success: 'orange',
      warning: 'turquoise',
      error: 'red',
    },
  },
})
