<script lang="ts">
  import { t } from '../lib/texto'
  import { onMount } from 'svelte'
  import { call, type Config, type LocalModel } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { bytes, fits, percent } from '../lib/local'
  import { motor } from '../lib/motor.svelte'
  import Chave from './Chave.svelte'
  import Calibracao from './Calibracao.svelte'
  import Confirmar from './Confirmar.svelte'

  let { config = $bindable(), simple = false }: { config: Config; simple?: boolean } = $props()
  const status = $derived(motor.status)
  const progress = $derived(motor.progress)
  const device = $derived(status?.devices.find(d => d.id === status?.device))
  const recommended = $derived(status?.models.find(m => m.recommended))
  const lighter = $derived(status?.models.find(m => m.id === status?.lighter))
  const own = $derived(!!config.stt.local_model_path.trim())
  const installed = $derived(status?.models.filter(m => m.installed) ?? [])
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
    <span class="miudo erro">{t('Espaço insuficiente')}</span>
  {:else}
    <button class={['botao', { cheio: simple || (model.recommended && !chosen && !own) }]}
      disabled={motor.busy} onclick={() => select(model)}>{model.partial ? t('Retomar') : label}</button>
  {/if}
{/snippet}

{#snippet transfer()}
  {#if progress}
    <div class="linha progresso">
      <progress aria-label={t('Download do modelo')} value={progress.done} max={progress.total || 1}></progress>
      <span class="numeros miudo">{percent(progress)}%</span>
      <button class="texto" disabled={motor.cancelling} onclick={() => motor.cancel()}>{motor.cancelling ? t('Cancelando…') : t('Cancelar')}</button>
    </div>
  {/if}
{/snippet}

{#if motor.unavailable}
  <p class="erro" role="alert">{motor.unavailable}</p>
  <div><button class="botao" onclick={() => motor.refresh()}>{t('Tentar de novo')}</button></div>
{:else if !status}
  <p role="status">{t('Procurando modelos…')}</p>
{:else}
  {#if motor.failure}<p class="erro" role="alert">{motor.failure}</p>{/if}
  <div role="status">
    {#if status.opening}{t('Preparando o modelo…')}
    {:else if status.pending}{t('A troca será feita quando o ditado atual terminar.')}
    {:else if status.ready}
      <span class="certo">{status.device === 'cpu' ? t('Rodando no processador') : device ? t('Rodando em {nome}', { nome: device.name }) : t('Pronto para ditar')}{own ? t(' · Arquivo próprio') : ''}</span>
    {:else if progress}{simple ? t('Baixando o modelo. Você já pode continuar.') : t('Baixando o modelo.')}
    {:else if status.error}<span class="erro">{status.error}</span>
    {:else if chosen || own}{t('O modelo saiu da memória e volta no próximo ditado.')}
    {:else}{t('Baixe um modelo para começar.')}{/if}
  </div>
  {#if status.free !== null && (simple ? recommended && tooLarge(recommended) : status.models.some(tooLarge))}
    <div class="linha miudo">
      <span>{simple && recommended
        ? t('Há {livre} livres. O modelo precisa de {tamanho}.', { livre: bytes(status.free), tamanho: bytes(recommended.size) })
        : t('Há {livre} livres.', { livre: bytes(status.free) })}</span>
      <button class="texto" onclick={() => motor.refresh()}>{t('Verificar espaço')}</button>
    </div>
  {/if}
  {#if status.fell_back}
    <div class="aviso">
      <p>{t('O Prosa fechou ao usar a placa de vídeo. Agora usa o processador.')}</p>
      <button class="texto" disabled={motor.busy} onclick={() => motor.run(() => call('local_retry_gpu'))}>{t('Tentar a placa de novo')}</button>
    </div>
  {/if}
  {#if lighter && !progress}
    <div class="aviso">
      <p>{t('O modelo ficou lento aqui. Experimente o {nome}.', { nome: lighter.name })}</p>
      {@render action(lighter, lighter.installed ? t('Usar {nome}', { nome: lighter.name }) : t('Baixar {nome} ({tamanho})', { nome: lighter.name, tamanho: bytes(lighter.size) }))}
    </div>
  {/if}
  {#if simple}
    {#if progress}
      {@render transfer()}
    {:else if recommended && !status.ready && !status.opening && !status.pending}
      <div class="linha">
        {@render action(recommended, recommended.installed ? (recommended === chosen ? t('Preparar agora') : t('Usar o modelo recomendado')) : t('Baixar o modelo recomendado ({tamanho})', { tamanho: bytes(recommended.size) }))}
      </div>
    {/if}
  {:else}
    <ul>
      {#each status.models as model (model.id)}
        <li aria-label={model.name}>
          <div class="linha">
            <strong>{model.name}</strong>
            {#if model.recommended}<small class="marca">{t('Recomendado')}</small>{/if}
          </div>
          <p class="miudo medio">{model.note}</p>
          <div class="linha dados">
            <span class="miudo fraco">{status.on_card
              ? t('{disco} em disco · até {memoria} na placa de vídeo', { disco: bytes(model.size), memoria: bytes(model.memory) })
              : t('{disco} em disco · {memoria} de memória', { disco: bytes(model.size), memoria: bytes(model.memory) })}</span>
            {#if progress?.id === model.id}
              {@render transfer()}
            {:else if model.installed}
              {#if model.chosen && !own}<span class="certo miudo">{t('Selecionado')}</span>
              {:else}{@render action(model, t('Usar'))}{/if}
              <button class="texto perigo" disabled={motor.busy} onclick={() => { removing = model; confirm?.ask() }}>{t('Apagar')}</button>
            {:else}
              {@render action(model, t('Baixar'))}
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    <label class="linha">{t('Perfil de transcrição')}
      <select bind:value={config.stt.local_profile}>
        <option value="fast">{t('Rápido')}</option>
        <option value="balanced">{t('Equilibrado')}</option>
        <option value="accurate">{t('Máxima precisão')}</option>
      </select>
    </label>
    <p class="miudo fraco">{t('O perfil define quanto tempo o motor dedica à leitura e à revisão de trechos incertos. Repetir no histórico mantém a leitura completa.')}</p>
    <label class="linha">{t('Onde rodar')}
      <select bind:value={config.stt.local_device} disabled={motor.busy}>
        <option value="">{t('Automático')}</option>
        {#each status.devices.filter(d => d.id !== 'cpu') as d (d.id)}
          <option value={d.id}>{d.name}</option>
        {/each}
        <option value="cpu">{t('Só o processador')}</option>
      </select>
    </label>
    <label class="linha">{t('Threads do processador')}
      <select bind:value={config.stt.local_threads} disabled={motor.busy}>
        <option value={0}>{t('Automático')}</option>
        {#each Array.from({ length: 16 }, (_, i) => i + 1) as count}<option value={count}>{count}</option>{/each}
      </select>
    </label>
    {#key JSON.stringify([config.stt.local_model_path.trim(), installed.map(m => m.id)])}
      <Calibracao bind:config {installed} />
    {/key}
    <label class="linha">{t('Soltar a memória depois de')}
      <select bind:value={config.stt.local_idle_minutes}>
        {#each [5, 30, 60] as minutes (minutes)}<option value={minutes}>{t('{tempo} minutos', { tempo: minutes })}</option>{/each}
        <option value={0}>{t('Nunca')}</option>
      </select>
    </label>
    {#if config.stt.local_idle_minutes > 0}
      <Chave bind:checked={config.stt.local_adaptive_idle} label={t('Liberar a memória mais cedo')}
        hint={t('O modelo pode sair da memória antes do prazo se o uso for baixo ou se faltar memória livre.')} />
    {/if}
    <Chave bind:checked={config.live_text} label={t('Mostrar o texto enquanto falo')} hint={t('A prévia aparece na Faixa, escolhida em Ajustes, e pode mudar até o fim do ditado.')} />
    <details>
      <summary>{t('Usar um arquivo meu')}</summary>
      <label class="pilha">{t('Arquivo do modelo')}
        <input spellcheck="false" bind:value={config.stt.local_model_path} placeholder={t('/caminho/ggml-modelo.bin')} />
      </label>
      <p class="miudo fraco">{t('O arquivo substitui o modelo da lista. Limpe o campo para voltar.')}</p>
    </details>
    <Confirmar bind:this={confirm} title={t('Apagar {nome}?', { nome: removing?.name ?? '' })} action={t('Apagar modelo')}
      text={t('O arquivo será removido deste computador. Você pode baixar o modelo de novo.')}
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
