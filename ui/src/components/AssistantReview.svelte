<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import AssistantMemory from './AssistantMemory.svelte'
  import AssistantSpeech from './AssistantSpeech.svelte'
  import AssistantVoice from './AssistantVoice.svelte'
  import AssistantAnswer from './AssistantAnswer.svelte'
  import AssistantTask from './AssistantTask.svelte'
  import { motor } from '../lib/motor.svelte'
  import type { Assistant, Speech } from '../lib/assistente.svelte'
  import { nextExpiry, type Memory } from '../lib/assistant-memory'
  import { categories, origin, withTranslations } from '../lib/assistant'
  import { fold, documentFile } from '../lib/assistant-export'
  import { LANGS } from '../lib/langs'
  import { clock } from '../lib/format'
  import { saveFile } from '../lib/api'
  import { t } from '../lib/texto'

  let { session, speech = $bindable() }: { session: Assistant; speech: Speech } = $props()
  let editing = $state(-1)
  let draft = $state('')
  async function correct(line:number, text:string){
    await session.act({correct:{line,text}})
    if(!session.failure) editing=-1
  }
  const s = $derived(session.status!)
  const data = $derived(session.content)
  const busy = $derived(data.writing || s.translating || !!data.card?.pending)
  const correctionBusy = $derived(busy || session.voiceBusy)
  let tab = $state('overview')
  let sessions = $state<number[]>([])
  const reviewKey = $derived(JSON.stringify([s.record.id, s.record.created, s.record.group]))
  let citations = $state<Record<number, Record<number, { text: string }>>>({})
  let available = $state.raw(new Set<number>())
  let validUntil = 0
  function sourcesChanged(memory?: Memory) {
    citations = {}
    available = new Set(memory?.related.map(item => item.id))
    validUntil = memory ? nextExpiry(memory) : 0
  }
  async function excerpt(id: number, line: number) {
    // Cada tentativa substitui a anterior antes de consultar a biblioteca.
    // Uma resposta atrasada não pode repor uma fala removida ou de outra revisão.
    citations[id] ??= {}
    citations[id][line] = { text: '' }
    const entry = citations[id][line]
    if (!available.has(id) || Date.now() >= validUntil) return
    try {
      const row = await invoke<{text: string}>('assistant_library', { request: { excerpt: { id, line } } })
      if (citations[id]?.[line] === entry && Date.now() < validUntil) entry.text = row.text
    } catch (e) {
      if (citations[id]?.[line] === entry) {
        delete citations[id]
        session.failure = String(e)
      }
    }
  }
  let question = $state('')
  async function ask() {
    if (!question.trim() || data.card?.pending) return
    await session.act({ask:{question,sessions}})
    if (!session.failure) {question = '';sessions=[]}
  }
  let language = $state('pt-BR')
  let filter = $state('')
  let format = $state('md')
  let include = $state(true)
  let saving = $state(false)
  let selected = $state(-1)
  let context: AudioContext | undefined
  let source: AudioBufferSourceNode | undefined
  let playing = $state(-1)
  let request = 0
  const lines = $derived(withTranslations(data).map((l,id) => ({...l,id})).sort((a,b)=>a.at-b.at))
  const visible = $derived(lines.filter(l => fold([origin(l),l.text,l.translation?.text,clock(l.at)].join(' ')).includes(fold(filter))))
  async function jump(id: number) {
    tab = 'text'
    filter = ''
    selected = id
    await tick()
    document.getElementById('utterance-'+id)?.scrollIntoView({ block:'center' })
  }
  function stop() {
    request++
    source?.stop()
    source = undefined
    playing = -1
  }
  async function listen(id: number) {
    const same = playing === id
    stop()
    if (same) return
    const attempt = request
    const line = data.lines[id]
    playing = id
    try {
      const ctx = context ??= new AudioContext()
      await ctx.resume()
      const clip = await invoke<ArrayBuffer>('assistant_clip',{at:line.at,mic:line.kind==='mic'})
      const buffer = await ctx.decodeAudioData(clip)
      if (attempt !== request) return
      source = ctx.createBufferSource()
      source.buffer = buffer
      source.connect(ctx.destination)
      source.onended = () => { if (attempt === request) playing = -1 }
      source.start()
    } catch (e) { if (attempt === request) { playing = -1; session.failure = String(e) } }
  }
  onDestroy(() => { stop(); void context?.close() })
  async function download() {
    if (saving || session.voiceBusy) return
    saving = true
    try {
      const name = s.record.title.replace(/[^\p{L}\p{N} _-]/gu,'').trim() || 'Prosa'
      await saveFile(name+'.'+format, await documentFile(data,s.record.title,s.elapsed,include,format))
    } catch (e) { session.failure=String(e) }
    finally { saving = false }
  }
