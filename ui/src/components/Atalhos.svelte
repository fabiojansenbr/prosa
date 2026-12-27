<script lang="ts">
  import { t } from '../lib/texto'
  import type { Shortcuts } from '../lib/api'
  import { check, comboLabel, join, mouseKey, SLOT, type Slot } from '../lib/shortcuts'

  let { value = $bindable(), slots = ['dictate', 'ask', 'translate', 'assistant', 'cancel'] }: { value: Shortcuts; slots?: Slot[] } = $props()
  const HINT: Record<Slot, string> = {
    assistant: t('Abre o assistente ou pausa e retoma a sessão atual.'),
    dictate: t('A fala vira texto no campo em foco. Encerra qualquer modo.'),
    ask: t('Pergunta ou instrução sobre o texto selecionado.'),
    translate: t('A fala vira texto em outro idioma.'),
    cancel: t('Para sem inserir nada. O áudio fica no histórico.'),
  }
  const mac = /Mac/.test(navigator.userAgent)

  let slot = $state<Slot | null>(null)
  let pressed = $state<string[]>([])
  let typed = $state('')
  let error = $state('')
  let held = new Set<string>()

  function open(s: Slot) {
    slot = s
    pressed = []
    typed = ''
    error = ''
    held = new Set()
  }
  function add(combo: string) {
    if (!slot) return
    const result = check(combo, slot, value)
    pressed = []
    if ('error' in result) return void (error = result.error)
    value = { ...value, [slot]: [...value[slot], result.combo] }
    slot = null
  }
  function down(e: KeyboardEvent) {
    // Tab continua navegando e Esc fecha, exceto quando Esc é justamente o que se quer gravar.
    if (e.code === 'Tab' && !held.size) return
    e.preventDefault()
    e.stopPropagation()
    if (e.code === 'Escape' && slot !== 'cancel' && !held.size) return void (slot = null)
    if (!e.code || e.repeat) return
    error = ''
    held.add(e.code)
    pressed = join([...pressed, e.code]).split('+')
  }
  function up(e: KeyboardEvent) {
    held.delete(e.code)
    // No macOS, soltar uma tecla com Cmd apertado não gera keyup.
    if (e.key === 'Meta') held.clear()
    if (!held.size && pressed.length) add(pressed.join('+'))
  }
  function mouse(e: MouseEvent) {
    const key = mouseKey(e.button)
    if (!key) return
    e.preventDefault()
    add(join([...pressed, key]))
  }
  const focus = (node: HTMLElement) => node.focus()
</script>

<!-- Os botões de voltar e avançar do mouse não podem trocar a página durante a captura. -->
<svelte:window onmouseup={(e) => slot && mouseKey(e.button) && e.preventDefault()} />

<dl>
  {#each slots as s (s)}
    <div class="modo">
      <dt>{SLOT[s]}</dt>
      <dd>
        <div class="linha">
          {#each value[s] as combo (combo)}
            <span class="tecla">
              <kbd>{comboLabel(combo)}</kbd>
              <button aria-label={t('Tirar {nome} de {modo}', { nome: comboLabel(combo), modo: SLOT[s] })} onclick={() => (value = { ...value, [s]: value[s].filter((c) => c !== combo) })}>×</button>
            </span>
          {:else}
            <span class="fraco">{t('Sem atalho')}</span>
          {/each}
          {#if slot !== s}<button class="texto" aria-label={t('Adicionar atalho para {nome}', { nome: SLOT[s] })} onclick={() => open(s)}>{t('Adicionar')}</button>{/if}
        </div>
        {#if slot === s}
          <div class="captura">
            <button class="alvo" {@attach focus} onkeydown={down} onkeyup={up} onmousedown={mouse}
              onblur={() => { held.clear(); pressed = [] }}>
              {pressed.length ? comboLabel(pressed.join('+')) : t('Aperte as teclas ou um botão do mouse')}
            </button>
            <form class="linha" onsubmit={(e) => { e.preventDefault(); add(typed) }}>
              <input bind:value={typed} class="cresce" aria-label={t('Escrever o atalho')} placeholder={t('ou escreva: Super+H')} />
              <button class="botao" disabled={!typed.trim()}>{t('Usar')}</button>
              {#if mac}<button type="button" class="botao" onclick={() => add('Fn')}>{t('Usar Fn')}</button>{/if}
              <button type="button" class="texto" onclick={() => (slot = null)}>{t('Fechar')}</button>
            </form>
            {#if error}<p class="erro miudo" role="alert">{error}</p>{/if}
          </div>
        {:else}
          <p class="miudo fraco">{HINT[s]}</p>
        {/if}
      </dd>
    </div>
  {/each}
</dl>

<style>
  .modo { display: grid; grid-template-columns: 6.5rem minmax(0, 1fr); gap: 0.25rem 1rem; padding: 0.6rem 0; border-bottom: 1px solid var(--pauta); }
  .modo:first-child { padding-top: 0; }
  .modo:last-child { border: 0; }
  dt { font-weight: 600; padding-top: 0.2rem; }
  dd { display: grid; gap: 0.3rem; }
  .tecla { display: inline-flex; align-items: center; border: 1px solid var(--borda); border-bottom-width: 2px; border-radius: 5px; background: var(--folha); }
  kbd { font: inherit; padding: 0.15rem 0.1rem 0.15rem 0.6rem; }
  .tecla button { width: 1.7rem; height: 1.7rem; border: 0; background: none; color: var(--tinta-2); }
  .tecla button:hover { color: var(--erro); }
  .captura { display: grid; gap: 0.5rem; max-width: 30rem; padding: 0.3rem 0; }
  .alvo { padding: 0.8rem; border: 1px dashed var(--tinta-2); border-radius: 5px; background: var(--folha); text-align: center; }
  .alvo:focus { background: var(--marca); color: var(--sobre-marca); }
</style>
