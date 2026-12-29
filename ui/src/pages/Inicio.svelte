<script lang="ts">
  import { n, t } from '../lib/texto'
  import Frase from '../components/Frase.svelte'
  import { onMount } from 'svelte'
  import Atualizacao from '../components/Atualizacao.svelte'
  import Compartilhar from '../components/Compartilhar.svelte'
  import Diagnostico from '../components/Diagnostico.svelte'
  import Estado from '../components/Estado.svelte'
  import Mapa from '../components/Mapa.svelte'
  import Permissoes from '../components/Permissoes.svelte'
  import Secao from '../components/Secao.svelte'
  import { call, on, type Config, type Entry, type Stats } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { DONE, errorText, hour, num, span } from '../lib/format'
  import { plain, withoutBold } from '../lib/markdown'
  import { needsKey, providerName } from '../lib/providers'
  import { comboLabel, SLOT } from '../lib/shortcuts'

  let { config = $bindable() }: { config: Config } = $props()
  let stats = $state.raw<Stats>()
  let recent = $state.raw<Entry[]>([])
  let error = $state('')
  let missing = $state<{ text: string } | null>(null)
  let share = $state<Compartilhar>()

  async function load() {
    error = ''
    try {
      const [s, h] = await Promise.all([call('stats'), call('history_list', { filter: 'all', query: '', offset: 0 })])
      stats = s
      recent = h.filter((e) => e.text).slice(0, 3)
    } catch (e) {
      error = errorText(e)
    }
  }
  async function checkSetup() {
    const { stt } = config
    if (needsKey(stt.kind) && !(await call('has_key', { provider: stt.kind })))
      missing = { text: t('Falta a chave de {provedor} para transcrever.', { provedor: providerName(stt.kind) }) }
  }
  onMount(() => {
    void load()
    void checkSetup().catch(() => {})
    let last = app.status.phase
    return on('state', (s) => {
      if (s.phase === 'idle' && last !== 'idle') void load()
      last = s.phase
    })
  })
  async function speed(e: Event & { currentTarget: HTMLInputElement }) {
    const n = Math.round(e.currentTarget.valueAsNumber)
    if (Number.isFinite(n)) config.typing_wpm = Math.min(200, Math.max(10, n))
    e.currentTarget.value = String(config.typing_wpm)
    await app.flush()
    await load()
  }
  const slots = ['dictate', 'ask', 'translate'] as const
</script>

<h1 class="so-leitor">{t('Início')}</h1>

