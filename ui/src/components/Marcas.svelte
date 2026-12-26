<script lang="ts">
  import { t } from '../lib/texto'
  import { diff } from '../lib/diff'

  let { before, after }: { before: string; after: string } = $props()
  const pieces = $derived(diff(before, after))
</script>

{#each pieces as p, i (i)}
  {#if p.kind === 'out'}<del><span class="so-leitor">{t('cortado:')} </span>{p.text}</del>
  {:else if p.kind === 'in'}<ins><span class="so-leitor">{t('inserido:')} </span>{p.text}</ins>
  {:else if p.kind === 'touch'}<span class="tocada">{p.text}</span>
  {:else}{p.text}{/if}{' '}
{/each}

<style>
  del { color: var(--tinta-3); text-decoration-color: var(--erro); text-decoration-thickness: 1.5px; }
  .tocada { text-decoration: underline; text-decoration-color: var(--acafrao); text-decoration-thickness: 2px; text-underline-offset: 0.2em; }
  ins { background: var(--marca); color: var(--sobre-marca); text-decoration: none; border-radius: 2px; padding: 0.02em 0.2em; box-decoration-break: clone; -webkit-box-decoration-break: clone; }
</style>
