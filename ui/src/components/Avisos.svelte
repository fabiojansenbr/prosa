<script lang="ts">
  import { t } from '../lib/texto'
  import { app, type Toast } from '../lib/app.svelte'

  const life = (toast: Toast) => (node: HTMLElement) => {
    const ms = toast.bad ? 12_000 : toast.undo ? 7_000 : 3_500
    let timer = 0
    const start = () => (timer = window.setTimeout(() => app.dismiss(toast.id), ms))
    const stop = () => clearTimeout(timer)
    start()
    // Quem está com o cursor ou o foco no aviso ainda está decidindo.
    for (const e of ['mouseenter', 'focusin']) node.addEventListener(e, stop)
    for (const e of ['mouseleave', 'focusout']) node.addEventListener(e, () => (stop(), start()))
    return stop
  }
</script>

<div class="avisos" aria-live="polite">
  {#each app.toasts as toast (toast.id)}
    <div class="aviso" {@attach life(toast)} role={toast.bad ? 'alert' : undefined}>
      <p>{toast.text}</p>
      {#if toast.undo}<button onclick={() => app.dismiss(toast.id, true)}>{t('Desfazer')}</button>{/if}
      <button onclick={() => app.dismiss(toast.id)} aria-label={t('Fechar aviso')}>{t('Fechar')}</button>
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
