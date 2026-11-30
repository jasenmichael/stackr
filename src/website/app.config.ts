export default defineAppConfig({
  seo: {
    title: 'stackr',
    description: 'stackr installs, updates, and removes the tools on your machine from a folder of Markdown files.',
  },
  header: {
    title: 'stackr',
  },
  navigation: {
    sub: 'header',
  },
  // No `github` key: it adds "Edit this page" links, and content/docs is generated.
  // Each generated page links to its source file in the page header instead.
  socials: {
    github: 'https://github.com/jasenmichael/stackr',
  },
  ui: {
    colors: {
      primary: 'amber',
      neutral: 'stone',
    },
  },
})
