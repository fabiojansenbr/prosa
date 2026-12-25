<script lang="ts">
  import { onMount } from 'svelte'
  import { call, type Config, type LocalModel } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { bytes, fits, percent } from '../lib/local'
  import { motor } from '../lib/motor.svelte'
  import Chave from './Chave.svelte'
  import Confirmar from './Confirmar.svelte'

  let { config = $bindable(), simple = false }: { config: Config; simple?: boolean } = $props()
  const status = $derived(motor.status)
  const progress = $derived(motor.progress)
  const device = $derived(status?.devices.find(d => d.id === status?.device))
  const recommended = $derived(status?.models.find(m => m.recommended))
  const lighter = $derived(status?.models.find(m => m.id === status?.lighter))
  const own = $derived(!!config.stt.local_model_path.trim())
  const chosen = $derived(!own && status?.models.find(m => m.chosen && m.installed))
  const tooLarge = (m: LocalModel) => !m.installed && !fits(status?.free ?? null, m.size, m.partial)
  let confirm = $state<Confirmar>()
  let removing = $state<LocalModel>()

  function remove() {
    const id = removing?.id
    if (id) void motor.run(() => call('local_delete', { id }))
  }

  onMount(() => { void motor.refresh() })

  async function use(id: string) {
    // O download pode terminar depois de a pessoa escolher a nuvem.
    if (app.config?.stt.kind !== 'local') return
    app.config.stt.local_model_path = ''
    app.config.stt.model = id
    await app.flush()
  }

  function select(model: LocalModel) {
    if (model.installed)
      return motor.run(async () => {
        await use(model.id)
        // Já era o escolhido e tinha saído da memória: nada muda nas preferências.
        if (app.config?.stt.kind === 'local') await call('local_open')
      })
    const path = config.stt.local_model_path
    return motor.download(model, async () => {
      if (app.config?.stt.local_model_path === path) await use(model.id)
    })
  }
</script>

