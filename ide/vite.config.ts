import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [react()],
  server: {
    host: '0.0.0.0',
    port: 12000,
    allowedHosts: true,
    proxy: {
      '/api': 'http://127.0.0.1:12001',
    },
  },
  preview: {
    host: '0.0.0.0',
    port: 12000,
    allowedHosts: true,
  },
})