<Permissoes warning />
<Atualizacao bind:mode={config.updates} banner />
{#if missing}
  <p class="falta"><span>{missing.text}</span> <button class="botao" onclick={() => (app.page = 'modelos')}>{t('Configurar')}</button></p>
{/if}

{#if !stats}
  <Estado loading={!error} {error} retry={load} />
{:else if !stats.words}
  <div class="vazio">
    <p class="escrita grande">{t('A página está em branco.')}</p>
    <p class="medio">
      {#snippet atalho()}<kbd>{comboLabel(config.shortcuts.dictate[0] ?? '') || t('o atalho de ditar')}</kbd>{/snippet}
      <Frase texto={'Clique em qualquer campo de texto, aperte {atalho} e fale.'} partes={{ atalho }} />
    </p>
    <button class="botao" onclick={() => (config.onboarded = false)}>{t('Praticar antes')}</button>
  </div>
{:else}
  <div class="topo">
    <div>
      <p class="medio">{t('Tempo poupado')}</p>
      <p class="escrita grande">{span(stats.saved_minutes)}</p>
    </div>
    <button class="botao" onclick={() => share?.show()}>{t('Fazer cartão')}</button>
  </div>
  <p class="conta">
    {#snippet velocidade()}<label><span class="so-leitor">{t('Sua velocidade de digitação')}</span><input type="number" min="10" max="200" value={config.typing_wpm} onchange={speed} /></label>{/snippet}
    <Frase texto={'{palavras} ÷ {velocidade} por minuto digitando − {tempo} falando'} partes={{ velocidade }} valores={{ palavras: n(stats.words, '{n} palavra', '{n} palavras'), tempo: span(stats.minutes) }} />
  </p>
  <dl>
    <div><dt>{t('Falando')}</dt><dd>{num(stats.avg_wpm)} <small>{t('palavras/min')}</small></dd></div>
    <div><dt>{t('Ditados')}</dt><dd>{num(stats.sessions)}</dd></div>
    <div><dt>{t('Dias com uso')}</dt><dd>{num(stats.active_days)}</dd></div>
    <div><dt>{t('Sequência')}</dt><dd>{num(stats.current_streak)} <small>{stats.current_streak === 1 ? t('dia, maior {recorde}', { recorde: num(stats.longest_streak) }) : t('dias, maior {recorde}', { recorde: num(stats.longest_streak) })}</small></dd></div>
  </dl>
  <Secao title={t('Atividade')} hint={t('Um quadrado por dia. Quanto mais forte a cor, mais palavras.')}><Mapa days={stats.heatmap} /></Secao>
  {#if recent.length}
    <Secao title={t('Últimos textos')}>
      <ul>
        {#each recent as e (e.id)}
          <li>
            <span class="miudo fraco numeros">{hour(e.created_at)}<br />{DONE[e.mode]}</span>
            <p class="escrita">{e.mode === 'ask' ? plain(e.text) : e.text}</p>
            <button class="texto miudo" aria-label={t('Copiar texto das {hora}', { hora: hour(e.created_at) })} onclick={() => app.copy(e.mode === 'ask' ? withoutBold(e.text) : e.text)}>{t('Copiar')}</button>
          </li>
        {/each}
      </ul>
      <button class="texto fim" onclick={() => (app.page = 'historico')}>{t('Ver o histórico')}</button>
    </Secao>
  {/if}
  <Compartilhar bind:this={share} {stats} />
{/if}

<Secao title={t('Atalhos')}>
  <div class="atalhos">
    {#each slots as s (s)}
      <span class="medio">{SLOT[s]}</span>
      <span>{#each config.shortcuts[s] as c (c)}<kbd>{comboLabel(c)}</kbd>{:else}<span class="fraco">{t('Sem atalho')}</span>{/each}</span>
    {/each}
  </div>
  <button class="texto fim" onclick={() => (app.page = 'ajustes')}>{t('Mudar atalhos')}</button>
</Secao>

<Diagnostico />

<style>
  .falta { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.5rem 1rem; margin-bottom: 1.5rem; padding: 0.6rem 0.9rem; border-radius: 5px; background: var(--marca); color: var(--sobre-marca); }
  .falta .botao { color: var(--tinta); }
  .topo { display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; }
  .grande { font-size: clamp(2.4rem, 9cqi, 4rem); font-weight: 480; line-height: 1.1; letter-spacing: -0.025em; }
  .conta { margin-top: 0.5rem; color: var(--tinta-2); }
  .conta input { width: 3.4rem; min-height: 1.6rem; padding: 0 0.3rem; text-align: center; appearance: textfield; }
  .conta input::-webkit-inner-spin-button { display: none; }
  dl { display: flex; flex-wrap: wrap; gap: 0.9rem 2.6rem; margin: 1.6rem 0 1.5rem; }
  dt { font-size: 0.87rem; color: var(--tinta-3); }
  dd { font-size: 1.3rem; font-weight: 600; }
  dd small { font-weight: 400; color: var(--tinta-2); }
  ul { list-style: none; }
  li { display: grid; grid-template-columns: 4.8rem minmax(0, 1fr) auto; gap: 0.9rem; align-items: start; padding: 0.7rem 0; border-bottom: 1px solid var(--pauta); }
  li:first-child { padding-top: 0; }
  li p { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .fim { justify-self: start; }
  .atalhos { display: grid; grid-template-columns: 6.5rem 1fr; gap: 0.5rem 1rem; align-items: center; }
  kbd { font: inherit; display: inline-block; margin-right: 0.4rem; padding: 0.1rem 0.55rem; border: 1px solid var(--borda); border-bottom-width: 2px; border-radius: 5px; background: var(--folha); }
  .vazio { display: grid; justify-items: start; gap: 0.9rem; padding: 1rem 0 2.5rem; }
</style>
