import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// https://vite.dev/config/
// The same build serves the web deployment (`npm run build` → dist/) and the
// Tauri desktop app (`npm run desktop:build`, which bundles dist/).
export default defineConfig({
  plugins: [react()],
  // Keep Tauri/Rust output visible in the terminal during `tauri dev`.
  clearScreen: false,
  server: {
    watch: { ignored: ['**/src-tauri/**'] },
  },
})
