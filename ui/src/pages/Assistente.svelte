<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { Assistant } from '../lib/assistente.svelte'
  import { markdown, origin, localOllama, sessionAI, external, roles, choice, type Choices, type Mode, type Role, autoOutput, outputLabel, withTranslations, type Device, type Preview } from '../lib/assistant'
  import { isExposed, parseServer } from '../lib/address'
  import { LLM, needsKey, providerName } from '../lib/providers'
  import { app } from '../lib/app.svelte'
  import { call, inTauri, saveFile, type Config } from '../lib/api'
  import { LANGS } from '../lib/langs'
  import { clock } from '../lib/format'
  import { t } from '../lib/texto'

  let { config }: { config: Config } = $props()
  const session = new Assistant()
  const s = $derived(session.status)
  let devices = $state<Device[]>([])
  let selection = $state('')
  const detected = $derived(autoOutput(devices))
  const output = $derived(selection ? devices.find(d => d.id === selection)?.id : detected?.id)
  let target = $state('')
  let preview = $state<Preview | null>(null)
  let indexing = $state(false)
  let question = $state('')
  async function project(action: 'select' | 'build' | 'clear') {
    shareProject = false
    indexing = true
    session.failure = ''
    try {
      const result = await invoke<Preview | null>('assistant_project', { action })
      if (action !== 'select' || result) preview = result
    } catch (e) { session.failure = String(e); preview = null }
    finally { indexing = false }
  }
  let meeting = $state(false)
  let mic = $state(false)
  let automatic = $state(false)
  let discreet = $state(false)
  let note = $state('')
  let include = $state(false)
  let confirmDiscard = $state(false)
  const local = $derived(localOllama(config.llm))
  const provider = $derived(LLM.find(p => p.kind === config.llm.kind))
  const model = $derived(config.llm.model.trim() || provider?.model)
  const claude = $derived(config.llm.kind === 'anthropic' || config.llm.kind === 'claude_cli')
  const server = $derived(['custom', 'ollama'].includes(config.llm.kind) ? config.llm.base_url : '')
  const names = { translation: t('Tradução'), summary: t('Notas e resumos'), suggestions: t('Sugestões') }
  let modes = $state<Choices>({ translation: 'off', summary: 'off', suggestions: 'off' })
  let installed = $state<string[]>([])
  let checking = $state(false)
  let unavailable = $state(false)
  let loadedModels = $state(false)
  let missingKey = $state(false)
  let testing = $state<Role | null>(null)
  let result = $state('')
  let failed = $state(false)
  const remote = $derived(roles.some(role => external(modes[role])))
  const unavailableModel = $derived(roles.some(role => modes[role].startsWith('local:') && !installed.includes(modes[role].slice(6))))
  const destination = $derived(JSON.stringify([config.llm, modes]))
  let consent = $state('')
  let shareProject = $state(false)
  const intelligence = $derived(sessionAI(modes, config.llm, consent === destination, !!s?.project && shareProject))
  const searchOnly = $derived(modes.suggestions === 'off' || (external(modes.suggestions) && !!s?.project && !shareProject))
  const preferred = $derived(installed.find(m => m === 'gemma3:4b') ?? installed[0])
  function resetConsent() {
    consent = ''
    shareProject = false
    result = ''
  }
  function localOnly() {
    modes = { translation: `local:${preferred}`, summary: 'off', suggestions: 'off' }
    resetConsent()
    if (!target) target = 'pt-BR'
  }
  function preset(translation: Mode) {
    modes = { translation, summary: 'sonnet', suggestions: 'sonnet' }
    resetConsent()
    if (!target) target = 'pt-BR'
  }
  async function refreshModels() {
    if (checking || !inTauri) return
    checking = true
    result = ''
    try {
      installed = await invoke<string[]>('assistant_models')
      unavailable = false
      if (!loadedModels && local && roles.every(role => modes[role] === 'off')) {
        const found = installed.find(m => m === model || m === model + ':latest')
        if (found) modes = {translation: `local:${found}`, summary: `local:${found}`, suggestions: `local:${found}`}
      }
    } catch {
      unavailable = true
      installed = []
    } finally {
      loadedModels = true
      checking = false
    }
  }
  $effect(() => {
    const provider = config.llm.kind
    let active = true
    missingKey = false
    if (remote && inTauri && needsKey(provider)) {
      void call('has_key', {provider}).then(found => { if (active) missingKey = !found })
        .catch(e => { if (active) session.failure = String(e) })
    }
    return () => { active = false }
  })
  async function install() {
    try { await invoke('assistant_install') }
    catch { await app.open('https://ollama.com/download') }
  }
  async function test(role: Role) {
    const before = destination
    testing = role
    result = ''
    try {
      const sample = await invoke<string>('assistant_check', {
        choice: choice(modes[role]), expected: external(modes[role]) ? config.llm : null,
        target: role === 'translation' ? (target || 'pt-BR') : '',
      })
      if (before === destination) { result = names[role] + ' · ' + (role === 'translation' ? 'The meeting starts at 10. → ' + sample : t('Conexão confirmada')); failed = false }
    } catch (e) {
      if (before === destination) { result = names[role] + ' · ' + String(e); failed = true }
    } finally { testing = null }
  }
  function start() {
    if (!intelligence || !output || unavailableModel || missingKey) return
    void session.act({ start: { intelligence, target: modes.translation === 'off' ? '' : target, output, meeting, mic, automatic, discreet } })
    resetConsent()
  }
  const data = $derived(session.content)
  const card = $derived(data.card)
  const lines = $derived(withTranslations(data).sort((a,b) => b.at - a.at))
  const latest = $derived(lines.find(l => l.kind === 'system')?.text ?? '')
  async function download() {
    try {
      await saveFile('prosa.md', new Blob([markdown(data, include)], { type: 'text/markdown' }))
    } catch (e) { app.fail(e) }
  }
  let loaded = $state(false)
  let refreshing = false
  async function refresh() {
    if (refreshing || (s && s.phase !== 'idle')) return
    refreshing = true
    try {
      devices = await invoke<Device[]>('assistant_outputs')
      loaded = true
    } catch (e) { session.failure = String(e) }
    finally { refreshing = false }
  }
  onMount(() => {
    if (inTauri) { void refresh(); void refreshModels() }
    const stop = session.watch(true)
    const timer = window.setInterval(() => {
      if (inTauri && !document.hidden && s?.phase === 'idle') void refresh()
    }, 3000)
    return () => { stop(); window.clearInterval(timer) }
  })
