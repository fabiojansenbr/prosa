import { mount } from 'svelte'
import { load } from './lib/texto'
import './estilo.css'

// Os rótulos são lidos ao carregar cada módulo: o idioma tem de estar pronto antes.
await load()
const { default: Cartao } = await import('./Cartao.svelte')
mount(Cartao, { target: document.getElementById('app')! })
