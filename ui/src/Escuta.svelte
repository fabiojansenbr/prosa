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
  {#if session.active}
    <button onclick={() => session.act(session.paused ? 'resume' : 'pause')}>{session.paused ? t('Retomar') : t('Pausar')}</button>
  {/if}
  <button class="fim" onclick={() => session.act('stop')}>{t('Encerrar')}</button>
</div>

<style>
  .capsula { display: flex; align-items: center; gap: .5rem; background: #0e0e14; color: #f8f9f6; height: 100vh; padding: 0 .8rem; }
  button { background: #262632; border: 0; border-radius: 2rem; padding: .35rem .7rem; font-size: .93rem; }
  button:hover { background: #373746; }
  .abrir { background: none; display: flex; align-items: center; gap: .7rem; flex: 1; }
  small { color: #c7c7d1; }
  i { width: 9px; height: 9px; background: #9797aa; border-radius: 50%; transition: transform .2s; }
  .live { background: #f4ad27; }
  .fim { color: #ffb2a7; }
</style>
