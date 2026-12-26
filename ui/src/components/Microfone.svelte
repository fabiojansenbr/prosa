<script lang="ts">
  import { t } from '../lib/texto'
  import { onMount } from 'svelte'
  import { call, on } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText, loudness } from '../lib/format'
  import Traco from './Traco.svelte'

  let { value = $bindable() }: { value: string } = $props()
  const id = $props.id()
  let list = $state<{ id: string; name: string }[]>()
  let error = $state('')
  let testing = $state(false)
  let level = $state(0)
  let heard = $state(false)

  async function load() {
    error = ''
    try {
      list = await call('microphones')
    } catch (e) {
      error = errorText(e)
    }
  }
  async function test(on: boolean) {
    error = ''
    if (on) heard = false
    try {
      await call('mic_test', { on })
      testing = on
    } catch (e) {
      testing = false
      error = errorText(e)
    }
  }
  async function pick(e: Event & { currentTarget: HTMLSelectElement }) {
    value = e.currentTarget.value
    if (!testing) return
    // O teste precisa abrir o microfone novo, e o Rust o lê das preferências.
    await test(false)
    await app.flush()
    await test(true)
  }
  onMount(() => {
    void load()
    const offs = [
      on('devices', load),
      on('level', ({ rms }) => {
        level = loudness(rms)
        if (testing && level > 0.45) heard = true
      }),
      // O motor já encerrou o teste; a janela mostra o motivo.
      on('error', (e) => {
        if (e.kind === 'microphone') testing = false
      }),
    ]
    return () => {
      offs.forEach((off) => off())
      if (testing) void call('mic_test', { on: false }).catch(() => {})
    }
  })
</script>

<div class="pilha">
  <div class="linha">
    <label for={id} class="so-leitor">{t('Microfone')}</label>
    <select {id} class="cresce" {value} onchange={pick}>
      <option value="">{t('Padrão do sistema')}</option>
      {#each list ?? [] as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
      {#if value && list && !list.some((m) => m.id === value)}<option {value}>{t('{nome} (desconectado)', { nome: value })}</option>{/if}
    </select>
    <button class="botao" onclick={() => test(!testing)}>{testing ? t('Parar teste') : t('Testar')}</button>
  </div>
  {#if testing}
    <div class="medidor" role="meter" aria-label={t('Volume do microfone')} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(level * 100)}>
      <Traco {level} />
    </div>
    <p class={['miudo', { fraco: !heard, certo: heard }]} role="status">{heard ? t('Estou ouvindo bem.') : t('Fale algo. A linha deve abrir laços.')}</p>
  {/if}
  {#if list?.length === 0}<p class="erro miudo">{t('Nenhum microfone encontrado.')} <button class="texto" onclick={load}>{t('Procurar de novo')}</button></p>{/if}
  {#if error}<p class="erro miudo" role="alert">{error}</p>{/if}
</div>

<style>
  .linha { max-width: 30rem; }
  .medidor { height: 3.6rem; max-width: 30rem; }
</style>
