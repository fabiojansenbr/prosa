<script lang="ts">
  import { invoke } from '@tauri-apps/api/core'
  import type { Saved } from '../lib/assistente.svelte'
  import { clock } from '../lib/format'
  import { t } from '../lib/texto'

  let { open }: { open:(item:Saved, configure:boolean)=>void } = $props()
  let items = $state<Saved[]>([])
  let query = $state('')
  let group = $state('')
  let edit = $state<Saved>()
  let remove = $state(0)
  let error = $state('')
  let loading = $state(true)
  let revision = $state(0)
  const groups = $derived([...new Set([...items.map(i=>i.group),group].filter(Boolean))].sort())
  const visible = $derived(items.filter(i=>!group || i.group===group))

  $effect(()=>{
    const search = query.trim()
    void revision
    let active = true
    const timer = window.setTimeout(async()=>{
      loading=true
      try {
        const rows = await invoke<Saved[]>('assistant_library',{request:search ? {search:{query:search}} : 'list'})
        if (active) {items=rows;error=''}
      } catch(e){ if(active) error=String(e) }
      finally { if(active) loading=false }
    },search?220:0)
    return ()=>{active=false;clearTimeout(timer)}
  })
  async function update(request:unknown){
    try {
      await invoke('assistant_library',{request})
      remove=0
      edit=undefined
      revision++
    } catch(e){error=String(e)}
  }
</script>
<div class="linha">
  <input class="cresce" type="search" bind:value={query} placeholder={t('Buscar título, projeto ou conteúdo')} aria-label={t('Pesquisar na biblioteca')} />
  <select bind:value={group} aria-label={t('Projeto')}>
    <option value="">{t('Todos os projetos')}</option>
    {#each groups as name}<option value={name}>{name}</option>{/each}
  </select>
</div>
{#if error}<p class="erro" role="alert">{error}</p>{/if}
{#each visible as item (item.id)}
  <article class="pilha">
    {#if edit?.id===item.id}
      <div class="linha">
        <label class="cresce">{t('Título da sessão')}<input maxlength="140" bind:value={edit.title} /></label>
        <label class="cresce">{t('Projeto')}<input maxlength="90" bind:value={edit.group} /></label>
      </div>
      <div class="linha">
        <button class="botao cheio" disabled={!edit.title.trim()} onclick={()=>update({edit})}>{t('Salvar')}</button>
        <button class="texto" onclick={()=>edit=undefined}>{t('Cancelar')}</button>
      </div>
    {:else}
      <div class="linha">
        <small class="cresce">{new Date(item.created).toLocaleString()} · {clock(item.elapsed)}{item.audio ? ' · '+t('Áudio') : ''}</small>
        {#if item.group}<span>{item.group}</span>{/if}
      </div>
      <h2>{item.title}</h2>
      {#if item.interrupted}<small>{t('Sessão interrompida. Os trechos já salvos foram recuperados.')}</small>{/if}
      {#if item.days>0}<small>{t('Expira em {data}', {data:new Date(item.created+item.days*86400000).toLocaleDateString()})}</small>{/if}
      {#if remove===item.id}
        <div class="linha">
          <p>{t('Excluir a sessão, as notas e o áudio deste perfil?')}</p>
          <button class="botao perigo" onclick={()=>update({delete:{id:item.id}})}>{t('Excluir')}</button>
          <button class="texto" onclick={()=>remove=0}>{t('Cancelar')}</button>
        </div>
      {:else}
        <div class="linha">
          <button class="botao cheio" onclick={()=>open(item,false)}>{t('Abrir')}</button>
          <button class="botao" onclick={()=>open(item,true)}>{t('Abrir com IA')}</button>
          <div class="cresce"></div>
          <button class="texto" onclick={()=>{edit={...item};remove=0}}>{t('Editar')}</button>
          <button class="texto perigo" onclick={()=>{remove=item.id;edit=undefined}}>{t('Excluir')}</button>
        </div>
      {/if}
    {/if}
  </article>
{:else}{#if !loading && !error}
  <article class="vazio pilha">
    <h2>{query || group ? t('Nenhum trecho encontrado.') : t('Sua biblioteca está vazia')}</h2>
    <p>{t('As sessões salvas ficam aqui para você consultar quando quiser.')}</p>
  </article>
{/if}{/each}
<style>
  article { background:var(--folha); border:1px solid var(--pauta); padding:1.1rem; border-radius:14px; overflow-wrap:anywhere; }
  small,p { color:var(--tinta-3); }
  span { font-size:.85rem; padding:.25rem .65rem; border-radius:1rem; background:var(--marca); color:var(--sobre-marca); }
  label { display:grid; gap:.25rem; }
  select { max-width:48%; }
  .vazio { text-align:center; padding:3rem 1rem; }
</style>
