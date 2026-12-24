<script lang="ts">
  import { parse, type Block, type Inline } from '../lib/markdown'

  let { text, onlink }: { text: string; onlink: (url: string) => void } = $props()
  const tree = $derived(parse(text))
</script>

{#snippet inlines(kids: Inline[])}
  {#each kids as k, i (i)}{#if k.t === 'text'}{k.text}{:else if k.t === 'code'}<code>{k.text}</code>{:else if k.t === 'br'}<br />{:else if k.t === 'strong'}<strong>{@render inlines(k.kids)}</strong>{:else if k.t === 'em'}<em>{@render inlines(k.kids)}</em>{:else if k.t === 'del'}<del>{@render inlines(k.kids)}</del>{:else if k.t === 'link'}<a href={k.href} title={k.href} onclick={(e) => { e.preventDefault(); onlink(k.href) }} onauxclick={(e) => e.preventDefault()}>{@render inlines(k.kids)}</a>{/if}{/each}
{/snippet}

{#snippet blocks(list: Block[])}
  {#each list as b, i (i)}
    {#if b.t === 'p'}<p>{@render inlines(b.kids)}</p>
    {:else if b.t === 'h'}<svelte:element this={b.level < 3 ? 'h2' : 'h3'}>{@render inlines(b.kids)}</svelte:element>
    {:else if b.t === 'code'}<pre><code>{b.text}</code></pre>
    {:else if b.t === 'quote'}<blockquote>{@render blocks(b.kids)}</blockquote>
    {:else if b.t === 'hr'}<hr />
    {:else if b.t === 'list'}
      <svelte:element this={b.ordered ? 'ol' : 'ul'} start={b.ordered ? b.start : undefined}>
        {#each b.items as item, j (j)}<li>{@render blocks(item)}</li>{/each}
      </svelte:element>
    {:else}
      <div class="rola">
        <table>
          <thead><tr>{#each b.head as c, j (j)}<th scope="col">{@render inlines(c)}</th>{/each}</tr></thead>
          <tbody>{#each b.rows as r, j (j)}<tr>{#each r as c, l (l)}<td>{@render inlines(c)}</td>{/each}</tr>{/each}</tbody>
        </table>
      </div>
    {/if}
  {/each}
{/snippet}

<div class="md escrita">{@render blocks(tree)}</div>

<style>
  .md { display: grid; gap: 0.75rem; line-height: 1.6; font-size: 1.04rem; min-width: 0; }
  .md :global(:is(ul, ol)) { padding-left: 1.4rem; display: grid; gap: 0.3rem; }
  .md :global(li) { display: grid; gap: 0.3rem; }
  .md :global(li::marker) { color: var(--tinta-3); font-variant-numeric: tabular-nums; }
  .md :global(li) { display: list-item; }
  .md :global(:is(h2, h3)) { font: 650 1.02rem/1.3 var(--ui); margin-top: 0.4rem; }
  .md > :global(:first-child) { margin-top: 0; }
  p { white-space: pre-line; }
  strong { font-weight: 650; }
  code { font-family: var(--mono); font-size: 0.85em; background: var(--pauta); border-radius: 3px; padding: 0.1em 0.3em; }
  pre { overflow: auto; padding: 0.75rem 0.9rem; background: var(--folha); border: 1px solid var(--pauta); border-radius: 5px; line-height: 1.45; }
  pre code { background: none; padding: 0; overflow-wrap: normal; }
  blockquote { display: grid; gap: 0.5rem; padding: 0 1.4rem; color: var(--tinta-2); }
  hr { width: 100%; border: 0; border-top: 1px solid var(--pauta); }
  a { color: inherit; text-decoration-color: var(--acafrao); text-decoration-thickness: 2px; text-underline-offset: 0.2em; }
  .rola { overflow-x: auto; }
  table { border-collapse: collapse; font: 0.93rem/1.4 var(--ui); font-variant-numeric: tabular-nums; }
  th, td { padding: 0.35rem 1.4rem 0.35rem 0; text-align: left; vertical-align: top; border-bottom: 1px solid var(--pauta); overflow-wrap: normal; }
  th { border-bottom-color: var(--borda); font-weight: 650; }
</style>