</script>

{#snippet languages()}
  <option value="">{t('Desligado')}</option>
  {#each LANGS as lang}<option value={lang.code}>{lang.name}</option>{/each}
{/snippet}

<div class="pilha">
  <div class="linha"><h1 class="cresce">{t('Assistente')}</h1><strong>{session.label}</strong></div>
  {#if session.failure}<p class="erro" role="alert">{session.failure}</p>{/if}
  {#if s?.project}
    <div class="linha">
      <strong>{s.project}</strong><span>{t('{n} arquivos na base local', { n: s.files })}</span>
      {#if s.phase === 'idle'}<button class="texto" onclick={() => project('clear')}>{t('Remover')}</button>{/if}
    </div>
  {/if}
  {#if s?.phase === 'idle'}
    <p>{t('Acompanhe um vídeo ou uma reunião pelo áudio do computador.')}</p>
    <div class="linha">
      <button class="botao" aria-pressed={!meeting} onclick={() => meeting = false}>{t('Vídeo ou aula')}</button>
      <button class="botao" aria-pressed={meeting} onclick={() => meeting = true}>{t('Reunião')}</button>
    </div>
    <div class="linha">
      <label for="output">{t('Saída de áudio')}</label>
      <select id="output" bind:value={selection} disabled={!devices.length} class="cresce">
        <option value="">{t('Automático')} · {detected ? outputLabel(detected) : t('Escolha uma saída')}</option>
        {#if selection && !output}<option value={selection}>{t('Saída desconectada')}</option>{/if}
        {#each devices as d (d.id)}
          <option value={d.id} title={d.name}>{outputLabel(d)}{d.active ? ' · ' + t('Em uso') : d.preferred ? ' · ' + t('Padrão do sistema') : ''}</option>
        {/each}
      </select>
      <button class="texto" onclick={refresh}>{t('Atualizar')}</button>
    </div>
    {#if devices.length && !output}<small>{t('Selecione a saída que você está ouvindo.')}</small>{/if}
    {#if loaded && !devices.length}<p role="alert">{t('Nenhuma saída compatível encontrada.')}</p>{/if}
    <p class="fraco">{t('Outros aplicativos e notificações também podem ser ouvidos. Avise os participantes e obtenha autorização antes de iniciar.')}</p>
    {#if meeting}
      <label class="linha"><input type="checkbox" bind:checked={mic} />{t('Incluir meu microfone')}</label>
      {#if mic}<p class="erro miudo">{t('Silenciar a chamada não silencia o Prosa. Use fones e desligue o microfone aqui quando necessário.')}</p>{/if}
    {/if}
    <label class="linha"><input type="checkbox" bind:checked={discreet} />{t('Modo discreto')}</label>
    <p class="fraco miudo">{t('O modo discreto oculta o texto do indicador. A janela principal ainda pode aparecer ao compartilhar a tela.')}</p>
    <article class="pilha">
      <div class="linha">
        <h2 class="cresce">{t('Base de conhecimento')}</h2>
        <button class="botao" disabled={indexing} onclick={() => project('select')}>{indexing ? t('Preparando') : t('Escolher pasta')}</button>
      </div>
      <small>{t('Opcional. Confira os arquivos antes de incluir o projeto. Evite pastas com dados sensíveis.')}</small>
      {#if preview}
        <strong>{preview.name}</strong>
        <details><summary>{t('Arquivos selecionados')} ({preview.files.length})</summary>
          <pre>{preview.files.join('\n')}</pre>
        </details>
        {#if preview.skipped.length}
          <details><summary>{t('Exemplos de arquivos ignorados')}</summary><pre>{preview.skipped.join('\n')}</pre></details>
        {/if}
        {#if preview.limited}<p>{t('A pasta excedeu o limite. Escolha uma subpasta para incluir outros arquivos.')}</p>{/if}
        <div class="linha">
          <button class="botao" disabled={indexing || !preview.files.length} onclick={() => project('build')}>{t('Usar estes arquivos')}</button>
          <button class="texto" disabled={indexing} onclick={() => project('clear')}>{t('Cancelar')}</button>
        </div>
      {/if}
    </article>
    {#if config.stt.kind !== 'local'}
      <button class="texto" onclick={() => app.page = 'modelos'}>{t('Selecione o Whisper local em Modelos para começar.')}</button>
    {/if}
    <article class="pilha">
      <div class="linha">
        <h2 class="cresce">{t('IA por tarefa')}</h2>
        <button class="texto" onclick={() => app.page = 'modelos'}>{t('Modelos')}</button>
      </div>
      <div class="linha atalhos">
        {#if preferred}<button class="botao" onclick={localOnly}>{t('Só tradução local')}</button>{/if}
        {#if claude}
          {#if preferred}<button class="botao" onclick={() => preset(`local:${preferred}`)}>{'Ollama + Sonnet'}</button>{/if}
          <button class="botao" onclick={() => preset('haiku')}>{'Haiku + Sonnet'}</button>
        {/if}
        <button class="texto" onclick={() => { modes = {translation:'off',summary:'off',suggestions:'off'}; resetConsent() }}>{t('Sem IA de texto')}</button>
      </div>
      {#each roles as role}
        <div class="linha tarefa">
          <label for={'ai-' + role}>{names[role]}</label>
          <select id={'ai-' + role} class="cresce" bind:value={modes[role]} onchange={resetConsent}>
            <option value="off">{t('Desligado')}</option>
            {#if modes[role].startsWith('local:') && !installed.includes(modes[role].slice(6))}
              <option value={modes[role]} disabled>{t('Modelo indisponível')}</option>
            {/if}
            {#each installed as item}
              <option value={'local:' + item}>{t('Ollama local')} · {item}</option>
            {/each}
            {#if !local && config.llm.kind !== 'antigravity_cli'}
              <option value="configured">{provider?.name}{model ? ' · ' + model : ''}</option>
            {/if}
            {#if claude}
              <option value="haiku">{provider?.name} · {'Haiku'}</option>
              <option value="sonnet">{provider?.name} · {'Sonnet'}</option>
            {/if}
          </select>
          <button class="texto" disabled={!!testing || modes[role] === 'off' || (external(modes[role]) && (consent !== destination || missingKey))} onclick={() => test(role)}>{testing === role ? t('Testando…') : t('Testar')}</button>
        </div>
      {/each}
      {#if result}<small role="status" class={{ erro: failed }}>{result}</small>{/if}
      <div class="linha atalhos">
        {#if loadedModels && (!installed.length || !installed.includes('gemma3:4b'))}
          <button class="botao" onclick={install}>{unavailable ? t('Instalar ou iniciar Ollama') : t('Baixar Gemma 3 4B')}</button>
        {/if}
        <button class="texto" disabled={checking} onclick={refreshModels}>{t('Atualizar modelos')}</button>
      </div>
      {#if unavailable}<small>{t('Ollama local indisponível. Você pode continuar com outra IA.')}</small>
      {:else if loadedModels && !installed.length}<small>{t('Ollama conectado, sem modelos locais.')}</small>{/if}
      {#if remote}
        {#if server}<small>{parseServer(server)?.origin}</small>{/if}
        {#if isExposed(server)}<p class="erro">{t('Este servidor recebe o texto sem criptografia.')}</p>{/if}
        <small>{t('O áudio fica neste computador. O provedor pode cobrar pelas consultas e guardar os textos enviados.')}</small>
        <label class="linha">
          <input id="assistant-consent" type="checkbox" checked={consent === destination}
            onchange={e => { resetConsent(); if (e.currentTarget.checked) consent = destination }} />
          {t('Autorizo enviar a transcrição, o resumo e as perguntas a {nome} nesta sessão.', { nome: providerName(config.llm.kind) })}
        </label>
        {#if s.project && external(modes.suggestions)}
          <label class="linha">
            <input type="checkbox" disabled={consent !== destination} bind:checked={shareProject} />
            {t('Enviar também trechos relevantes e caminhos de arquivos de {projeto} para sugerir respostas.', { projeto: s.project })}
          </label>
        {/if}
        {#if missingKey}<p class="erro">{t('Falta a chave de {nome}. Abra Modelos → Revisão e guarde a chave ou escolha outra IA.', {nome: providerName(config.llm.kind)})}</p>{/if}
      {:else if roles.some(role => modes[role] !== 'off')}
        <small>{t('O Ollama precisa estar em execução com o modelo instalado neste computador.')}</small>
      {:else}
        <small>{t('Transcrição local, notas manuais e busca no projeto.')}</small>
      {/if}
      {#if config.llm.kind === 'antigravity_cli'}
        <small>{t('Escolha outra IA em Modelos. O Antigravity não permite desativar a busca na web.')}</small>
      {/if}
      <div class="linha">
        <label for="translation">{t('Traduzir legendas para')}</label>
        <select id="translation" disabled={modes.translation === 'off'} value={modes.translation === 'off' ? '' : target} onchange={e => target = e.currentTarget.value}>{@render languages()}</select>
      </div>
      <small>{modes.translation === 'off' ? t('Escolha uma IA de texto para ativar a tradução.') : t('Cada fala confirmada será traduzida pela IA da sessão. O original continua visível.')}</small>
      {#if searchOnly && s.project}<small>{t('As perguntas mostram apenas os trechos encontrados localmente.')}</small>{/if}
      {#if meeting && (!searchOnly || s.project)}
        <label class="linha"><input type="checkbox" bind:checked={automatic} />{searchOnly ? t('Buscar na base ao detectar perguntas') : t('Sugerir respostas ao detectar perguntas')}</label>
      {/if}
    </article>
    <div><button class="botao cheio" disabled={indexing || !!preview || !!testing || unavailableModel || missingKey || !output || config.stt.kind !== 'local' || !intelligence} onclick={start}>{t('Iniciar escuta')}</button></div>
  {:else if s}
    {#each roles as role}
      {const label = $derived(s.models[role])}
      {#if label}<small>{names[role]} · {providerName(label[0])} · {label[1]}</small>{/if}
    {/each}
    <div class="linha">
      <strong class="numeros">{clock(s.elapsed)}</strong>
      <meter min="0" max="1" value={Math.min(1, s.level * 6)} aria-label={t('Saída de áudio')}></meter>
      {#if session.active}
        <button class="botao" onclick={() => session.act(session.paused ? 'resume' : 'pause')}>{session.paused ? t('Retomar') : t('Pausar')}</button>
      {/if}
      {#if s.phase === 'review'}
        <button class="botao perigo" onclick={() => confirmDiscard = true}>{t('Descartar')}</button>
      {:else}
        <button class="botao perigo" disabled={s.phase === 'stopping' || s.phase === 'pausing'} onclick={() => session.act('stop')}>{t('Encerrar')}</button>
      {/if}
    </div>
    {#if session.active}
      <div class="linha">
        {#if s.meeting}
          <label class="linha"><input type="checkbox" checked={s.mic} disabled={!s.mic && !session.paused} onchange={e => session.act({ mic: { enabled: e.currentTarget.checked } })} />{t('Incluir meu microfone')}</label>
          {#if s.can_suggest || s.project}
            <label class="linha"><input type="checkbox" checked={s.automatic} onchange={e => session.act({ automatic: { enabled: e.currentTarget.checked } })} />{s.can_suggest ? t('Sugerir respostas ao detectar perguntas') : t('Buscar na base ao detectar perguntas')}</label>
          {/if}
        {/if}
        <label class="linha"><input type="checkbox" checked={s.discreet} onchange={e => session.act({ discreet: { enabled: e.currentTarget.checked } })} />{t('Modo discreto')}</label>
      </div>
      {#if s.mic}<p class="erro miudo">{t('Silenciar a chamada não silencia o Prosa. Use fones e desligue o microfone aqui quando necessário.')}</p>
      {:else if s.meeting && !session.paused}<small>{t('Pause para incluir o microfone.')}</small>{/if}
    {/if}
    {#if s.models.translation && session.active}
      <div class="linha">
        <label for="live-language">{t('Traduzir legendas para')}</label>
        <select id="live-language" value={s.target} onchange={e => session.act({ translate: { target: e.currentTarget.value } })}>{@render languages()}</select>
      </div>
    {/if}
    {#if s.translating}<small>{t('Traduzindo…')}</small>{/if}
    {#if s.translation_error}<p class="erro">{s.translation_error} · {t('A tradução foi interrompida. Confira a IA e selecione o idioma novamente.')}</p>{/if}
    {#if confirmDiscard}
      <div class="linha">
        <p>{t('Descartar a sessão e todas as notas não exportadas?')}</p>
        <button class="botao perigo" onclick={() => { confirmDiscard = false; note = ''; question = ''; mic = false; include = false; void session.act('discard') }}>{t('Descartar')}</button>
        <button class="botao" onclick={() => confirmDiscard = false}>{t('Cancelar')}</button>
      </div>
    {/if}
    {#if s.error}<p class="erro" role="alert">{s.error}</p>{/if}
    {#if s.gap}<p class="erro">{t('Houve uma perda de áudio durante a sessão.')}</p>{/if}
    {#if data.warning}
      <p class="erro">{data.warning}</p>
      {#if s.phase === 'review'}<button class="texto" onclick={() => session.act('summarize')}>{t('Tentar de novo')}</button>{/if}
    {/if}
    {#if s.phase === 'review'}
      <div class="linha">
        <label class="linha"><input type="checkbox" bind:checked={include} />{t('Incluir transcrição')}</label>
        <button class="botao cheio" onclick={download}>{t('Exportar Markdown')}</button>
      </div>
      <p class="fraco miudo">{t('A sessão fica na memória até você descartá-la ou sair do Prosa.')}</p>
    {/if}
    {#if (s.phase === 'listening' || s.phase === 'review') && (s.can_suggest || s.project)}
      <form class="linha" onsubmit={(e) => {
        e.preventDefault()
        void session.act({ suggest: { question: question.trim() || latest } })
      }}>
        <input class="cresce" aria-label={t('Pergunta')} placeholder={t('Digite uma pergunta ou use a última fala')} bind:value={question} maxlength="800" />
        <button class="botao" disabled={data.card?.pending || (!question.trim() && !latest)}>{s.can_suggest ? t('Sugerir resposta') : t('Buscar na base')}</button>
      </form>
    {/if}
    {#if card?.question}
      <article class="resposta">
        <h2>{card.question}</h2>
        <p aria-live="polite">{card.pending ? t('Consultando fontes…') : card.answer}</p>
        {#each card.hits as hit}
          <details><summary>{hit.path} · {s.project ? hit.first + '–' + hit.last : clock(hit.first * 1000)}</summary>
            <pre>{hit.body}</pre>
          </details>
        {/each}
        {#if card.answer}
          <div class="linha">
            <button class="texto" onclick={() => app.copy(card.answer)}>{t('Copiar')}</button>
            <button class="texto" onclick={() => session.act({ mark: { text: t('Pendência') + ' · ' + card.question } })}>{t('Marcar como pendência')}</button>
          </div>
        {/if}
      </article>
    {/if}
    {#if data.writing}<p aria-live="polite">{t('Atualizando resumo…')}</p>{/if}
    {#if data.summary}<article><h2>{t('Resumo')}</h2><p>{data.summary}</p></article>{/if}
    <form class="linha" onsubmit={(event) => { event.preventDefault(); void session.act({mark: {text: note}}); note = '' }}>
      <input class="cresce" maxlength="2000" aria-label={t('Nota')} placeholder={t('Anote algo ou marque o momento atual')} bind:value={note} />
      <button class="botao">{note.trim() ? t('Anotar') : t('Marcar trecho')}</button>
    </form>
    {#if data.notes.length}
      <article><h2>{t('Notas')}</h2>
        <div class="lista">
          {#each [...data.notes].sort((a,b) => b.at - a.at) as item}
            <p><small>{clock(item.at)} · {origin(item)}</small> {item.text}</p>
          {/each}
        </div>
      </article>
    {/if}
    <article>
      <h2>{t('Transcrição')}</h2>
      {#if s.partial}<p class="fraco escrita">{s.partial}</p>{/if}
      <div class="lista">
        {#each lines as line}
          <p><small>{clock(line.at)} · {origin(line)}</small> {line.text}
            {#if (s.can_suggest || s.project) && line.kind !== 'pause' && (s.phase === 'listening' || s.phase === 'review')}
              <button class="texto miudo" onclick={() => { question = line.text; void session.act({ suggest: { question } }) }}>{t('Consultar')}</button>
            {/if}
          </p>
          {#if line.translation}
            <p class="traducao" lang={line.translation.lang}><small>{line.translation.lang}</small> {line.translation.text}</p>
          {/if}
        {:else}
          <p class="fraco">{t('Ainda não há falas confirmadas.')}</p>
        {/each}
      </div>
    </article>
  {/if}
</div>

<style>
  [aria-pressed="true"] { border-color: var(--acafrao-texto); background: var(--marca); color: var(--sobre-marca); }
  article { background: var(--folha); border: 1px solid var(--pauta); border-radius: 8px; padding: 1rem; }
  article p { white-space: pre-wrap; overflow-wrap: anywhere; margin-top: .6rem; }
  small { color: var(--tinta-3); font-variant-numeric: tabular-nums; margin-right: .4rem; }
  .traducao { border-left: 2px solid var(--acafrao); padding-left: .65rem; }
  .tarefa label { min-width: 9rem; }
  .tarefa select { min-width: 0; width: 10rem; }
  .atalhos { flex-wrap: wrap; }
  #output { min-width: 0; }
  .resposta { border-left: 4px solid var(--acafrao); }
  summary { cursor: pointer; overflow-wrap: anywhere; margin-top: .5rem; }
  pre { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 12rem; overflow: auto; font-size: .86rem; }
  .lista { max-height: 19rem; overflow: auto; }
</style>
