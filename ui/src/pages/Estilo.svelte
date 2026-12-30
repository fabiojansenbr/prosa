<script lang="ts">
  import { n, t } from '../lib/texto'
  import Frase from '../components/Frase.svelte'
  import { onMount } from 'svelte'
  import AtalhosTexto from '../components/AtalhosTexto.svelte'
  import Chave from '../components/Chave.svelte'
  import Confirmar from '../components/Confirmar.svelte'
  import Excecoes from '../components/Excecoes.svelte'
  import Estado from '../components/Estado.svelte'
  import Marcas from '../components/Marcas.svelte'
  import ModoDesenvolvedor from '../components/ModoDesenvolvedor.svelte'
  import Secao from '../components/Secao.svelte'
  import { call, on, type Commands, type Cleanup, type Config, type Tone } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText, llmWhere, whereText } from '../lib/format'
  import { providerName } from '../lib/providers'

  let { config = $bindable() }: { config: Config } = $props()
  let profile = $state.raw<ReturnType<Commands['style_get']>>()
  let error = $state('')
  let apps = $state.raw<string[]>([])
  let fresh = $state('')
  let forget: Confirmar
  const reviser = $derived(llmWhere(config.llm))

  const SAID = t('é então avisa a Bia que a entrega ficou pra terça não pra quarta de manhã')
  const LEVELS: { key: Cleanup; name: string; option: string; hint: string; text: string }[] = [
    { key: 'verbatim', name: t('Literal'), option: t('literal'), hint: t('A transcrição como veio, sem passar pela IA.'), text: SAID },
    { key: 'light', name: t('Leve'), option: t('leve'), hint: t('Pontua, tira vícios e respeita quando você se corrige.'), text: t('Avisa a Bia que a entrega ficou pra quarta de manhã.') },
    { key: 'full', name: t('Completa'), option: t('completa'), hint: t('Também ajusta frases, monta listas e separa parágrafos.'), text: t('Avise a Bia: a entrega ficou para quarta de manhã.') },
  ]
  const SHORT = [3, 5, 8, 12]
  const TONES: [Tone, string][] = [['auto', t('conforme o app')], ['casual', t('informal')], ['neutral', t('neutro')], ['formal', t('formal')], ['technical', t('técnico')]]
  const CATEGORY: Record<string, string> = { chat: t('Conversas'), email: t('E-mail'), code: t('Código'), docs: t('Documentos'), other: t('Outros apps') }

  async function load() {
    error = ''
    try {
      profile = await call('style_get')
    } catch (e) {
      error = errorText(e)
    }
  }
  onMount(() => {
    void load()
    call('history_list', { filter: 'all', query: '', offset: 0 })
      .then((list) => (apps = [...new Set(list.map((e) => e.app).filter(Boolean))]))
      .catch(() => {})
    return on('finished', load)
  })
  function add(e: SubmitEvent) {
    e.preventDefault()
    const name = fresh.trim().toLowerCase()
    if (!name) return
    if (config.app_rules.some((r) => r.app === name)) return void app.say(t('Já existe uma regra para {app}.', { app: name }))
    config.app_rules.push({ app: name, cleanup: null, tone: 'auto', note: '' })
    fresh = ''
  }
  async function reset() {
    try {
      await call('style_reset')
      await load()
      app.say(t('Perfil apagado. O Prosa recomeça do zero.'))
    } catch (e) {
      app.fail(e)
    }
  }
</script>

<h1>{t('Estilo')}</h1>

