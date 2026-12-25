<script lang="ts">
  import { onMount } from 'svelte'
  import Markdown from './components/Markdown.svelte'
  import { call, hideWindow, on, type Card } from './lib/api'
  import { errorText } from './lib/format'
  import { asText } from './lib/markdown'
  import { setTheme } from './lib/tema.svelte'

  let card = $state.raw<Card | null>()
  let whole = $state(false)
  let said = $state('')
  let bad = $state(false)
  let page = $state<HTMLElement>()
  let copyButton = $state<HTMLButtonElement>()
  let focused = $state(document.hasFocus())
  let timer = 0
  const long = $derived((card?.source.length ?? 0) > 180)

  function show(next: Card | null | undefined) {
    card = next ?? null
    whole = false
    said = ''
    page?.scrollTo(0, 0)
    void call('get_config').then((c) => setTheme(c.theme)).catch(() => {})
  }
  async function attempt(run: () => Promise<unknown>, ok: string) {
    clearTimeout(timer)
    try {
      await run()
      ;[said, bad] = [ok, false]
    } catch (e) {
      ;[said, bad] = [errorText(e), true]
    }
    if (!bad) timer = window.setTimeout(() => (said = ''), 2500)
  }
  const copy = () => card && attempt(() => call('copy', { text: card!.markdown ? asText(card!.body) : card!.body }), 'Copiado')
  const open = (url: string) =>
    attempt(async () => {
      try {
        await call('open_url', { url })
      } catch {
        await call('copy', { text: url })
      }
    }, 'Link aberto ou copiado')
  const close = () => void hideWindow().catch(() => {})

  onMount(() => {
    call('get_status').then((s) => card === undefined && show(s.card)).catch(() => (card ??= null))
    return on('card', show)
  })
  $effect(() => {
    if (card) copyButton?.focus({ preventScroll: true })
  })
</script>

<svelte:window onfocus={() => (focused = true)} onblur={() => (focused = false)} onkeydown={(e) => e.key === 'Escape' && close()} />

<div class="cartao">
  <div class="rolagem" bind:this={page}>
    {#if card}
      <header>
        <h1 class="escrita">{card.title || 'Resposta'}</h1>
        {#if card.source}
          <div class="fonte miudo">
            <p class={['medio', { curta: !whole && long }]}><span class="fraco">Sobre o trecho</span> “{card.source.trim()}”</p>
            {#if long}<button class="texto miudo" aria-expanded={whole} onclick={() => (whole = !whole)}>{whole ? 'Encolher trecho' : 'Ver trecho inteiro'}</button>{/if}
          </div>
        {/if}
      </header>
      {#if card.body.trim() && card.markdown}<Markdown text={card.body} onlink={open} />
      {:else if card.body.trim()}<p class="escrita cru">{card.body}</p>
      {:else}<p class="medio">A resposta veio vazia. Tente perguntar de outro jeito.</p>{/if}
    {:else if card === null}
      <p class="medio">Nenhuma resposta por aqui. Use o atalho de perguntar.</p>
    {/if}
  </div>
  <footer>
    <span class={['miudo', { erro: bad }]} role="status">{said}</span>
    <button class="botao" onclick={close}>Fechar {#if focused}<small class="fraco">Esc</small>{/if}</button>
    {#if card?.body.trim()}<button class="botao cheio" bind:this={copyButton} onclick={copy}>Copiar</button>{/if}
  </footer>
</div>

<style>
  .cartao { display: grid; grid-template-rows: minmax(0, 1fr) auto; height: 100vh; border: 1px solid var(--borda); }
  .rolagem { overflow: auto; padding: 1.4rem 1.5rem; }
  header { display: grid; gap: 0.7rem; padding-bottom: 1.1rem; margin-bottom: 1.1rem; border-bottom: 1px solid var(--pauta); }
  h1 { font-size: 1.22rem; font-weight: 600; line-height: 1.35; letter-spacing: -0.005em; }
  .fonte { display: grid; gap: 0.2rem; justify-items: start; }
  .cru { font-size: 1.04rem; line-height: 1.6; white-space: pre-wrap; }
  .fonte p { overflow-wrap: anywhere; }
  .curta { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
  footer { display: flex; align-items: center; gap: 0.6rem; padding: 0.7rem 1.5rem; border-top: 1px solid var(--pauta); }
  footer span { flex: 1; min-width: 0; }
</style>
