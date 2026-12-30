<script lang="ts">
  import { autoOutput, outputLabel, type Device } from '../lib/assistant'
  import { t } from '../lib/texto'

  let { devices, supportsApps, byApp, selection = $bindable(), loaded, changeMode, refresh }: {
    devices: Device[]
    supportsApps: boolean
    byApp: boolean
    selection: string
    loaded: boolean
    changeMode: (enabled: boolean) => void
    refresh: () => void
  } = $props()

  const detected = $derived(autoOutput(devices))
  const missing = $derived(selection && !devices.some(d => d.id === selection))
</script>

{#if supportsApps}
  <label class="linha">
    <input type="checkbox" checked={byApp} onchange={e => changeMode(e.currentTarget.checked)} />
    {t('Ouvir apenas um aplicativo')}
  </label>
{:else if loaded && !devices.some(d => d.id === 'test')}
  <small>{t('No Linux e no Windows, o Prosa captura toda a saída escolhida. A seleção por aplicativo está disponível no macOS 13 ou posterior.')}</small>
{/if}
<div class="linha">
  <label for="output">{byApp ? t('Aplicativo') : t('Saída de áudio')}</label>
  <select id="output" bind:value={selection} disabled={!devices.length} class="cresce" aria-describedby="source-scope">
    {#if byApp}
      <option value="">{t('Escolha um aplicativo')}</option>
    {:else}
      <option value="">{t('Automático')} · {detected ? outputLabel(detected) : t('Escolha uma saída')}</option>
    {/if}
    {#if missing}<option value={selection} disabled>{byApp ? t('Aplicativo indisponível') : t('Saída desconectada')}</option>{/if}
    {#each devices as d (d.id)}
      <option value={d.id} title={d.name}>{byApp ? d.name : outputLabel(d)}{d.active ? ' · ' + t('Em uso') : d.preferred ? ' · ' + t('Padrão do sistema') : ''}</option>
    {/each}
  </select>
  <button class="texto" onclick={refresh}>{t('Atualizar')}</button>
</div>
{#if loaded && !devices.length}
  <p role="alert">{byApp ? t('Abra o aplicativo e atualize a lista.') : t('Nenhuma saída compatível encontrada.')}</p>
{:else if byApp && missing}
  <small role="status">{t('O aplicativo foi fechado. Selecione novamente para iniciar.')}</small>
{:else if !byApp && (missing || (!selection && !detected)) && loaded}
  <small>{t('Selecione a saída que você está ouvindo.')}</small>
{/if}
<p class="fraco" id="source-scope">
  {byApp
    ? t('O macOS pode pedir permissão de captura. A escuta inclui todas as abas e janelas do aplicativo. Avise os participantes e obtenha autorização antes de iniciar.')
    : t('Outros aplicativos e notificações também podem ser ouvidos. Avise os participantes e obtenha autorização antes de iniciar.')}
</p>

<style>
  select { min-width: 0; }
  small { color: var(--tinta-3); }
</style>
