<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { call, type Commands, type TextSnippet } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/format'
  import { fold } from '../lib/langs'
  import { t } from '../lib/texto'
  import Confirmar from './Confirmar.svelte'

  let { shortWords, literal }: { shortWords: number; literal: boolean } = $props()
  let list = $state.raw<ReturnType<Commands['snippets_get']>>()
  let busy = $state(false)
  let error = $state('')
  let editing = $state<number>()
  let name = $state('')
  let text = $state('')
  let removing = $state(-1)
  let confirm: Confirmar
  let field = $state<HTMLInputElement>()
  let create = $state<HTMLButtonElement>()
  const key = (s: string) => fold(s.trim().replace(/\s+/g, ' '))
  const repeated = $derived(list?.items.some((item, i) => i !== editing && key(item.name) === key(name)))
  const invalid = $derived(!!name.trim() && !/^[\p{L}\p{N} ]+$/u.test(key(name)))
  const phrase = (name: string) => t('inserir meu atalho de texto {nome}', { nome: name })

  async function load() {
    busy = true
    error = ''
    try {
      list = await call('snippets_get')
    } catch (e) {
      error = errorText(e)
    } finally {
      busy = false
    }
  }
  onMount(() => { void load() })

  async function edit(i: number) {
    if (busy) return
    const item = list?.items[i]
    name = item?.name ?? ''
    text = item?.text ?? ''
    editing = i
    await tick()
    field?.focus()
  }

  async function close() {
    editing = undefined
    text = name = ''
    await tick()
    create?.focus()
  }

  async function save(items: TextSnippet[], removed: boolean) {
    if (!list || busy) return
    busy = true
    try {
      list = await call('snippets_set', { revision: list.revision, items })
      app.say(removed ? t('Atalho de texto apagado.') : t('Atalho de texto salvo.'))
      busy = false
      await close()
    } catch (e) {
      app.fail(e)
    } finally {
      busy = false
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault()
    if (!list || editing === undefined || repeated || invalid || !name.trim() || !text.trim()) return
    const items = [...list.items]
    items[editing] = { name: name.trim().replace(/\s+/g, ' '), text }
    void save(items, false)
  }

  function remove() {
    if (list && removing >= 0) void save(list.items.filter((_, i) => i !== removing), true)
  }
</script>

<p class="miudo medio">{t('Guarde uma assinatura, um endereço, uma resposta ou um link. Diga “{frase}” para inserir o texto sem revisão por IA.', { frase: phrase(t('assinatura')) })}</p>
<p class="miudo medio">{t('Os textos ficam neste computador e seguem a retenção do histórico quando usados. Links são inseridos como texto. Atalhos não funcionam em terminais nem no modo Literal.')}</p>
{#if literal || shortWords >= 6}
  <p class="miudo aviso">{t('Use revisão Leve ou Completa e diga mais palavras que o limite de “Entregar sem a IA”.')}</p>
{/if}
{#if error}
  <p class="erro" role="alert">{error} <button class="texto" onclick={load}>{t('Tentar de novo')}</button></p>
{:else if list}
  {#each list.items as item, i (item.name)}
    <div class="linha">
      <span class="cresce fala">{phrase(item.name)}</span>
      <button class="texto miudo" disabled={busy || editing !== undefined} aria-label={t('Editar atalho {nome}', { nome: item.name })} onclick={() => edit(i)}>{t('Editar')}</button>
      <button class="texto miudo perigo" disabled={busy || editing !== undefined} aria-label={t('Apagar atalho {nome}', { nome: item.name })}
        onclick={() => { removing = i; confirm.ask() }}>{t('Apagar')}</button>
    </div>
  {/each}
  {#if editing !== undefined}
    <form class="pilha" onsubmit={submit}>
      <label>{t('Nome do atalho')}<input bind:this={field} bind:value={name} required maxlength="64" disabled={busy} aria-invalid={!!repeated || invalid} /></label>
      {#if repeated}
        <p class="erro miudo" role="alert">{t('Já existe um atalho de texto com esse nome.')}</p>
      {:else if invalid}
        <p class="erro miudo" role="alert">{t('Use apenas letras, números e espaços no nome.')}</p>
      {:else if name.trim()}
        <p class="miudo medio">{t('Diga “{frase}”.', { frase: phrase(name.trim()) })}</p>
      {/if}
      <label>{t('Texto do atalho')}<textarea rows="4" bind:value={text} maxlength="4000" required disabled={busy}></textarea></label>
      <div class="linha">
        <button class="botao" disabled={busy || !name.trim() || !text.trim() || repeated || invalid}>{t('Salvar atalho')}</button>
        <button class="texto" type="button" disabled={busy} onclick={close}>{t('Cancelar')}</button>
      </div>
    </form>
  {:else}
    <div><button bind:this={create} class="botao" disabled={busy || list.items.length >= 100} onclick={() => edit(list!.items.length)}>{t('Novo atalho de texto')}</button></div>
    {#if list.items.length >= 100}<p class="miudo medio">{t('Você atingiu o limite de 100 atalhos de texto.')}</p>{/if}
  {/if}
{/if}
<Confirmar bind:this={confirm} title={t('Apagar atalho de texto?')}
  text={t('O atalho “{nome}” será apagado. Os ditados anteriores serão mantidos.', { nome: list?.items[removing]?.name ?? '' })}
  action={t('Apagar atalho')} onconfirm={remove} />

<style>
  label { display: grid; gap: 0.35rem; }
  textarea { resize: vertical; }
  .fala { min-width: 0; overflow-wrap: anywhere; }
  .aviso { border-left: 3px solid var(--acafrao); padding-left: 0.8rem; }
</style>
