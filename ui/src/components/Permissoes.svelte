<script lang="ts">
  import { locale, t } from '../lib/texto'
  import { onMount } from 'svelte'
  import { call, type Commands } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import AcessoMac from './AcessoMac.svelte'
  import Secao from './Secao.svelte'

  let { warning = false } = $props()
  let perms = $state.raw<ReturnType<Commands['permissions']>>()
  const fields = [['microphone', t('Microfone')], ['accessibility', t('Acessibilidade')]] as const
  const list = new Intl.ListFormat(locale())
  const visible = $derived(fields.filter(([key]) => perms?.[key] != null))
  const missing = $derived(visible.filter(([key]) => !perms?.[key]).map(([, name]) => name))

  async function refresh() {
    perms = await call('permissions').catch(() => undefined)
  }
  async function authorize() {
    try {
      await call('request_permissions')
      await refresh()
    } catch (e) {
      app.fail(e)
    }
  }
  onMount(() => { void refresh() })
</script>

<svelte:window onfocus={refresh} />

{#snippet button()}
  <button class="botao" onclick={authorize}>{t('Autorizar')}</button>
{/snippet}

{#if warning && missing.length}
  <div class="linha aviso" role="alert">
    <p class="cresce">{perms?.accessibility === false
      ? t('Autorize {permissoes} para usar o atalho e colar o texto.', { permissoes: list.format(missing) })
      : t('Autorize {permissoes} para gravar sua voz.', { permissoes: list.format(missing) })}</p>
    {@render button()}
  </div>
{:else if !warning && visible.length}
  <Secao title={t('Permissões')}>
    {#each visible as [key, name] (key)}
      <p>{perms?.[key] ? t('{nome} — acesso permitido', { nome: name }) : t('{nome} — sem acesso', { nome: name })}</p>
    {/each}
    {#if missing.length}
      <AcessoMac />
      <div>{@render button()}</div>
    {/if}
  </Secao>
{/if}

<style>
  .aviso { margin-bottom: 1rem; color: var(--erro); }
</style>
