export default defineAppConfig({
  seo: {
    title: 'stackr',
    description:
      'Install, update, and remove your tools from Markdown files. CLI, Linux window, web UI, and MCP for agents.',
  },
  header: {
    title: 'stackr',
  },
  navigation: {
    sub: 'header',
  },
  // Force the product dark theme (same ink as stackr-gui / stackr-webui).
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
      primary: 'green',
      neutral: 'zinc',
      success: 'green',
      warning: 'amber',
      error: 'red',
    },
  },
})
