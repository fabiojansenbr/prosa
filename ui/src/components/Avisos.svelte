<script lang="ts">
  import { app, type Toast } from '../lib/app.svelte'

  const life = (t: Toast) => (node: HTMLElement) => {
    const ms = t.bad ? 12_000 : t.undo ? 7_000 : 3_500
    let timer = 0
    const start = () => (timer = window.setTimeout(() => app.dismiss(t.id), ms))
    const stop = () => clearTimeout(timer)
    start()
    // Quem está com o cursor ou o foco no aviso ainda está decidindo.
    for (const e of ['mouseenter', 'focusin']) node.addEventListener(e, stop)
    for (const e of ['mouseleave', 'focusout']) node.addEventListener(e, () => (stop(), start()))
    return stop
  }
</script>

<div class="avisos" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="aviso" {@attach life(t)} role={t.bad ? 'alert' : undefined}>
      <p>{t.text}</p>
      {#if t.undo}<button onclick={() => app.dismiss(t.id, true)}>Desfazer</button>{/if}
      <button onclick={() => app.dismiss(t.id)} aria-label="Fechar aviso">Fechar</button>
    </div>
  {/each}
</div>

<style>
  .avisos { position: fixed; right: 1.25rem; bottom: 1.25rem; z-index: 5; display: grid; gap: 0.5rem; justify-items: end; width: min(28rem, calc(100vw - 2.5rem)); }
  .aviso { display: flex; gap: 1rem; align-items: baseline; padding: 0.65rem 0.9rem; border-radius: 6px; background: var(--tinta); color: var(--papel); }
  p { overflow-wrap: anywhere; }
  button { flex: none; padding: 0.15rem 0; border: 0; background: none; text-decoration: underline; text-underline-offset: 0.25em; }
  button:focus-visible { outline-color: var(--papel); }
</style>
