import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Frontend para Tauri. electron.vite.config.ts sigue sirviendo a Electron hasta que se borre en la fase 5.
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
