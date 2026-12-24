<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, hint = '', children }: { title: string; hint?: string; children: Snippet } = $props()
  const id = $props.id()
</script>

<section aria-labelledby={id}>
  <header>
    <h2 {id}>{title}</h2>
    {#if hint}<p class="miudo fraco">{hint}</p>{/if}
  </header>
  <div class="pilha">{@render children()}</div>
</section>

<style>
  section { display: grid; grid-template-columns: minmax(0, 11.5rem) minmax(0, 1fr); gap: 0.75rem 2rem; padding: 1.35rem 0; border-top: 1px solid var(--pauta); }
  header p { margin-top: 0.3rem; }
  @container pagina (max-width: 40rem) {
    section { grid-template-columns: minmax(0, 1fr); }
  }
</style>
