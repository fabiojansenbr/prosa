<script module lang="ts">
  import type { withTranslations } from '../lib/assistant'
  import type { Primary } from '../lib/legenda'

  /** O texto em destaque nas falas traduzidas. A escolha fica lembrada neste computador. */
  export const remembered = (): Primary => localStorage.getItem('assistant.primary') === 'original' ? 'original' : 'translation'
  export const remember = (primary: Primary) => localStorage.setItem('assistant.primary', primary)
  /** A até 24px do fim, a pessoa ainda acompanha a fala. */
  export const atEnd = (list: Pick<Element, 'scrollTop' | 'scrollHeight' | 'clientHeight'>) =>
    list.scrollHeight - list.scrollTop - list.clientHeight <= 24
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { origin } from '../lib/assistant'
  import { clock } from '../lib/format'
  import { palco } from '../lib/legenda'
  import { t } from '../lib/texto'

  let { lines, partial, target, listening, consult }: {
    lines: ReturnType<typeof withTranslations>; partial: string; target: string; listening: boolean; consult?: (text: string) => void
  } = $props()
  let primary = $state(remembered())
  let live = $state(true)
  let list = $state<HTMLElement>()
  let rail = $state<HTMLElement>()
  let phrase = $state<HTMLElement>()
  let width = $state(0)
  let long = $state(false)
  const view = $derived(palco(lines, partial, target, primary))
  const choices = $derived(!!target || lines.some((line) => line.translation))
  const translated = $derived(primary === 'translation' ? view.now?.translation : undefined)
  const shown = $derived(translated?.text ?? view.now?.text ?? '')
  function choose(value: Primary) {
    primary = value
    remember(value)
  }
  // Quem está no fim acompanha: a fala que entra no histórico leva a lista ao fim na hora, e o conteúdo desliza até o lugar.
  // Também vale para a troca de destaque, que muda a altura das falas, e para a retomada por "Ao vivo".
  let count = -1
  let height = 0
  $effect(() => {
    const entered = view.history.length
    void primary
    if (!list || !rail) return
    const grown = rail.offsetHeight - height
    if (live) {
      list.scrollTop = list.scrollHeight
      if (count >= 0 && entered > count && grown > 0 && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
        rail.animate([{ transform: `translateY(${grown}px)` }, { transform: 'none' }], { duration: 350, easing: 'ease-out' })
      }
    }
    count = entered
    height += grown
  })
  // A frase que passa de três linhas diminui a letra uma vez. A medida é refeita a cada frase e a cada largura.
  $effect(() => {
    void [shown, width]
    long = false
    void tick().then(() => { if (phrase) long = phrase.scrollHeight > phrase.clientHeight + 1 })
  })
</script>

