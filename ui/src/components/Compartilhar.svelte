<script lang="ts">
  import { t } from '../lib/texto'
  import { saveFile, type Stats } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/format'
  import { drawCard, toPng } from '../lib/numeros'
  import Escolha from './Escolha.svelte'

  let { stats }: { stats: Stats } = $props()
  let dialog: HTMLDialogElement
  let canvas = $state<HTMLCanvasElement>()
  let tone = $state<'light' | 'dark'>('light')
  let error = $state('')
  let open = $state(false)
  let saving = $state(false)
  const id = $props.id()

  export function show() {
    tone = document.documentElement.dataset.tema === 'dark' ? 'dark' : 'light'
    open = true
    dialog.showModal()
  }
  $effect(() => {
    if (open && canvas) drawCard(canvas, stats, tone === 'dark').catch((e) => (error = errorText(e)))
  })
  async function save() {
    if (!canvas) return
    saving = true
    error = ''
    try {
      const path = await saveFile('prosa-numeros.png', await toPng(canvas))
      if (path) {
        dialog.close()
        app.say(t('Imagem salva em {caminho}.', { caminho: path }))
      }
    } catch (e) {
      error = errorText(e)
    }
    saving = false
  }
</script>

<dialog bind:this={dialog} aria-labelledby={id} onclose={() => (open = false)}>
  <div class="pilha">
    <h2 {id}>{t('Cartão com seus números')}</h2>
    <canvas bind:this={canvas} aria-label={t('Prévia do cartão')}></canvas>
    <div class="linha">
      <Escolha bind:value={tone} label={t('Papel do cartão')} options={[['light', t('Claro')], ['dark', t('Escuro')]]} />
      <span class="miudo fraco">{t('Só contagens. Nada do que você ditou aparece.')}</span>
    </div>
    {#if error}<p class="erro" role="alert">{error}</p>{/if}
    <div class="linha fim">
      <button class="botao" onclick={() => dialog.close()}>{t('Fechar')}</button>
      <button class="botao cheio" disabled={saving} onclick={save}>{t('Salvar PNG')}</button>
    </div>
  </div>
</dialog>

<style>
  dialog { width: min(42rem, calc(100vw - 2rem)); }
  canvas { width: 100%; height: auto; aspect-ratio: 1200 / 630; border: 1px solid var(--pauta); }
  .fim { justify-content: flex-end; }
</style>
