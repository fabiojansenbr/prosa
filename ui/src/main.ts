import { mount } from 'svelte'
import { load } from './lib/texto'
import './estilo.css'

// Os rótulos são lidos ao carregar cada módulo: o idioma tem de estar pronto antes.
await load()
const { default: App } = await import('./App.svelte')
mount(App, { target: document.getElementById('app')! })
