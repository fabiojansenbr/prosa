<script lang="ts">
  import { onMount } from 'svelte'
  import { Assistant } from './lib/assistente.svelte'
  import { clock } from './lib/format'
  import { t } from './lib/texto'

  const session = new Assistant()
  const s = $derived(session.status)
  const captions = $derived(s?.phase === 'listening' && !s.discreet)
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
  {:else if !captions || !s}
    <span class="espera">{s?.discreet ? t('Modo discreto') : t('Abrir assistente')}</span>
  {:else}
    <span class="fala" aria-live="polite">
      <span>{s.caption}{#if s.partial} <span class="parcial">{s.partial}</span>{:else if !s.caption}{t('Aguardando fala…')}{/if}</span>
    </span>
    {#if s.translation_error}
      <small class="fim">{t('Tradução indisponível')}</small>
    {:else if s.target}
      <span class="traducao" lang={s.target}>
        <small>{s.target}{s.translation ? ' · ' + clock(s.translation.at) : ''}</small>
        <span class="fala"><span>{s.translation?.text || (s.translating ? t('Traduzindo…') : t('Aguardando fala…'))}</span></span>
      </span>
    {/if}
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
  small, .parcial, .espera { color: #c7c7d1; }
  .capsula small { margin-right: 4px; white-space: nowrap; }
  i { width: 8px; height: 8px; background: #9797aa; border-radius: 50%; transition: transform .2s; }
  .live { background: #f4ad27; }
  .mic, .sugestao { color: #ffd777; }
  .fim { color: #ffb2a7; }
  .legenda { display: flex; flex-direction: column; gap: 4px; width: 100%; height: 100px; justify-content: center; border-radius: 0; background: #181821; font-size: 17px; line-height: 21px; padding: 6px 15px; text-align: left; white-space: normal; }
  .fala { min-height: 0; display: flex; flex-direction: column; justify-content: flex-end; overflow: hidden; overflow-wrap: anywhere; }
  .fala > span { flex: none; }
  .traducao { display: flex; align-items: center; gap: 10px; flex: none; height: 42px; color: #ffdf94; font-weight: 600; }
  .traducao small { white-space: nowrap; font-size: 12px; }
  .traducao .fala { max-height: 42px; }
  @media (max-width: 640px) {
    .capsula { gap: 3px; padding: 0 4px; }
    .capsula small, .numeros { display: none; }
    button { padding: 5px 6px; font-size: 13px; }
  }
</style>
