<script lang="ts">
  import { t } from '../lib/texto'
  import { call } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/format'

  const linux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent)
  let busy = $state(false)
  let result = $state<{ ok: boolean; text: string } | null>(null)

  const keys = $derived(JSON.stringify(app.config?.shortcuts))
  let applied: string | undefined
  $effect(() => {
    const changed = applied !== undefined && keys !== applied
    applied = keys
    if (linux && changed) void run('omarchy_sync')
  })

  async function run(command: 'omarchy_setup' | 'omarchy_sync') {
    busy = true
    result = null
    try {
      await app.flush()
      const text = await call(command)
      result = text === null ? null : { ok: true, text }
    } catch (e) {
      result = { ok: false, text: errorText(e) }
    }
    busy = false
  }
</script>

{#if linux}
  <div class="pilha">
    <p class="medio">{t('No Hyprland, quem escuta os atalhos é o compositor. Grave uma vez; depois disso, cada mudança já vale na hora.')}</p>
    <div class="linha">
      <button class="botao" disabled={busy} onclick={() => run('omarchy_setup')}>{busy ? t('Gravando…') : t('Gravar atalhos no Hyprland')}</button>
      {#if result}<p class={['miudo', { certo: result.ok, erro: !result.ok }]} role="status">{result.text}</p>{/if}
    </div>
  </div>
{/if}
