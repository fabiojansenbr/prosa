<script lang="ts">
  import { onMount } from 'svelte'
  import { call, on, type Diagnostics } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText, num } from '../lib/format'
  import { bytes } from '../lib/local'
  import { locale, t } from '../lib/texto'
  import Confirmar from './Confirmar.svelte'
  import Estado from './Estado.svelte'
  import Secao from './Secao.svelte'

  const id = $props.id()
  const stages = [
    ['opening', t('Abertura do microfone')],
    ['transcription', t('Transcrição')],
    ['review', t('Revisão com IA')],
    ['paste', t('Colagem')],
    ['total', t('Total após parar')],
  ] as const
  const decimal = new Intl.NumberFormat(locale(), { maximumFractionDigits: 2 })
  const ms = (value: number | null) => value === null ? '—' : decimal.format(value) + ' ms'
  const unavailable = t('Indisponível')

  let open = $state(false)
  let clearing = $state(false)
  let data = $state.raw<Diagnostics>()
  let error = $state('')
  let confirm = $state<Confirmar>()
  let turn = 0

  async function load() {
    if (!open || clearing) return
    const mine = ++turn
    error = ''
    try {
      const next = await call('diagnostics')
      if (mine === turn) data = next
    } catch (e) {
      if (mine === turn) error = errorText(e)
    }
  }

  function toggle() {
    open = !open
    if (open) void load()
    else {
      turn++
      data = undefined
    }
  }

  async function clear() {
    // Invalida inclusive a leitura que pode voltar depois da limpeza.
    turn++
    clearing = true
    try {
      await call('diagnostics_clear')
      data = undefined
      app.say(t('Medições apagadas.'))
    } catch (e) {
      app.fail(e)
    } finally {
      clearing = false
      void load()
    }
  }

  onMount(() => {
    let last = app.status.phase
    const offs = [
      on('history', load),
      on('diagnostics-changed', load),
      on('state', (s) => {
        if (s.phase === 'idle' && last !== 'idle') void load()
        last = s.phase
      }),
    ]
    return () => {
      open = false
      turn++
      offs.forEach((off) => off())
    }
  })
</script>

<Secao title={t('Diagnóstico')} hint={t('Até os 100 últimos ditados colados nesta sessão. As medições ficam só na memória deste computador.')}>
  <button class="texto" aria-expanded={open} aria-controls={id} onclick={toggle}>{open ? t('Ocultar medições') : t('Ver medições')}</button>
  <div {id} hidden={!open}>
    {#if error || !data}
      <Estado loading={!error} {error} retry={load} />
    {:else}
      <div class="pilha">
        {#if data.total.count}
          <div class="tabela">
            <table class="numeros miudo">
              <caption class="so-leitor">{t('Tempos do ditado')}</caption>
              <thead><tr><th scope="col">{t('Etapa')}</th><th scope="col">{t('Amostras')}</th><th scope="col">{t('Mediana')}</th><th scope="col">{t('P95')}</th></tr></thead>
              <tbody>
                {#each stages as [key, name]}
                  <tr><th scope="row">{name}</th><td>{num(data[key].count)}</td><td>{ms(data[key].median_ms)}</td><td>{ms(data[key].p95_ms)}</td></tr>
                {/each}
              </tbody>
            </table>
          </div>
          <p class="miudo fraco">{t('O P95 é o tempo em que pelo menos 95% das amostras terminaram. A transcrição mede a espera pelo texto. O total vai do pedido de parada até a colagem.')}</p>
        {:else}
          <p class="medio">{t('Ainda não há medições de ditado.')}</p>
        {/if}
        <dl class="numeros">
          <div><dt>{t('Sinal do último ditado')}</dt><dd>{data.signal_db === null ? unavailable : decimal.format(data.signal_db) + ' dBFS'}</dd></div>
          <div><dt>{t('Ditados observados com correção de grafia')}</dt><dd>{data.observed ? t('{corrigidos} de {observados}', { corrigidos: num(data.corrected), observados: num(data.observed) }) : unavailable}</dd></div>
          <div><dt>{t('RAM em uso pelo Prosa')}</dt><dd>{data.ram_bytes === null ? unavailable : bytes(data.ram_bytes)}</dd></div>
          <div><dt>{t('Dispositivo local em uso')}</dt><dd>{data.device ?? unavailable}</dd></div>
          <div><dt>{t('Memória de vídeo dedicada (total)')}</dt><dd>{data.vram_bytes === null ? unavailable : bytes(data.vram_bytes)}</dd></div>
        </dl>
        <button class="texto perigo miudo" disabled={clearing || !data.total.count} onclick={() => confirm?.ask()}>{t('Apagar medições')}</button>
      </div>
    {/if}
  </div>
</Secao>

<Confirmar bind:this={confirm} title={t('Apagar as medições desta sessão?')} action={t('Apagar')} onconfirm={clear}
  text={t('O histórico, o dicionário e as estatísticas de uso serão mantidos.')} />

<style>
  button { justify-self: start; }
  .tabela { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; }
  th, td { text-align: right; padding: 0.4rem 0 0.4rem 0.65rem; border-bottom: 1px solid var(--pauta); }
  th:first-child { text-align: left; padding-left: 0; }
  tbody th { font-weight: 400; }
  td { white-space: nowrap; }
  tbody tr:last-child > * { font-weight: 650; }
  dl { display: grid; gap: 0.4rem; }
  dl div { display: flex; justify-content: space-between; flex-wrap: wrap; gap: 0.1rem 1rem; }
  dt { color: var(--tinta-2); }
  dd { font-weight: 550; overflow-wrap: anywhere; }
</style>