<Secao title={t('Revisão')} hint={t('Quanto a IA pode mexer no que você falou.')}>
  <div class="niveis" role="radiogroup" aria-label={t('Nível de revisão')}>
    {#each LEVELS as l (l.key)}
      <label class={{ atual: config.cleanup === l.key }}>
        <span class="linha"><input type="radio" name="nivel" value={l.key} bind:group={config.cleanup} /><strong class={{ marca: config.cleanup === l.key }}>{l.name}</strong></span>
        <span class="miudo medio">{l.hint}</span>
        <span class="escrita prova">{#if l.key === 'verbatim'}{l.text}{:else}<Marcas before={SAID} after={l.text} />{/if}</span>
      </label>
    {/each}
  </div>
  <Excecoes bind:config />
  {#if config.cleanup === 'light'}
    <Chave bind:checked={config.skip_ready} label={t('Pular a IA em frases prontas')}
      hint={t('Na revisão leve, entrega frases simples já pontuadas. Mantém a revisão se houver estilo aprendido, regra do aplicativo, correção de grafia ou mudança de ideia.')} />
  {/if}
  {#if config.cleanup !== 'verbatim'}
    <label class="curtos">{t('Entregar sem a IA')}
      <select bind:value={config.short_words}>
        <option value={0}>{t('nenhum ditado')}</option>
        {#each SHORT.includes(config.short_words) || !config.short_words ? SHORT : [config.short_words, ...SHORT] as limit (limit)}
          <option value={limit}>{t('ditados de até {total} palavras', { total: limit })}</option>
        {/each}
      </select>
    </label>
    <p class="miudo medio">
      {#snippet repetir()}<strong>{t('Repetir')}</strong>{/snippet}
      <Frase texto={'Até esse limite, o ditado sai como foi transcrito, sem revisão em nenhum aplicativo. A regra também vale ao usar {repetir} no Histórico. Traduzir e as perguntas comuns continuam usando a IA. Os comandos de edição são locais.'} partes={{ repetir }} />
    </p>
  {/if}
</Secao>

<Secao title={t('Código')}>
  <ModoDesenvolvedor bind:config />
</Secao>

<Secao title={t('Atalhos de texto')}>
  <AtalhosTexto shortWords={config.short_words} literal={config.cleanup === 'verbatim'} />
</Secao>

<Secao title={t('Edição por voz')} hint={t('Selecione um trecho e use o atalho Perguntar. O Prosa aplica a edição localmente após a transcrição.')}>
  <details>
    <summary>{t('Ver comandos de edição')}</summary>
    <div class="pilha">
      <p class="escrita">
        {t('Editar texto, apagar ontem')}<br />
        {t('Editar texto, substituir hoje por amanhã')}<br />
        {t('Editar texto, criar lista')}<br />
        {t('Editar texto, nova linha antes de depois')}<br />
        {t('Editar texto, desfazer')}
      </p>
      <p class="miudo medio">{t('O trecho a alterar precisa aparecer uma única vez. Para criar uma lista, separe os itens com ponto e vírgula ou quebras de linha. Para desfazer, selecione todo o resultado na mesma janela em até dois minutos.')}</p>
      <p class="miudo medio">{t('Não funciona em terminais ou quando o sistema não informa a seleção. O ditado comum continua escrevendo o que você diz.')}</p>
    </div>
  </details>
</Secao>

<Secao title={t('Por aplicativo')} hint={t('Vale quando o nome aparece no app em foco. A regra mais específica ganha.')}>
  {#if config.app_rules.length}
    <ul>
      {#each config.app_rules as rule, i (rule)}
        <li>
          <strong>{rule.app}</strong>
          <label>{t('Revisão')}
            <select bind:value={rule.cleanup}>
              <option value={null}>{t('a geral')}</option>
              {#each LEVELS as l (l.key)}<option value={l.key}>{l.option}</option>{/each}
            </select>
          </label>
          <label>{t('Tom')}
            <select bind:value={rule.tone}>{#each TONES as [k, name] (k)}<option value={k}>{name}</option>{/each}</select>
          </label>
          <button class="texto miudo tirar" aria-label={t('Tirar a regra de {nome}', { nome: rule.app })} onclick={() => {
            config.app_rules.splice(i, 1)
          }}>{t('Tirar')}</button>
          <input class="nota" aria-label={t('Instrução para {nome}', { nome: rule.app })} placeholder={t('Instrução extra, se precisar')} bind:value={rule.note} />
        </li>
      {/each}
    </ul>
  {/if}
  <form class="linha" onsubmit={add}>
    <input class="cresce" list="apps" aria-label={t('Nome do aplicativo')} placeholder={t('Nome do app, como slack')} bind:value={fresh} />
    <datalist id="apps">{#each apps as a (a)}<option value={a}></option>{/each}</datalist>
    <button class="botao" disabled={!fresh.trim()}>{t('Criar regra')}</button>
  </form>
</Secao>

<Secao title={t('Como você escreve')} hint={t('Perfil aprendido com os seus ditados. Fica guardado neste computador e vai junto com cada pedido de revisão.')}>
  <Chave bind:checked={config.learn_style} label={t('Aprender meu estilo')}
    hint={t('De tempos em tempos, até 20 ditados recentes do mesmo tipo de app vão, como você os falou, para a IA que revisa ({onde}). Ela descreve o seu jeito de escrever. Ditados no nível literal nunca vão.', {
      onde: reviser === 'local' ? t('{nome}, neste computador', { nome: providerName(config.llm.kind) }) : whereText(reviser),
    })} />
  {#if !profile || error}
    <Estado loading={!error} {error} retry={load} />
  {:else if !profile.profiles.length && !config.learn_style}
    <p class="medio">{t('Desligado, e nada foi aprendido.')}</p>
  {:else}
    <dl class={{ apagado: !config.learn_style }}>
      {#each profile.profiles as s (s.category)}
        <div><dt>{CATEGORY[s.category] ?? s.category}</dt><dd class="escrita">{s.text}</dd></div>
      {/each}
      {#if config.learn_style}
        {#each Object.entries(CATEGORY) as [key, label] (key)}
          {#if !profile.profiles.some((s) => s.category === key)}
            {const remaining = $derived(profile.remaining[key])}
            <div><dt>{label}</dt><dd class="medio">{remaining === 0 ? t('Já há ditados suficientes para a próxima análise.') : n(remaining, 'Falta {n} ditado revisado.', 'Faltam {n} ditados revisados.')}</dd></div>
          {/if}
        {/each}
      {/if}
    </dl>
    {#if !config.learn_style}<p class="miudo medio">{t('O perfil está guardado, mas não é usado.')}</p>{/if}
    {#if profile.profiles.length}<button class="texto perigo" onclick={() => forget.ask()}>{t('Esquecer meu estilo')}</button>{/if}
  {/if}
</Secao>

<Secao title={t('Formatação')}>
  <Chave bind:checked={config.cjk_latin_space} label={t('Espaço entre escrita asiática e latina')} hint={t('Ligado: 東京 Tower. Desligado: 東京Tower.')} />
</Secao>

<Confirmar bind:this={forget} title={t('Esquecer meu estilo?')} action={t('Esquecer')} onconfirm={reset}
  text={t('O perfil é apagado e não há como desfazer. Ele se forma de novo com os próximos ditados.')} />

<style>
  h1 { margin-bottom: 1.2rem; }
  .niveis { display: grid; }
  .niveis label { display: grid; gap: 0.25rem; padding: 0.7rem 0; border-bottom: 1px solid var(--pauta); cursor: pointer; }
  .niveis label:first-child { padding-top: 0; }
  .niveis label:last-child { border: 0; }
  .niveis label > :not(:first-child) { padding-left: 1.55rem; }
  .curtos { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; margin-top: 0.7rem; }
  .prova { font-size: 1.05rem; }
  ul { list-style: none; }
  li { display: grid; grid-template-columns: minmax(5rem, 1fr) auto auto auto; gap: 0.5rem 1rem; align-items: center; padding: 0.7rem 0; border-bottom: 1px solid var(--pauta); }
  li:first-child { padding-top: 0; }
  li strong { overflow-wrap: anywhere; }
  li label { display: flex; align-items: center; gap: 0.5rem; color: var(--tinta-2); }
  .nota { grid-column: 1 / -1; }
  dl { display: grid; gap: 0.9rem; }
  dt { font-size: 0.87rem; color: var(--tinta-3); }
  dd { font-size: 1.05rem; line-height: 1.55; max-width: 38rem; }
  .apagado dd { color: var(--tinta-3); }
  .perigo { justify-self: start; }
  @container pagina (max-width: 44rem) {
    li { grid-template-columns: minmax(0, 1fr) auto; }
    li label { justify-content: space-between; grid-column: 1 / -1; }
    li .tirar { grid-area: 1 / 2; }
  }
</style>
