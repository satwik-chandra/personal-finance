import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// App version surfaced in the sidebar; keep in sync with Cargo workspace.
const APP_VERSION = '0.1.0'

// Dev workflow (P0+):
//   terminal 1: cargo run -p server -- --dev        (API on 8787)
//   terminal 2: cd ui && npm run dev                (Vite on 5173, proxies /api)
export default defineConfig({
  plugins: [react()],
  define: {
    __APP_VERSION__: JSON.stringify(APP_VERSION),
  },
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:8787',
    },
  },
})
