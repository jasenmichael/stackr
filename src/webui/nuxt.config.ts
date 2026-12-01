// Companion web UI for stackr. Local only: it binds to 127.0.0.1 (see the dev script;
// the production host/port is set when the server lands).
export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  devtools: { enabled: false },
  // Build outputs live under the repo's build/, one folder per src/ package.
  nitro: {
    output: { dir: '../../build/webui' },
    // Stub: WebSocket support for live service status and logs, wired up later.
    experimental: { websocket: true },
  },
})
