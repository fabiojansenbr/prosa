<script module lang="ts">
  import type { withTranslations } from '../lib/assistant'

  type Primary = 'translation' | 'original'
  /** O texto em destaque nas falas traduzidas. A escolha fica lembrada neste computador. */
  export const remembered = (): Primary => localStorage.getItem('assistant.primary') === 'original' ? 'original' : 'translation'
  export const remember = (primary: Primary) => localStorage.setItem('assistant.primary', primary)
  /** A até 24px do fim, a pessoa ainda acompanha a fala. */
  export const atEnd = (list: Pick<Element, 'scrollTop' | 'scrollHeight' | 'clientHeight'>) =>
    list.scrollHeight - list.scrollTop - list.clientHeight <= 24
</script>

<script lang="ts">
  import { origin } from '../lib/assistant'
  import { clock } from '../lib/format'
  import { t } from '../lib/texto'

  let { lines, partial, target, consult }: {
    lines: ReturnType<typeof withTranslations>; partial: string; target: string; consult?: (text: string) => void
  } = $props()
  let primary = $state(remembered())
  let live = $state(true)
  let list = $state<HTMLElement>()
  // A ordenação é estável: falas do mesmo instante ficam na ordem recebida.
  const ordered = $derived([...lines].sort((a, b) => a.at - b.at))
  const choices = $derived(!!target || lines.some((line) => line.translation))
  function choose(value: Primary) {
    primary = value
    remember(value)
  }
  // Depois de cada fala nova, de cada prévia e da troca de destaque, que mudam a altura da lista, e ao retomar por "Ao vivo".
  $effect(() => {
    void [ordered, partial, primary]
    if (live && list) list.scrollTop = list.scrollHeight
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
    {#each ordered as line}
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
          {#if consult && line.kind !== 'pause'}
            <button class="texto miudo" onclick={() => consult(line.text)}>{t('Consultar')}</button>
          {/if}
        </div>
      </div>
    {/each}
    {#if partial}
      <div class="fala andamento"><p class="principal">{partial}</p></div>
    {:else if !lines.length}
      <p class="fraco">{t('Ainda não há falas confirmadas.')}</p>
    {/if}
  </div>
</article>

<style>
  article { min-width: 0; background: var(--folha); border: 1px solid var(--pauta); border-radius: 14px; padding: 1rem; }
  header { display: flex; align-items: center; gap: .5rem; min-height: 1.9rem; }
  h2 { flex: 1; }
  .vivo { border: 0; border-radius: 2rem; padding: .2rem .7rem; background: var(--tinta); color: var(--papel); font-size: .8125rem; white-space: nowrap; }
  .chave { display: inline-flex; flex: none; border: 1px solid var(--pauta); border-radius: 8px; overflow: hidden; }
  .chave button { border: 0; padding: .2rem .6rem; background: none; color: var(--tinta-3); font-size: .8125rem; outline-offset: -2px; }
  .chave button[aria-pressed=true] { background: var(--marca); color: var(--sobre-marca); font-weight: 600; }
  .lista { overflow: auto; height: max(19rem, calc(100dvh - 26rem)); margin-top: .5rem; }
  .fala { display: grid; grid-template-columns: 2.75rem 1fr; column-gap: .75rem; padding: .6rem 0; border-top: 1px solid var(--pauta); }
  .fala:first-child { border-top: 0; }
  .quando { display: grid; align-content: start; gap: .1rem; min-width: 0; padding-top: .3rem; color: var(--tinta-3); font-size: .8125rem; }
  /* "Microfone" passa um pouco da coluna: o rótulo avança sobre o espaço entre as colunas e um nome longo é cortado. */
  .origem { width: calc(100% + .7rem); overflow: hidden; font-size: .65rem; line-height: 1.3; white-space: nowrap; text-overflow: ellipsis; }
  .corpo { min-width: 0; }
  .principal { font: 400 1.125rem/1.4 var(--escrita); white-space: pre-wrap; overflow-wrap: anywhere; }
  .secundario { margin-top: .2rem; color: var(--tinta-3); font-size: .8125rem; overflow-wrap: anywhere; }
  .espera, .andamento .principal { color: var(--tinta-3); }
  .andamento .principal { grid-column: 2; }
</style>
