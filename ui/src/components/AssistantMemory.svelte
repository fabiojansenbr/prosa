<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import type { Saved } from '../lib/assistente.svelte'
  import { nextExpiry, restore, type Conflict, type Memory, type MemoryAction } from '../lib/assistant-memory'
  import { clock } from '../lib/format'
  import { locale, t } from '../lib/texto'

  let { current, sessions = $bindable(), jump, busy, sourcesChanged }: {
    current: Saved
    sessions: number[]
    jump: (line: number) => void
    busy: boolean
    sourcesChanged: (memory?: Memory) => void
  } = $props()

  let memory = $state<Memory>({ related: [], saved: [] })
  let days = $state(7)
  let pending = $state(false)
  let error = $state('')
  let conflicts = $state<Conflict[]>()
  const records = $derived(new Map([current, ...memory.related].map(item => [item.id, item])))
  const saved = $derived(new Map(memory.saved))
  let active = false
  let timer = 0
  let revision = 0
  const date = (time: number) => new Date(time).toLocaleString(locale())

  function schedule() {
    clearTimeout(timer)
    const next = nextExpiry(memory)
    if (!Number.isFinite(next)) return
    // Os prazos de 30 e 90 dias ultrapassam o limite de setTimeout.
    timer = window.setTimeout(() => {
      if (next > Date.now()) return schedule()
      sessions = []
      sourcesChanged()
      memory = { related: [], saved: [] }
      void update('inspect')
    }, Math.min(2_000_000_000, Math.max(0, next - Date.now())))
  }

  async function update(action: MemoryAction) {
    const attempt = ++revision
    pending = true
    error = ''
    try {
      const result = await invoke<Memory>('assistant_library', { request: { memory: { id: current.id, action } } })
      if (!active || attempt !== revision) return
      sourcesChanged(result)
      memory = result
      if (action === 'forget') sessions = []
      schedule()
    } catch (e) { if (active && attempt === revision) error = String(e) }
    finally { if (attempt === revision) pending = false }
  }
  onMount(() => {
    active = true
    void update('inspect')
    return () => {
      active = false
      clearTimeout(timer)
      sourcesChanged()
      sessions = []
    }
  })
  $effect(() => {
    void sessions.join(',')
    conflicts = undefined
  })
  async function compare() {
    pending = true
    error = ''
    const selection = sessions.join(',')
    try {
      const action = { compare: { sessions } }
      const result = await invoke<Conflict[]>('assistant_library', { request: { memory: { id: current.id, action } } })
      if (active && sessions.join(',') === selection) conflicts = result
    } catch (e) { error = String(e) }
    finally { pending = false }
  }
</script>

{#if error}<p role="alert" class="erro">{error}</p>{/if}
{#if memory.related.length || saved.size}
  <details>
    <summary>{t('Comparar com outras sessões')} · {sessions.length}/4</summary>
    <div class="pilha">
      <small>{t('Ao perguntar, a IA escolhida poderá receber trechos das sessões marcadas. A resposta ficará nesta conversa.')}</small>
      {#each memory.related as item (item.id)}
        <label class="linha">
          <input type="checkbox" bind:group={sessions} value={item.id}
            disabled={pending || busy || (sessions.length >= 4 && !sessions.includes(item.id))} />
          {item.title} · {date(item.created)}
          {#if saved.has(item.id)}<small>{t('Na memória')} · {t('Expira em {data}', { data: date(saved.get(item.id)!) })}</small>{/if}
        </label>
      {/each}
      <button class="botao" disabled={pending || busy || !sessions.length} onclick={compare}>{t('Comparar decisões neste dispositivo')}</button>
      {#if conflicts}
        <strong role="status">{conflicts.length ? t('Possíveis divergências') : t('Nenhuma divergência detectada pelos padrões locais.')}</strong>
        {#each conflicts as pair}
          <div class="par">
            {#each pair as ref}
              {const item = $derived(records.get(ref.session))}
              {#if item}
                <blockquote class="fonte">
                  <strong>{item.title} · {date(item.created)} · {clock(ref.at)}</strong>
                  {ref.text}
                  {#if current.id === ref.session}
                    <button class="texto" onclick={() => jump(ref.line)}>{t('Ver trecho')}</button>
                  {/if}
                </blockquote>
              {/if}
            {/each}
          </div>
        {/each}
      {/if}
      <div class="memoria pilha">
        <strong>{t('Memória do projeto')} · {current.group}</strong>
        <small>{t('Guarda apenas a seleção neste dispositivo. As sessões mantêm seus próprios prazos. Excluir a memória preserva as sessões e as conversas.')}</small>
        {#if saved.has(current.id)}
          <small>{current.title} · {t('Na memória')} · {t('Expira em {data}', { data: date(saved.get(current.id)!) })}</small>
        {/if}
        {#if saved.size}
          <div class="linha">
            <button class="botao" disabled={pending || busy || saved.size === Number(saved.has(current.id))}
              onclick={() => sessions = restore(memory, current, Date.now())}>{t('Marcar sessões da memória')}</button>
            <button class="texto perigo" disabled={pending || busy} onclick={() => update('forget')}>{t('Excluir memória do projeto')}</button>
          </div>
        {/if}
        {#if memory.related.length}
          <div class="linha">
            <select bind:value={days} aria-label={t('Prazo da memória')} disabled={pending}>
              {#each [7, 30, 90] as n}<option value={n}>{t('{n} dias', { n })}</option>{/each}
            </select>
            <button class="botao" disabled={pending || busy || !sessions.length} onclick={() => update({ save: { sessions, days } })}>
              {saved.size ? t('Substituir seleção salva') : t('Guardar seleção')}
            </button>
          </div>
        {/if}
      </div>
    </div>
  </details>
{/if}

<style>
  details { overflow-wrap:anywhere; }
  summary { cursor:pointer; color:var(--tinta-3); margin-bottom:.65rem; }
  small { color:var(--tinta-3); }
  .memoria { border-top:1px solid var(--pauta); padding-top:.75rem; }
  .par { display:grid; gap:.3rem; border-left:3px solid var(--acafrao); }
  .fonte { margin:0; display:grid; gap:.25rem; text-align:left; padding:.7rem; border:0; background:var(--papel); color:var(--tinta); }
  .fonte button { justify-self:start; }
</style>
