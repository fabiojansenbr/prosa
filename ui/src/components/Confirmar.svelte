<script lang="ts">
  import { t } from '../lib/texto'
  let { title, text, action, onconfirm, perigo = true }: { title: string; text: string; action: string; onconfirm: () => void; perigo?: boolean } = $props()
  let dialog: HTMLDialogElement
  const id = $props.id()
  export const ask = () => {
    dialog.returnValue = ''
    dialog.showModal()
  }
</script>

<dialog bind:this={dialog} aria-labelledby={id} onclose={() => dialog.returnValue === 'sim' && onconfirm()}>
  <form method="dialog" class="pilha">
    <h2 {id}>{title}</h2>
    <p class="medio">{text}</p>
    <div class="linha fim">
      <button class="botao" value="">{t('Voltar')}</button>
      <button class={['botao', { perigo }]} value="sim">{action}</button>
    </div>
  </form>
</dialog>

<style>
  .fim { justify-content: flex-end; margin-top: 0.5rem; }
</style>
