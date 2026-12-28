import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

const entry = (name: string) => new URL(name, import.meta.url).pathname

export default defineConfig({
  plugins: [svelte()],
  server: { port: 1420, strictPort: true },
  clearScreen: false,
  build: {
    target: ['es2022', 'safari16'],
    // Fontes sempre em arquivo: a CSP do app não precisa liberar data:.
    assetsInlineLimit: 0,
    rolldownOptions: {
      input: { escuta: entry('escuta.html'), index: entry('index.html'), faixa: entry('faixa.html'), cartao: entry('cartao.html') },
    },
  },
})
