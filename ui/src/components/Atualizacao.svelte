<script lang="ts">
  import { onMount } from 'svelte'
  import { t } from '../lib/texto'
  import type { Config } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { atualiza } from '../lib/atualiza.svelte'
  import { hour } from '../lib/format'
  import Escolha from './Escolha.svelte'
  import Secao from './Secao.svelte'

  /** `banner`: só o aviso de que há versão nova, para o Início. */
  let { mode = $bindable(), banner = false, os = '' }: { mode: Config['updates']; banner?: boolean; os?: string } = $props()
  const s = $derived(atualiza.status)
  const version = $derived(mode === 'never' && banner ? null : s?.version)
  const percent = $derived(s?.total ? Math.floor((100 * s.done) / s.total) : 0)
  const shown = $derived(mode === 'auto' && !s?.auto ? 'notify' : mode)
  onMount(() => atualiza.listen())
</script>

{#snippet news()}
  {#if s?.phase === 'downloading'}
    <p class="cresce">{t('Baixando a versão {versao}: {n}%', { versao: s.version ?? '', n: percent })}</p>
    <progress max="100" value={percent} aria-label={t('Baixando a versão {versao}: {n}%', { versao: s.version ?? '', n: percent })}></progress>
  {:else if s?.phase === 'installing'}
    <p class="cresce" role="status">{s.way === 'package' ? t('Instalando. Digite a senha na janela do sistema; o Prosa fecha e abre de novo.') : t('Instalando. O Prosa fecha e abre de novo.')}</p>
  {:else}
    <p class="cresce"><strong>{t('O Prosa {versao} já saiu.', { versao: version ?? '' })}</strong></p>
    <button class="texto" onclick={atualiza.notes}>{t('O que mudou')}</button>
    <button class="botao" onclick={() => atualiza.install()} disabled={atualiza.busy}>{s?.way === 'manual' ? t('Baixar') : t('Atualizar')}</button>
  {/if}
{/snippet}

{#snippet command()}
  {#if s?.command && !atualiza.busy}
    <p class="miudo medio">{t('Se preferir, atualize pelo terminal e abra o Prosa de novo:')}</p>
    <div class="linha comando">
      <code class="cresce">{s.command}</code>
      <button class="texto" onclick={() => app.copy(s.command ?? '')}>{t('Copiar')}</button>
    </div>
  {/if}
{/snippet}

{#if banner}
  {#if version}
    <div class="nova">
      <div class="linha">{@render news()}</div>
      {@render command()}
    </div>
  {/if}
{:else}
  <Secao title={t('Atualizações')} hint={t('Uma vez por dia, o Prosa pergunta ao GitHub se há versão nova. Nada seu vai no pedido.')}>
    <Escolha bind:value={() => shown, (v) => (mode = v)} label={t('Atualizações')}
      options={[...(s?.auto ? [['auto', t('Instalar sozinho')] as ['auto', string]] : []), ['notify', t('Avisar')], ['never', t('Não procurar')]]} />
    {#if s?.auto && shown === 'auto'}<p class="miudo fraco">{t('Instala quando a janela está fechada e você não dita há dez minutos.')}</p>{/if}
    {#if version}
      <div class="linha">{@render news()}</div>
      {@render command()}
      {#if os === 'macos' && s?.way === 'app'}<p class="miudo medio">{t('Depois de atualizar, o macOS pode pedir de novo as permissões de Microfone e Acessibilidade.')}</p>{/if}
    {:else}
      <div class="linha">
        <button class="botao" onclick={() => atualiza.check()} disabled={atualiza.busy}>{s?.phase === 'checking' ? t('Procurando…') : t('Procurar agora')}</button>
        {#if s?.checked_at && !atualiza.busy}<span class="miudo medio" role="status">{t('Você já usa a versão mais nova. Conferido às {hora}.', { hora: hour(s.checked_at) })}</span>{/if}
      </div>
    {/if}
  </Secao>
{/if}

<style>
  .nova { display: grid; gap: 0.5rem; margin-bottom: 1.5rem; padding: 0.6rem 0.9rem; border: 1px solid var(--borda); border-radius: 5px; }
  .comando code { overflow-wrap: anywhere; user-select: all; }
  progress { width: 8rem; accent-color: var(--acafrao); }
</style>