<article>
  <header>
    <h2>{t('Transcrição')}</h2>
    {#if !live}<button class="vivo" onclick={() => live = true}>{t('Ao vivo')} ↓</button>{/if}
    {#if choices}
      <div class="chave">
        <button aria-pressed={primary === 'translation'} onclick={() => choose('translation')}>{t('Tradução')}</button>
        <button aria-pressed={primary === 'original'} onclick={() => choose('original')}>{t('Original')}</button>
      </div>
    {/if}
  </header>
  <div class="lista" bind:this={list} onscroll={() => { if (list) live = atEnd(list) }}>
    <div class="trilho">
      <div class="falas" bind:this={rail}>
        {#each view.history as line}
          {const translation = $derived(line.translation)}
          <div class="fala">
            <div class="quando">
              <span class="hora numeros">{clock(line.at)}</span>
              {#if line.speaker || line.kind !== 'system'}<span class="origem" title={origin(line)}>{origin(line)}</span>{/if}
            </div>
            <div class="corpo">
              {#if translation && primary === 'translation'}
                <p class="principal" lang={translation.lang}>{translation.text}</p>
                <p class="secundario">{line.text}</p>
              {:else}
                <p class={['principal', { espera: !translation && !!target && primary === 'translation' && line.kind !== 'pause' }]}>{line.text}</p>
                {#if translation}<p class="secundario" lang={translation.lang}>{translation.text}</p>{/if}
              {/if}
            </div>
            {#if consult && line.kind !== 'pause'}
              <button class="texto miudo consultar" onclick={() => consult(line.text)}>{t('Consultar')}</button>
            {/if}
          </div>
        {/each}
        {#if !lines.length && !partial}<p class="fraco">{t('Ainda não há falas confirmadas.')}</p>{/if}
      </div>
    </div>
  </div>
  <section class="palco">
    <div class="topo">
      <strong class="titulo">{t('Agora')}</strong>
      <span class="status" style:visibility={view.pending ? undefined : 'hidden'}>{t('Traduzindo…')}</span>
      {#if consult && view.now}
        <button class="texto miudo" onclick={() => view.now && consult(view.now.text)}>{t('Consultar')}</button>
      {/if}
    </div>
    <p class={['frase', { espera: !!view.now && !translated && !!target && primary === 'translation', longa: long }]} lang={translated?.lang} bind:clientWidth={width}>
      {#key shown}<span bind:this={phrase}>{shown}</span>{/key}
    </p>
    <div class="ouvindo">
      <span class="rotulo" style:visibility={listening ? undefined : 'hidden'}>{t('Ouvindo')}</span>
      <p class="cauda"><span><span>{view.heard}</span></span></p>
    </div>
  </section>
</article>

<style>
  article { min-width: 0; background: var(--folha); border: 1px solid var(--pauta); border-radius: 14px; padding: 1rem; }
  header { display: flex; align-items: center; gap: .5rem; min-height: 1.9rem; }
  h2 { flex: 1; }
  .vivo { border: 0; border-radius: 2rem; padding: .2rem .7rem; background: var(--tinta); color: var(--papel); font-size: .8125rem; white-space: nowrap; }
  .chave { display: inline-flex; flex: none; border: 1px solid var(--pauta); border-radius: 8px; overflow: hidden; }
  .chave button { border: 0; padding: .2rem .6rem; background: none; color: var(--tinta-3); font-size: .8125rem; outline-offset: -2px; }
  .chave button[aria-pressed=true] { background: var(--marca); color: var(--sobre-marca); font-weight: 600; }
  .lista { display: flex; flex-direction: column; overflow: auto; height: max(8rem, calc(100dvh - 37rem)); margin-top: .5rem; }
  /* Poucas falas ficam encostadas no palco. O trilho corta o deslize, para a rolagem não mudar de tamanho enquanto ele dura. */
  .trilho { flex: none; margin-top: auto; overflow: hidden; }
  .fala { position: relative; display: grid; grid-template-columns: 2.75rem 1fr; column-gap: .75rem; padding: .6rem 0; border-top: 1px solid var(--pauta); }
  .fala:first-child { border-top: 0; }
  .quando { display: grid; align-content: start; gap: .1rem; min-width: 0; padding-top: .3rem; color: var(--tinta-3); font-size: .8125rem; }
  /* "Microfone" passa um pouco da coluna: o rótulo avança sobre o espaço entre as colunas e um nome longo é cortado. */
  .origem { width: calc(100% + .7rem); overflow: hidden; font-size: .65rem; line-height: 1.3; white-space: nowrap; text-overflow: ellipsis; }
  .corpo { min-width: 0; }
  .principal { font: 400 1.125rem/1.4 var(--escrita); white-space: pre-wrap; overflow-wrap: anywhere; }
  .secundario { margin-top: .2rem; color: var(--tinta-3); font-size: .8125rem; overflow-wrap: anywhere; }
  .espera { color: var(--tinta-3); }
  /* Por cima do texto, no canto da fala: aparece com o ponteiro na fala ou com o foco do teclado. */
  .consultar { position: absolute; top: .5rem; right: 0; padding: .1rem .45rem; border-radius: 4px; background: var(--folha); opacity: 0; }
  .fala:hover .consultar, .consultar:focus-visible { opacity: 1; }
  /* Palco fixo: cada parte tem altura própria, e só o texto troca. */
  .palco { border-top: 2px solid var(--tinta); padding-top: .4rem; }
  .topo { display: flex; align-items: center; gap: .6rem; height: 1.75rem; }
  .titulo, .rotulo { font-size: .75rem; font-weight: 700; letter-spacing: .06em; text-transform: uppercase; }
  .status { flex: 1; min-width: 0; color: var(--tinta-3); font-size: .8125rem; white-space: nowrap; }
  .frase { height: 5.625rem; overflow: hidden; font: 400 1.375rem/1.875rem var(--escrita); }
  .frase > span { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; overflow-wrap: anywhere; animation: entra 180ms ease-out; }
  .frase.longa { font-size: 1.125rem; line-height: 1.40625rem; }
  .frase.longa > span { -webkit-line-clamp: 4; line-clamp: 4; }
  @keyframes entra { from { opacity: 0; } }
  .ouvindo { display: grid; grid-template-columns: auto minmax(0, 1fr); column-gap: .75rem; margin-top: .5rem; }
  .rotulo { color: var(--tinta-3); line-height: 1.125rem; }
  /* Duas linhas. Texto curto fica em cima; o longo mostra o fim: a caixa de dentro cresce até a altura da cauda e corta o começo. */
  .cauda { display: flex; align-items: flex-start; height: 2.25rem; overflow: hidden; color: var(--tinta-3); font-size: .8125rem; line-height: 1.125rem; }
  .cauda > span { display: flex; flex-direction: column; justify-content: flex-end; flex: 1; min-width: 0; max-height: 100%; overflow: hidden; }
  .cauda > span > span { flex: none; overflow-wrap: anywhere; }
  @media (prefers-reduced-motion: reduce) {
    .frase > span { animation: none; }
  }
</style>
