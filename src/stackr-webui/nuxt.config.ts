// Package web UI for stackr. Loopback only. Default port 7437 (dev + prod) — not 3000
// (leave that free for other local servers). Override with PORT / NITRO_PORT.
export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  devtools: { enabled: false },
  devServer: {
    host: '127.0.0.1',
    port: 7437,
  },
  app: {
    head: {
      title: 'stackr',
      link: [
        { rel: 'icon', type: 'image/x-icon', href: '/favicon.ico?v=11' },
        { rel: 'icon', type: 'image/png', href: '/favicon.png?v=11' },
        { rel: 'apple-touch-icon', href: '/apple-touch-icon.png?v=11' },
      ],
    },
  },
  // Build outputs live under the repo's build/, one folder per src/ package.
  nitro: {
    output: { dir: '../../build/stackr-webui' },
    // bun --compile rewrites import.meta.url to /$bunfs/root, so the default
    // public-dir read looks for /$bunfs/public and 404s (filters and icon die).
    // Inline embeds each public file in the server bundle instead.
    serveStatic: 'inline',
    // Live mutate lines: /ws/run (see server/routes/ws/run.ts).
    experimental: { websocket: true },
  },
})
