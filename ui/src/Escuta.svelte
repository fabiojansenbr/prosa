<script lang="ts">
  import { onMount } from 'svelte'
  import { Assistant } from './lib/assistente.svelte'
  import { clock } from './lib/format'
  import { rolo } from './lib/legenda'
  import { t } from './lib/texto'

  const session = new Assistant()
  const s = $derived(session.status)
  const view = $derived(s?.phase === 'listening' && !s.discreet ? rolo(s) : undefined)
  const toggleLabel = $derived(s?.discreet ? t('Mostrar legendas') : t('Ocultar legendas'))
  function drag(event: PointerEvent) {
    if (!event.isPrimary || event.button !== 0) return
    event.preventDefault()
    void session.act({ drag: { origin: [event.clientX, event.clientY] } })
  }

  onMount(() => session.watch())
</script>

<div class="capsula">
  <button class="abrir" title={t('Abrir assistente')} onclick={() => session.act('open')}>
    <i class={{ live: s?.phase === 'listening' }} style:transform={'scale(' + (1 + Math.min(1, (s?.level ?? 0) * 6)) + ')'}></i>
    <strong>{session.label}</strong> <span class="numeros">{clock(s?.elapsed ?? 0)}</span>
  </button>
  <div class="mover" role="presentation" title={t('Arraste para mover a janela')} onpointerdown={drag}>
    <svg width="20" height="14" viewBox="0 0 20 14" fill="currentColor" aria-hidden="true">
      <circle cx="4" cy="4" r="1.6"/><circle cx="10" cy="4" r="1.6"/><circle cx="16" cy="4" r="1.6"/>
      <circle cx="4" cy="10" r="1.6"/><circle cx="10" cy="10" r="1.6"/><circle cx="16" cy="10" r="1.6"/>
    </svg>
  </div>
  {#if s?.mic && s.phase === 'listening'}
    <button class="mic" title={t('Desligar microfone')} onclick={() => session.act({ mic: { enabled: false } })}>{t('Microfone')} ×</button>
  {:else if s?.phase === 'listening'}
    <small>{t('Sem microfone')}</small>
  {/if}
  {#if s?.has_card}
    <button class="sugestao" title={t('Sugestão disponível. Clique para conferir.')} onclick={() => session.act('open')}>{t('Sugestão')}</button>
  {/if}
  {#if s && session.active}
    <button class="cc" title={toggleLabel} aria-label={toggleLabel} aria-pressed={!s.discreet} onclick={() => session.act({ discreet: { enabled: !s.discreet } })}>
      <svg width="21" height="17" viewBox="0 0 22 18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true">
        <rect x="1" y="1" width="20" height="16" rx="3"/>
        <path d="M9 7a2.5 2.5 0 1 0 0 4m8-4a2.5 2.5 0 1 0 0 4"/>
      </svg>
    </button>
    <button onclick={() => session.act(session.paused ? 'resume' : 'pause')}>{session.paused ? t('Retomar') : t('Pausar')}</button>
  {/if}
  <button class="fim" onclick={() => session.act('stop')}>{t('Encerrar')}</button>
</div>
<button class="legenda" title={t('Abrir assistente')} onclick={() => session.act('open')}>
  {#if session.failure}{session.failure}
  {:else if !view || !s}
    <span class="espera">{s?.discreet ? t('Modo discreto') : t('Abrir assistente')}</span>
  {:else}
    {const shown = $derived(view.main || (view.under ? '' : t('Aguardando fala…')))}
    <span class={['agora', { traduzido: view.translated, vazio: !view.main, longa: view.long }]} lang={view.translated ? s.target : undefined} aria-live="polite">
      {#key shown}<span>{shown}</span>{/key}
    </span>
    <span class={['original', { falha: view.failed }]}><span><span>{view.under}</span></span></span>
  {/if}
</button>

<style>
  :global(body) { background: #0e0e14; color: #f8f9f6; overflow: hidden; }
  .capsula { display: flex; align-items: center; gap: 6px; height: 46px; padding: 0 12px; }
  button { background: #262632; color: inherit; border: 0; border-radius: 2rem; padding: 5px 10px; font-size: 14px; white-space: nowrap; }
  button:hover { background: #373746; }
  .abrir { background: none; display: flex; align-items: center; gap: 10px; }
  .mover { display: grid; place-items: center; flex: 1; min-width: 26px; height: 100%; color: #9999aa; cursor: grab; touch-action: none; user-select: none; }
  .mover:hover { color: #f8f9f6; }
  .mover:active { cursor: grabbing; }
  .cc { display: grid; place-items: center; }
  .cc[aria-pressed=true] { color: #ffd777; background: #41331a; }
  small, .espera { color: #c7c7d1; }
  .capsula small { margin-right: 4px; white-space: nowrap; }
  i { width: 8px; height: 8px; background: #9797aa; border-radius: 50%; transition: transform .2s; }
  .live { background: #f4ad27; }
  .mic, .sugestao { color: #ffd777; }
  .fim { color: #ffb2a7; }
  .legenda { display: flex; flex-direction: column; gap: 4px; width: 100%; height: 118px; justify-content: center; border-radius: 0; background: #181821; font-size: 17px; line-height: 21px; padding: 6px 15px; text-align: left; white-space: normal; }
  /* Palco fixo: as duas faixas têm sempre o mesmo lugar e o mesmo tamanho. Só o texto troca. */
  .agora { flex: none; width: 100%; height: 78px; overflow: hidden; color: #f8f9f6; font-size: 20px; font-weight: 400; line-height: 26px; }
  .agora > span { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; overflow-wrap: anywhere; animation: entra 180ms ease-out; }
  .agora.longa { font-size: 16px; line-height: 19.5px; }
  .agora.longa > span { -webkit-line-clamp: 4; line-clamp: 4; }
  .agora.traduzido { color: #ffdf94; font-weight: 600; }
  .agora.vazio { color: #c7c7d1; }
  @keyframes entra { from { opacity: 0; } }
  /* Uma linha só. Curta, fica à esquerda; longa, mostra o fim: a caixa de dentro cresce até a largura da faixa e corta o começo. */
  .original { flex: none; display: flex; width: 100%; height: 17px; overflow: hidden; white-space: nowrap; font-size: 13px; line-height: 17px; color: #a9a9b8; }
  .original > span { display: flex; justify-content: flex-end; min-width: 0; max-width: 100%; overflow: hidden; }
  .original > span > span { flex: none; }
  .original.falha { color: #ffb2a7; }
  @media (prefers-reduced-motion: reduce) {
    .agora > span { animation: none; }
  }
  @media (max-width: 640px) {
    .capsula { gap: 3px; padding: 0 4px; }
    .capsula small, .numeros { display: none; }
    button { padding: 5px 6px; font-size: 13px; }
  }
</style>
