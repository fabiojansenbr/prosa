<script lang="ts">
  import { onDestroy } from 'svelte'
  import { call, type Calibration, type Config, type LocalModel } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText, num } from '../lib/format'
  import { motor } from '../lib/motor.svelte'
  import { n, t } from '../lib/texto'

  let { config = $bindable(), installed }: { config: Config; installed: LocalModel[] } = $props()
  const own = $derived(!!config.stt.local_model_path.trim())
  const idle = $derived(app.status.phase === 'idle' && !motor.status?.opening && !motor.status?.pending)
  let running = $state(false)
  let stopping = $state(false)
  let error = $state('')
  let results = $state.raw<Calibration[]>()
  let choice = $state(0)
  let sent = false
  let cancel: Promise<void> | undefined

  function start() {
    return motor.run(async () => {
      running = true
      results = undefined
      choice = 0
      error = ''
      try {
        // O motor precisa ler o arquivo e as escolhas mais recentes.
        await app.flush()
        if (stopping || app.config?.stt.kind !== 'local') return
        sent = true
        const rows = await call('local_calibrate')
        if (!stopping) results = rows
      } catch (e) {
        if (!stopping && (e as { kind?: string })?.kind !== 'cancelled') error = errorText(e)
      } finally {
        sent = false
        // Um cancelamento atrasado não pode atingir a próxima calibração.
        await cancel
        cancel = undefined
        running = stopping = false
      }
    })
  }

  function stop() {
    if (!running || stopping) return
    stopping = true
    if (sent) cancel = call('local_calibrate_cancel').catch(e => app.fail(e))
  }
  onDestroy(stop)

  function describe(row: Calibration) {
    const model = row.model ? installed.find(m => m.id === row.model)?.name ?? row.model : t('Arquivo próprio')
    const threads = row.threads ? n(row.threads, '{n} thread', '{n} threads') : t('Threads automáticas')
    return [model, row.name, threads, num(row.ms) + ' ms'].join(' · ')
  }

  function apply() {
    const row = results?.[choice]
    if (!row || config.stt.kind !== 'local') return
    config.stt = {
      ...config.stt,
      model: row.model || config.stt.model,
      local_device: row.device,
      local_threads: row.threads,
    }
    results = undefined
    void app.flush()
  }
</script>

<div class="pilha">
  <p class="miudo medio">{own
    ? t('Compare o desempenho do seu arquivo no processador e nas placas disponíveis.')
    : t('Compare os modelos instalados no processador e nas placas disponíveis, sem baixar arquivos.')}</p>
  {#if running}
    <div class="linha">
      <span role="status">{t('Medindo o tempo de transcrição…')}</span>
      <button class="texto" disabled={stopping} onclick={stop}>{stopping ? t('Cancelando…') : t('Cancelar calibração')}</button>
    </div>
  {:else}
    <div class="linha">
      <button class="botao" disabled={motor.busy || !idle || (!own && !installed.length)} onclick={start}>{t('Calibrar')}</button>
      {#if !own && !installed.length}<small class="fraco">{t('Instale um modelo ou escolha um arquivo para calibrar.')}</small>
      {:else if !idle}<small class="fraco">{t('Aguarde o motor ficar livre.')}</small>{/if}
    </div>
  {/if}
  {#if error}
    <p role="alert" class="erro">{error}</p>
  {:else if results?.length}
    <p class="miudo medio" role="status">{t('A primeira opção foi a mais rápida no teste. Um modelo mais rápido pode errar mais. Só muda quando você aplicar.')}</p>
    <label class="pilha">{t('Resultados da calibração')}
      <select bind:value={choice}>
        {#each results as row, i}<option value={i}>{describe(row)}</option>{/each}
      </select>
    </label>
    <div><button class="botao" disabled={motor.busy || !idle} onclick={apply}>{t('Aplicar configuração')}</button></div>
  {:else if results}
    <p role="status" class="medio">{t('Nenhuma configuração pôde ser medida.')}</p>
  {/if}
</div>
