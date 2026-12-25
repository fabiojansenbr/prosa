<script lang="ts">
  import { onMount } from 'svelte'
  import { call, type Commands } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import Secao from './Secao.svelte'

  let { warning = false } = $props()
  let perms = $state.raw<ReturnType<Commands['permissions']>>()
  const fields = [['microphone', 'Microfone'], ['accessibility', 'Acessibilidade']] as const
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
  <button class="botao" onclick={authorize}>Autorizar</button>
{/snippet}

{#if warning && missing.length}
  <div class="linha aviso" role="alert">
    <p class="cresce">Autorize {missing.join(' e ')} para {perms?.accessibility === false ? 'usar o atalho e colar o texto' : 'gravar sua voz'}.</p>
    {@render button()}
  </div>
{:else if !warning && visible.length}
  <Secao title="Permissões">
    {#each visible as [key, name] (key)}
      <p>{name} — {perms?.[key] ? 'acesso permitido' : 'sem acesso'}</p>
    {/each}
    {#if missing.length}<div>{@render button()}</div>{/if}
  </Secao>
{/if}

<style>
  .aviso { margin-bottom: 1rem; color: var(--erro); }
</style>
