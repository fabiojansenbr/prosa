<script lang="ts">
  import type { Assistant } from '../lib/assistente.svelte'
  import { t } from '../lib/texto'

  let { session, line }: { session: Assistant; line: number } = $props()
  const saved = $derived(session.content.speakers?.[line] ?? 0)
  const names = $derived(session.content.names)
  let selected = $derived(saved)
  let name = $derived(names?.[saved] ?? '')
  const pending = $derived(session.voiceBusy)

  async function assign(voice: number) {
    selected = voice
    await session.act({ speaker: { line, voice } })
    if (session.failure) selected = saved
  }

  async function rename() {
    if (!saved || saved !== selected || pending) return
    await session.act({ name: { voice: saved, name: name.trim() } })
    if (!session.failure) name = name.trim()
  }
</script>

<details>
  <summary>{t('Corrigir voz')}</summary>
  <div class="pilha">
    <label>{t('Voz só deste trecho')}
      <select value={selected} disabled={pending} onchange={e => assign(Number(e.currentTarget.value))}>
        <option value={0}>{t('Sem rótulo (sistema)')}</option>
        {#each [1,2,3,4,5,6,7,8] as n}
          <option value={n}>{t('Voz {n}', { n })}{names?.[n] ? ' · ' + names[n] : ''}</option>
        {/each}
      </select>
    </label>
    <small>{t('Se houver várias vozes no trecho, você pode deixá-lo sem rótulo.')}</small>
    {#if saved && saved === selected}
      <form class="linha" onsubmit={e => { e.preventDefault(); void rename() }}>
        <label>{t('Nome para esta voz')}
          <input maxlength="60" bind:value={name} disabled={pending} placeholder={t('Voz {n}', { n: saved })} />
        </label>
        <button class="botao" disabled={pending || name.trim() === (names?.[saved] ?? '')}>{t('Salvar nome')}</button>
      </form>
      <small>{t('O nome vale para todas as falas desta voz na sessão. Para removê-lo, salve o campo vazio.')}</small>
    {/if}
  </div>
</details>

<style>
  summary { cursor:pointer; color:var(--tinta-3); font-size:.85rem; margin:.25rem 0; }
  .pilha { gap:.5rem; padding:.5rem 0; }
  label { display:grid; gap:.25rem; min-width:0; font-size:.9rem; }
  select, input { min-width:0; max-width:100%; }
  small { color:var(--tinta-3); }
</style>
