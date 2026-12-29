<script lang="ts">
  import { saveFile } from '../lib/api'
  import type { Content, Point } from '../lib/assistant'
  import { calendarDate, taskFile, taskPreview, taskSources } from '../lib/assistant-task'
  import { clock, errorText, shortDate } from '../lib/format'
  import { t } from '../lib/texto'

  let { data, point, jump }: { data: Content; point: Point; jump: (line: number) => void } = $props()
  const sources = $derived(taskSources(data, point))
  let draft = $state({ title: '', owner: false, deadline: false, date: '' })
  let step = $state<'closed' | 'review' | 'preview'>('closed')
  let saving = $state(false)
  let message = $state('')
  let error = $state('')
  const preview = $derived(taskPreview(sources, draft))

  function review() {
    draft = { title: point.text, owner: false, deadline: false, date: calendarDate(sources?.deadline?.text ?? '') }
    step = 'review'
    message = error = ''
  }

  async function confirm() {
    if (step !== 'preview' || !preview || saving || data.revision === undefined) return
    saving = true
    error = ''
    try {
      if (await saveFile('Prosa.ics', taskFile(preview), data.revision)) {
        message = t('Arquivo salvo. Importe a tarefa no aplicativo de sua escolha.')
        step = 'closed'
      }
    } catch (e) { error = errorText(e) }
    finally { saving = false }
  }
</script>

<div class="task pilha">
  <p>{point.text}</p>
  {#if sources}
    {#if step === 'closed'}
      <small>
        {sources.owner ? t('Responsável') + ' · ' + sources.owner.text : t('Responsável não confirmado')}
        <br />
        {sources.deadline ? t('Prazo') + ' · ' + sources.deadline.text : t('Prazo não confirmado')}
      </small>
      <button class="texto" onclick={review}>{t('Revisar tarefa')}</button>
    {:else if step === 'review'}
      <small>{t('Confira a ação e marque apenas os dados que a fala confirma.')}</small>
      <button class="source" onclick={()=>jump(point.line)}>{clock(sources.action.at)} · {sources.action.text}</button>
      <label>{t('Título para exportação')}
        <input maxlength="800" bind:value={draft.title} />
      </label>
      {#each ['owner', 'deadline'] as key}
        {const field = $derived(key === 'owner' ? sources.owner : sources.deadline)}
        {#if field}
          <div>
            <label class="linha">
              {#if key === 'owner'}<input type="checkbox" bind:checked={draft.owner} />
              {:else}<input type="checkbox" bind:checked={draft.deadline} />{/if}
              {key === 'owner' ? t('Responsável') : t('Prazo')} · {field.text}
            </label>
            <button class="source" onclick={()=>jump(field.line)}>{clock(field.source.at)} · {field.source.text}</button>
          </div>
        {:else}
          <small>{key === 'owner' ? t('Responsável não confirmado') : t('Prazo não confirmado')}</small>
        {/if}
      {/each}
      {#if sources.deadline && draft.deadline}
        <label>{t('Data para o calendário (opcional)')}
          <input type="date" min="1000-01-01" max="9999-12-31" bind:value={draft.date} />
        </label>
        <small>{t('Sem data, o prazo aparece apenas na descrição.')}</small>
      {/if}
      <div class="linha">
        <button class="botao" disabled={!preview} onclick={()=>step='preview'}>{t('Ver prévia da tarefa')}</button>
        <button class="texto" onclick={()=>step='closed'}>{t('Cancelar')}</button>
      </div>
    {:else if preview}
      <strong>{t('Prévia da tarefa (.ics)')}</strong>
      <div class="preview">
        <strong>{preview.title}</strong>
        <p>{preview.description}</p>
        {#if preview.date}<p>{t('Data de vencimento')} · {shortDate(preview.date)} · {preview.date}</p>{/if}
      </div>
      <small>{t('O Prosa salva um arquivo local. A importação é manual e ninguém será notificado.')}</small>
      <div class="linha">
        <button class="botao cheio" disabled={saving} onclick={confirm}>{t('Confirmar e salvar .ics')}</button>
        <button class="texto" disabled={saving} onclick={()=>{step='review';error=''}}>{t('Voltar')}</button>
        <button class="texto" disabled={saving} onclick={()=>{step='closed';error=''}}>{t('Cancelar')}</button>
      </div>
    {/if}
    {#if message}<small role="status">{message}</small>{/if}
    {#if error}<small role="alert" class="erro">{error}</small>{/if}
  {/if}
</div>

<style>
  .task { min-width:0; gap:.6rem; overflow-wrap:anywhere; }
  .task > .texto { justify-self:start; align-self:flex-start; }
  .source { display:block; text-align:left; color:var(--acafrao-texto); white-space:pre-wrap; overflow-wrap:anywhere; }
  .source:hover { text-decoration:underline; }
  label:not(.linha) { display:grid; gap:.35rem; }
  input:not([type="checkbox"]) { min-width:0; width:100%; }
  .preview { padding:.75rem; border:1px solid var(--pauta); border-radius:.5rem; }
  p { white-space:pre-wrap; }
  small:not(.erro) { color:var(--tinta-3); }
</style>
