<script lang="ts">
  import { call } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/format'

  const linux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent)
  let busy = $state(false)
  let result = $state<{ ok: boolean; text: string } | null>(null)

  async function run() {
    busy = true
    result = null
    try {
      await app.flush()
      result = { ok: true, text: await call('omarchy_setup') }
    } catch (e) {
      result = { ok: false, text: errorText(e) }
    }
    busy = false
  }
</script>

{#if linux}
  <div class="pilha">
    <p class="medio">No Hyprland, quem escuta os atalhos é o compositor. Depois de mudar algum, grave de novo.</p>
    <div class="linha">
      <button class="botao" disabled={busy} onclick={run}>{busy ? 'Gravando…' : 'Gravar atalhos no Hyprland'}</button>
      {#if result}<p class={['miudo', { certo: result.ok, erro: !result.ok }]} role="status">{result.text}</p>{/if}
    </div>
  </div>
{/if}
