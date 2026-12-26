<script lang="ts">
  // Uma frase traduzida com botões ou destaques no meio: cada `{lacuna}` do texto é um snippet, na
  // ordem que cada idioma pedir.
  import type { Snippet } from 'svelte'
  import { t } from '../lib/texto'
  let { texto, partes, valores = {} }: { texto: string; partes: Record<string, Snippet>; valores?: Record<string, string | number> } = $props()
  const pieces = $derived(t(texto, valores).split(/\{(\w+)\}/))
</script>

{#each pieces as piece, i}{#if i % 2}{@render partes[piece]?.()}{:else}{piece}{/if}{/each}
