<script lang="ts">
  import { onMount } from 'svelte'
  import { Assistant } from './lib/assistente.svelte'
  import { clock } from './lib/format'
  import { t } from './lib/texto'
  const session = new Assistant()
  const s = $derived(session.status)
  onMount(() => session.watch())
</script>

<div class="capsula">
  <button class="abrir" title={t('Assistente')} onclick={() => session.act('open')}>
    <i class={{ live: s?.phase === 'listening' }} style:transform={'scale(' + (1 + Math.min(1, (s?.level ?? 0) * 6)) + ')'}></i>
    <strong>{session.label}</strong> <span class="numeros">{clock(s?.elapsed ?? 0)}</span>
    <small>{t('Sistema')}</small>
  </button>
  {#if s?.mic && s.phase === 'listening'}
    <button class="mic" title={t('Desligar microfone')} onclick={() => session.act({ mic: { enabled: false } })}>{t('Microfone')} ×</button>
  {:else if s?.phase === 'listening'}
    <small>{t('Sem microfone')}</small>
  {/if}
  {#if session.active}
    <button onclick={() => session.act(session.paused ? 'resume' : 'pause')}>{session.paused ? t('Retomar') : t('Pausar')}</button>
  {/if}
  <button class="fim" onclick={() => session.act('stop')}>{t('Encerrar')}</button>
</div>
<button class="legenda" onclick={() => session.act('open')}>
  {#if session.failure}{session.failure}
  {:else if s?.suggestion}{s.suggestion}
  {:else if s?.has_card}{t('Sugestão disponível. Clique para conferir.')}
  {:else if !s?.discreet && s?.partial}{s.partial}
  {:else}{t('Abrir assistente')}{/if}
</button>

<style>
  :global(body) { background: #0e0e14; overflow: hidden; }
  .legenda { width: 100%; border-radius: 0; background: #181821; color: #f8f9f6; font-size: 13px; line-height: 18px; height: 44px; padding: 4px 16px; overflow: hidden; overflow-wrap: anywhere; text-align: left; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  .mic { color: #ffd777; }
  .capsula { display: flex; align-items: center; gap: .5rem; background: #0e0e14; color: #f8f9f6; height: 50px; padding: 0 .8rem; }
  button { background: #262632; border: 0; border-radius: 2rem; padding: .35rem .7rem; font-size: .93rem; }
  button:hover { background: #373746; }
  .abrir { background: none; display: flex; align-items: center; gap: .7rem; flex: 1; }
  small { color: #c7c7d1; }
  i { width: 9px; height: 9px; background: #9797aa; border-radius: 50%; transition: transform .2s; }
  .live { background: #f4ad27; }
  .fim { color: #ffb2a7; }
</style>
