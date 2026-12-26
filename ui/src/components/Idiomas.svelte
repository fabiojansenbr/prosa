<script lang="ts">
  import { t } from '../lib/texto'
  import { findLangs, langName } from '../lib/langs'

  let { value = $bindable(), label, ordered = false, min = 0 }: {
    value: string[]
    label: string
    /** A ordem importa: mostra posição, arraste e botões de mover. */
    ordered?: boolean
    min?: number
  } = $props()
  const id = $props.id()

  let query = $state('')
  let open = $state(false)
  let cursor = $state(0)
  let dragging = $state('')
  let said = $state('')
  let list = $state<HTMLOListElement>()
  const found = $derived(findLangs(query, value))

  function add(code: string) {
    value = [...value, code]
    query = ''
    cursor = 0
    said = t('{idioma} na lista', { idioma: langName(code) })
  }
  function move(code: string, to: number) {
    if (to < 0 || to >= value.length) return
    const rest = value.filter((c) => c !== code)
    value = [...rest.slice(0, to), code, ...rest.slice(to)]
    said = t('{idioma}, posição {pos} de {total}', { idioma: langName(code), pos: to + 1, total: value.length })
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      if (open) cursor = (cursor + (e.key === 'ArrowDown' ? 1 : -1) + found.length) % Math.max(1, found.length)
      open = true
    } else if (e.key === 'Enter' && open && found[cursor]) {
      e.preventDefault()
      add(found[cursor].code)
    } else if (e.key === 'Escape' && open) {
      e.stopPropagation()
      open = false
    }
  }
  // Eventos de ponteiro em vez de arrastar do HTML, que o WebView do Windows intercepta.
  function drag(e: PointerEvent) {
    if (!dragging || !list) return
    const rows = [...list.children].map((r) => r.getBoundingClientRect())
    const to = rows.findIndex((r) => e.clientY < r.bottom)
    move(dragging, to < 0 ? rows.length - 1 : to)
  }
  $effect(() => {
    if (open) document.getElementById(`${id}-${cursor}`)?.scrollIntoView({ block: 'nearest' })
  })
</script>

<div class="pilha">
  {#if value.length}
    <ol bind:this={list} class={{ ordenada: ordered }} aria-label={label}>
      {#each value as code, i (code)}
        <li class={{ puxando: dragging === code }}>
          {#if ordered}
            <button class="icone pega" tabindex="-1" aria-hidden="true"
              onpointerdown={(e) => { dragging = code; e.currentTarget.setPointerCapture(e.pointerId) }}
              onpointermove={drag} onpointerup={() => (dragging = '')} onpointercancel={() => (dragging = '')}>
              <svg width="10" height="14" viewBox="0 0 10 14" fill="currentColor"><path d="M1 1h2v2H1zM7 1h2v2H7zM1 6h2v2H1zM7 6h2v2H7zM1 11h2v2H1zM7 11h2v2H7z" /></svg>
            </button>
          {/if}
          <span class="nome">{langName(code)}{#if ordered && i === 0}<small class="fraco">&ensp;{t('padrão')}</small>{/if}</span>
          {#if ordered}
            <button class="icone" disabled={i === 0} aria-label={t('Subir {nome}', { nome: langName(code) })} onclick={() => move(code, i - 1)}>↑</button>
            <button class="icone" disabled={i === value.length - 1} aria-label={t('Descer {nome}', { nome: langName(code) })} onclick={() => move(code, i + 1)}>↓</button>
          {/if}
          <button class="texto miudo" disabled={value.length <= min} aria-label={t('Tirar {nome}', { nome: langName(code) })} onclick={() => (value = value.filter((c) => c !== code))}>{t('Tirar')}</button>
        </li>
      {/each}
    </ol>
  {/if}
  <div class="busca">
    <input role="combobox" aria-label={t('Adicionar em {nome}', { nome: label })} aria-expanded={open} aria-controls="{id}-lista" aria-autocomplete="list"
      aria-activedescendant={open && found.length ? `${id}-${cursor}` : undefined} placeholder={t('Adicionar idioma')}
      bind:value={query} onkeydown={key} onclick={() => (open = true)} onblur={() => (open = false)}
      oninput={() => { open = true; cursor = 0 }} />
    <ul id="{id}-lista" role="listbox" aria-label={t('Idiomas')} hidden={!open}>
      {#each open ? found : [] as l, i (l.code)}
        <li id="{id}-{i}" role="option" aria-selected={i === cursor} onpointerdown={(e) => { e.preventDefault(); add(l.code) }}>{l.name}</li>
      {:else}
        <li class="fraco">{t('Nenhum idioma com esse nome')}</li>
      {/each}
    </ul>
  </div>
  <span class="so-leitor" aria-live="polite">{said}</span>
</div>

<style>
  ol { list-style: none; display: flex; flex-wrap: wrap; gap: 0.2rem 1.4rem; }
  ol li { display: flex; align-items: center; gap: 0.5rem; }
  .ordenada { display: grid; max-width: 26rem; gap: 0; }
  .ordenada li { padding: 0.15rem 0; border-bottom: 1px solid var(--pauta); }
  .ordenada .nome { flex: 1; }
  .puxando { background: var(--marca); color: var(--sobre-marca); }
  .puxando * { color: inherit; }
  .pega { cursor: grab; touch-action: none; }
  .busca { position: relative; width: min(18rem, 100%); }
  .busca input { width: 100%; }
  ul { position: absolute; z-index: 3; top: calc(100% + 4px); left: 0; right: 0; max-height: 15rem; overflow: auto; list-style: none; padding: 0.25rem; background: var(--folha); border: 1px solid var(--borda); border-radius: 5px; }
  ul li { padding: 0.3rem 0.5rem; border-radius: 3px; cursor: pointer; }
  ul li[aria-selected='true'], ul li[role]:hover { background: var(--marca); color: var(--sobre-marca); }
</style>
