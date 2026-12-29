<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Card, Source, Turn } from '../lib/assistant'
  import { clock } from '../lib/format'
  import { t } from '../lib/texto'

  let { reply, project, source }: {
    reply: Card | Turn
    project?: string
    source?: Snippet<[Source, string | undefined]>
  } = $props()

  const evidence = $derived(reply.evidence ?? [])
  const count = $derived('hits' in reply ? reply.hits.length : reply.sources.length)
</script>

{#snippet location(hit: Card['hits'][number])}
  <small>{hit.path} · {project ? hit.first + '–' + hit.last : clock(hit.first * 1000)}</small>
{/snippet}

{#if 'hits' in reply && reply.pending}
  <p>{t('Consultando fontes…')}</p>
{:else if evidence.length && evidence.length !== count}
  <p>{t('Não foi possível conferir as fontes desta resposta.')}</p>
{:else if evidence.length}
  {#if !evidence[0].claim}<strong>{reply.answer}</strong>{/if}
  {#each evidence as item, i}
    <div class="afirmacao">
      {#if item.claim}<p>{item.claim}</p>{/if}
      {#if item.claim !== item.quote}<blockquote>{item.quote}</blockquote>{/if}
      {#if 'hits' in reply}
        <details>
          <summary>{t('Ver fontes')} · {@render location(reply.hits[i])}</summary>
          <pre>{reply.hits[i].body}</pre>
        </details>
      {:else}
        {@render source?.(reply.sources[i], item.quote)}
      {/if}
    </div>
  {/each}
{:else}
  <p>{reply.answer}</p>
  {#if 'sources' in reply}
    {#each reply.sources as ref}
      {@render source?.(ref, undefined)}
    {/each}
  {:else if reply.hits.length}
    <details>
      <summary>{t('Trechos da busca')} ({reply.hits.length})</summary>
      {#each reply.hits as hit}
        {@render location(hit)}
        <pre>{hit.body}</pre>
      {/each}
    </details>
  {/if}
{/if}

<style>
  .afirmacao { display:grid; gap:.4rem; margin-block:.6rem; min-width:0; }
  p, blockquote, pre, summary { white-space:pre-wrap; overflow-wrap:anywhere; }
  blockquote { margin:0; padding:.45rem .7rem; border-left:3px solid var(--acafrao); color:var(--tinta-2); font-size:.94rem; }
  pre { max-height:12rem; overflow:auto; font-size:.86rem; }
  summary { cursor:pointer; }
</style>
