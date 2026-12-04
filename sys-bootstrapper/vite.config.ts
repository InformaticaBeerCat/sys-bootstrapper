import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // target/ de Rust tiene miles de archivos; vigilarlo solo gasta CPU.
    watch: { ignored: ['**/src-tauri/**'] }
  }
})