{#snippet action(model: LocalModel, label: string)}
  {#if tooLarge(model)}
    <span class="miudo erro">Espaço insuficiente</span>
  {:else}
    <button class={['botao', { cheio: simple || (model.recommended && !chosen && !own) }]}
      disabled={motor.busy} onclick={() => select(model)}>{model.partial ? 'Retomar' : label}</button>
  {/if}
{/snippet}

{#snippet transfer()}
  {#if progress}
    <div class="linha progresso">
      <progress aria-label="Download do modelo" value={progress.done} max={progress.total || 1}></progress>
      <span class="numeros miudo">{percent(progress)}%</span>
      <button class="texto" disabled={motor.cancelling} onclick={() => motor.cancel()}>{motor.cancelling ? 'Cancelando…' : 'Cancelar'}</button>
    </div>
  {/if}
{/snippet}

{#if motor.unavailable}
  <p class="erro" role="alert">{motor.unavailable}</p>
  <div><button class="botao" onclick={() => motor.refresh()}>Tentar de novo</button></div>
{:else if !status}
  <p role="status">Procurando modelos…</p>
{:else}
  {#if motor.failure}<p class="erro" role="alert">{motor.failure}</p>{/if}
  <div role="status">
    {#if status.opening}Preparando o modelo…
    {:else if status.pending}A troca será feita quando o ditado atual terminar.
    {:else if status.ready}
      <span class="certo">{status.device === 'cpu' ? 'Rodando no processador' : device ? 'Rodando em ' + device.name : 'Pronto para ditar'}{own ? ' · Arquivo próprio' : ''}</span>
    {:else if progress}Baixando o modelo.{simple ? ' Você já pode continuar.' : ''}
    {:else if status.error}<span class="erro">{status.error}</span>
    {:else if chosen || own}O modelo saiu da memória e volta no próximo ditado.
    {:else}Baixe um modelo para começar.{/if}
  </div>
  {#if status.free !== null && (simple ? recommended && tooLarge(recommended) : status.models.some(tooLarge))}
    <div class="linha miudo">
      <span>Há {bytes(status.free)} livres.{simple && recommended ? ' O modelo precisa de ' + bytes(recommended.size) + '.' : ''}</span>
      <button class="texto" onclick={() => motor.refresh()}>Verificar espaço</button>
    </div>
  {/if}
  {#if status.fell_back}
    <div class="aviso">
      <p>O Prosa fechou ao usar a placa de vídeo. Agora usa o processador.</p>
      <button class="texto" disabled={motor.busy} onclick={() => motor.run(() => call('local_retry_gpu'))}>Tentar a placa de novo</button>
    </div>
  {/if}
  {#if lighter && !progress}
    <div class="aviso">
      <p>O modelo ficou lento aqui. Experimente o {lighter.name}.</p>
      {@render action(lighter, lighter.installed ? 'Usar ' + lighter.name : 'Baixar ' + lighter.name + ' (' + bytes(lighter.size) + ')')}
    </div>
  {/if}
  {#if simple}
    {#if progress}
      {@render transfer()}
    {:else if recommended && !status.ready && !status.opening && !status.pending}
      <div class="linha">
        {@render action(recommended, recommended.installed ? (recommended === chosen ? 'Preparar agora' : 'Usar o modelo recomendado') : 'Baixar o modelo recomendado (' + bytes(recommended.size) + ')')}
      </div>
    {/if}
  {:else}
    <ul>
      {#each status.models as model (model.id)}
        <li aria-label={model.name}>
          <div class="linha">
            <strong>{model.name}</strong>
            {#if model.recommended}<small class="marca">Recomendado</small>{/if}
          </div>
          <p class="miudo medio">{model.note}</p>
          <div class="linha dados">
            <span class="miudo fraco">{bytes(model.size)} em disco · {bytes(model.memory)} de memória</span>
            {#if progress?.id === model.id}
              {@render transfer()}
            {:else if model.installed}
              {#if model.chosen && !own}<span class="certo miudo">Selecionado</span>
              {:else}{@render action(model, 'Usar')}{/if}
              <button class="texto perigo" disabled={motor.busy} onclick={() => { removing = model; confirm?.ask() }}>Apagar</button>
            {:else}
              {@render action(model, 'Baixar')}
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    <label class="linha">Onde rodar
      <select bind:value={config.stt.local_device}>
        <option value="">Automático</option>
        {#each status.devices.filter(d => d.id !== 'cpu') as d (d.id)}
          <option value={d.id}>{d.name}</option>
        {/each}
        <option value="cpu">Só o processador</option>
      </select>
    </label>
    <label class="linha">Soltar a memória depois de
      <select bind:value={config.stt.local_idle_minutes}>
        {#each [5, 30, 60] as minutes (minutes)}<option value={minutes}>{minutes} minutos</option>{/each}
        <option value={0}>Nunca</option>
      </select>
    </label>
    <Chave bind:checked={config.live_text} label="Mostrar o texto enquanto falo" hint="A prévia aparece na Faixa, escolhida em Ajustes, e pode mudar até o fim do ditado." />
    <details>
      <summary>Usar um arquivo meu</summary>
      <label class="pilha">Arquivo do modelo
        <input spellcheck="false" bind:value={config.stt.local_model_path} placeholder="/caminho/ggml-modelo.bin" />
      </label>
      <p class="miudo fraco">O arquivo substitui o modelo da lista. Limpe o campo para voltar.</p>
    </details>
    <Confirmar bind:this={confirm} title="Apagar {removing?.name}?" action="Apagar modelo"
      text="O arquivo será removido deste computador. Você pode baixar o modelo de novo."
      onconfirm={remove} />
  {/if}
{/if}

<style>
  ul { list-style: none; padding: 0; }
  li { border-top: 1px solid var(--pauta); padding: 0.65rem 0; }
  li:last-child { border-bottom: 1px solid var(--pauta); }
  .dados { margin-top: 0.25rem; min-height: 2rem; }
  .dados > span:first-child { margin-right: auto; }
  .progresso { flex: 1 1 13rem; }
  progress { flex: 1; width: 5rem; accent-color: var(--tinta); }
  select { max-width: 100%; margin-left: auto; }
  summary { cursor: pointer; }
  details label { margin: 0.6rem 0; }
  .aviso { border-left: 3px solid var(--acafrao); padding-left: 0.8rem; }
  .aviso p { margin-bottom: 0.35rem; }
</style>