</script>

{#if data.outdated}<p class="erro">{t('A transcrição foi corrigida. Refaça a análise para atualizar o resumo. As respostas anteriores foram preservadas.')}</p>{/if}
<nav class="linha"  aria-label={t('Revisão')}>
  <button aria-pressed={tab==='overview'} onclick={()=> tab='overview'}>{t('Resumo')}</button>
  <button aria-pressed={tab==='text'} onclick={()=> tab='text'}>{t('Transcrição')} · {lines.length}</button>
  <button aria-pressed={tab==='notes'} onclick={()=> tab='notes'}>{t('Notas')} · {data.notes.length}</button>
  <button aria-pressed={tab==='chat'} onclick={()=>tab='chat'}>{t('Conversa')}</button>
</nav>
{#if tab==='overview'}
  <article class="pilha resumo">
    <div class="linha">
      <h2 class="cresce">{s.meeting ? t('Resumo da reunião') : t('Guia de estudo')}</h2>
      {#if s.models.summary && !data.writing && lines.length}<button class="texto" onclick={()=>session.act('summarize')}>{data.summary ? t('Refazer análise') : t('Gerar análise')}</button>{/if}
    </div>
    {#if data.writing}<small role="status">{t('Analisando a transcrição…')}</small>{/if}
    {#if data.summary}<p class="lead">{data.summary}</p>
    {:else if !data.writing}
      {#if !lines.length || !s.models.summary}<p>{lines.length ? t('Transcrição disponível. Para gerar um resumo com IA, selecione Notas e resumos antes de abrir a sessão.') : t('Ainda não há falas confirmadas.')}</p>{/if}
      <button class="texto" onclick={()=>tab='text'}>{t('Ler transcrição')}</button>
    {/if}
  </article>
  {#each Object.entries(categories) as [kind,label]}
    {const rows = $derived(data.points?.filter(p=>p.kind===kind && data.lines[p.line]))}
    {#if rows?.length}
      <article class="pilha">
        <h2>{label} <small>· {rows.length}</small></h2>
        {#each rows as point}
          <div class="item">
            <button class="tempo" onclick={()=>jump(point.line)}>{clock(data.lines[point.line].at)}</button>
            {#if kind==='task'}
              {#key point}
                <AssistantTask {data} {point} {jump} />
              {/key}
            {:else if kind==='flashcard' && point.text.includes('→')}
              <details><summary>{point.text.split('→')[0]}</summary>{point.text.slice(point.text.indexOf('→')+1)}</details>
            {:else}<p>{point.text}</p>{/if}
          </div>
        {/each}
      </article>
    {/if}
  {/each}
{:else if tab==='chat'}
  <article class="pilha resumo">
    <h2>{s.can_suggest ? t('Pergunte sobre a sessão') : t('Busca local')}</h2>
    {#if s.record.group}
      {#key reviewKey}
        <AssistantMemory current={s.record} {sourcesChanged} bind:sessions {jump} {busy} />
      {/key}
    {/if}
    <form class="linha" onsubmit={e=>{e.preventDefault();void ask()}}>
      <input class="cresce" maxlength="1200" bind:value={question} aria-label={t('Pergunta')} placeholder={s.can_suggest ? t('O que ficou pendente e por quê?') : t('Buscar palavras nas falas')} />
      <button class="botao cheio" disabled={!question.trim() || data.card?.pending}>{s.can_suggest ? t('Perguntar') : t('Buscar')}</button>
    </form>
    {#if data.card?.pending}<small role="status">{t('Consultando fontes…')}</small>{/if}
    {#if s.record.id && s.can_suggest}<small>{t('Os trechos citados ficam salvos com a resposta nesta sessão.')}</small>{/if}
  </article>
  {#each [...data.chat ?? []].reverse() as turn}
    <article class="pilha">
      <h2>{turn.question}</h2>
      <AssistantAnswer reply={turn}>
        {#snippet source(ref, quote)}
          {#if ref.kind==='file'}
            <small class="arquivo">{t('Arquivo')} · {ref.path} · {ref.first}–{ref.last}</small>
          {:else}
            {const local = $derived(ref.session === s.record.id)}
            {const current = $derived(local ? data.lines[ref.line]?.text : citations[ref.session]?.[ref.line]?.text)}
            <button class="fonte" disabled={local ? !current : !available.has(ref.session)} onclick={()=>local ? jump(ref.line) : excerpt(ref.session,ref.line)}>
              <strong>{local ? t('Transcrição') : ref.title} · {clock(ref.at)}</strong>
              {local && quote ? t('Ver trecho') : current || t('Ver trecho')}
            </button>
            {#if quote && (local || current) && !current?.includes(quote)}
              <small>{t('O trecho citado não consta mais na transcrição atual.')}</small>
            {/if}
          {/if}
        {/snippet}
      </AssistantAnswer>
    </article>
  {/each}
{:else if tab==='text'}
  {#if s.record.audio}
    <details class="refazer">
      <summary>{t('Refazer transcrição com o áudio salvo')}</summary>
      <div class="pilha">
        <AssistantSpeech bind:speech />
        <small>{t('A nova cópia mantém as notas e o prazo original. O áudio, o resumo e a conversa continuam na sessão anterior. Gere uma nova análise quando quiser.')}</small>
        <button class="botao" disabled={busy || !!motor.progress || s.save_error} onclick={()=>{stop();void session.act({refine:{speech}})}}>{t('Criar nova transcrição')}</button>
      </div>
    </details>
  {/if}
  {#if s.models.translation && lines.length}
    <div class="linha">
      <select disabled={s.translating} aria-label={t('Traduzir legendas para')} bind:value={language}>
        {#each LANGS as lang}<option value={lang.code}>{lang.name}</option>{/each}
      </select>
      <button class="botao" onclick={()=>session.act({translate:{target:s.translating ? '' : language}})}>{s.translating ? t('Parar') : t('Traduzir transcrição')}</button>
      <small>{Object.keys(data.translations ?? {}).length} / {lines.filter(l=>l.kind!=='pause').length}</small>
    </div>
  {/if}
  <input type="search" bind:value={filter} aria-label={t('Pesquisar na transcrição')} placeholder={t('Pesquisar palavras ou horário')} />
  <article class="falas">
    {#each visible as line (line.id)}
      <div class={['fala',{destaque:selected===line.id}]} id={'utterance-'+line.id}>
        <button class="tempo" onclick={()=>jump(line.id)}>{clock(line.at)}</button>
        <div><small>{origin(line)}</small>
          {#if editing===line.id}
            <form class="pilha" onsubmit={e=>{e.preventDefault();void correct(line.id,draft)}}>
              <textarea rows="4" aria-label={t('Corrigir texto')} bind:value={draft} maxlength="5000" disabled={session.voiceBusy}></textarea>
              <div class="linha">
                <button class="botao" disabled={!draft.trim() || correctionBusy}>{t('Salvar')}</button>
                <button type="button" class="texto" disabled={session.voicePending} onclick={()=>editing=-1}>{t('Cancelar')}</button>
              </div>
            </form>
          {:else}
            <p>{line.text}</p>
            {#if line.kind!=='pause'}
              <button class="texto miudo" disabled={correctionBusy} onclick={()=>{editing=line.id;draft=line.text}}>{t('Corrigir texto')}</button>
              {#if data.originals?.[line.id]}
                <button class="texto miudo" disabled={correctionBusy} onclick={()=>correct(line.id,data.originals![line.id])}>{t('Restaurar original')}</button>
              {/if}
            {/if}
          {/if}
          {#if line.kind==='system' && s.record.voices}
            <AssistantVoice {session} line={line.id} />
          {/if}
          {#if line.translation}<p class="traducao" lang={line.translation.lang}>{line.translation.text}</p>{/if}
          {#if s.record.audio && line.kind!=='pause'}<button class="texto" onclick={()=>listen(line.id)}>{playing===line.id ? t('Parar') : t('Ouvir trecho')}</button>{/if}
        </div>
      </div>
    {:else}<p class="vazio">{t('Nenhum trecho encontrado.')}</p>{/each}
  </article>
{:else}
  <article class="pilha">
    {#each [...data.notes].sort((a,b)=>a.at-b.at) as item}
      <div class="linha"><button class="tempo" onclick={()=>jump(lines.findLast(l=>l.at<=item.at)?.id ?? 0)}>{clock(item.at)}</button><p>{item.text}</p></div>
    {:else}<small>{t('Nenhuma nota nesta sessão.')}</small>{/each}
    <form class="linha" onsubmit={e=>{e.preventDefault();const field=e.currentTarget.elements.namedItem('note') as HTMLInputElement; if(field.value.trim()) void session.act({mark:{text:field.value}});field.value=''}}>
      <input class="cresce" name="note" maxlength="2000" aria-label={t('Nota')} placeholder={t('Anote algo ou marque o momento atual')} />
      <button class="botao">{t('Anotar')}</button>
    </form>
  </article>
{/if}
<div class="linha exportar">
  <select aria-label={t('Formato')} bind:value={format}>
    {#each ['md','txt','pdf','srt'] as ext}<option value={ext}>{ext==='md'?'Markdown':ext.toUpperCase()}</option>{/each}
  </select>
  {#if format!=='srt'}<label class="linha cresce"><input type="checkbox" bind:checked={include} />{t('Incluir transcrição')}</label>{/if}
  <button class="botao" disabled={saving || session.voiceBusy} onclick={download}>{t('Exportar')}</button>
</div>

<style>
  .arquivo { font-family:monospace; overflow-wrap:anywhere; }
  .fonte { text-align:left; overflow-wrap:anywhere; padding:.65rem; color:var(--tinta); background:var(--papel); border:0; border-left:3px solid var(--acafrao); }
  .fonte:hover { text-decoration:underline; }
  nav { flex-wrap:wrap; gap:.25rem; border-bottom:1px solid var(--pauta); }
  nav button,.tempo { border:0; background:none; color:var(--tinta-3); padding:.65rem; border-bottom:3px solid transparent; }
  nav button[aria-pressed=true] { border-color:var(--acafrao); font-weight:700; color:var(--tinta); }
  nav button:hover { color:var(--acafrao-texto); }
  article { min-width:0; background:var(--folha); border:1px solid var(--pauta); border-radius:14px; padding:1.15rem; }
  .resumo { background:linear-gradient(130deg,color-mix(in srgb,var(--marca) 18%,var(--folha)),var(--folha) 55%); }
  .lead { font-family:var(--escrita); line-height:1.75; }
  p { overflow-wrap:anywhere; white-space:pre-wrap; }
  small { color:var(--tinta-3); }
  .tempo { font-variant-numeric:tabular-nums; color:var(--acafrao-texto); padding:.2rem; font-weight:600; }
  .tempo:hover { text-decoration:underline; }
  .falas { padding:0; max-height:55vh; overflow:auto; }
  summary { cursor:pointer; color:var(--tinta-3); }
  .refazer { padding:1rem; background:var(--folha); border:1px solid var(--pauta); border-radius:14px; }
  .refazer[open] summary { margin-bottom:.8rem; }
  .fala button { margin-right:.6rem; }
  .item { display:grid; grid-template-columns:auto 1fr; align-items:start; gap:.85rem; overflow-wrap:anywhere; }
  .fala { padding:1rem; display:grid; grid-template-columns:auto minmax(0,1fr); gap:1rem; align-items:start; }
  .fala+.fala { border-top:1px solid var(--pauta); }
  .traducao { border-left:2px solid var(--acafrao); padding-left:.65rem; margin-top:.5rem; }
  .destaque { background:color-mix(in srgb,var(--marca) 30%,var(--folha)); }
  .vazio { padding:1rem; }
  .exportar { margin-bottom:1rem; }
</style>
