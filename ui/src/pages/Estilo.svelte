<script lang="ts">
  import { onMount } from 'svelte'
  import Chave from '../components/Chave.svelte'
  import Confirmar from '../components/Confirmar.svelte'
  import Excecoes from '../components/Excecoes.svelte'
  import Estado from '../components/Estado.svelte'
  import Marcas from '../components/Marcas.svelte'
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

  const SAID = 'é então avisa a Bia que a entrega ficou pra terça não pra quarta de manhã'
  const LEVELS: { key: Cleanup; name: string; hint: string; text: string }[] = [
    { key: 'verbatim', name: 'Literal', hint: 'A transcrição como veio, sem passar pela IA.', text: SAID },
    { key: 'light', name: 'Leve', hint: 'Pontua, tira vícios e respeita quando você se corrige.', text: 'Avisa a Bia que a entrega ficou pra quarta de manhã.' },
    { key: 'full', name: 'Completa', hint: 'Também ajusta frases, monta listas e separa parágrafos.', text: 'Avise a Bia: a entrega ficou para quarta de manhã.' },
  ]
  const SHORT = [3, 5, 8, 12]
  const TONES: [Tone, string][] = [['auto', 'conforme o app'], ['casual', 'informal'], ['neutral', 'neutro'], ['formal', 'formal'], ['technical', 'técnico']]
  const CATEGORY: Record<string, string> = { chat: 'Conversas', email: 'E-mail', code: 'Código', docs: 'Documentos', other: 'Outros apps' }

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
    if (config.app_rules.some((r) => r.app === name)) return void app.say(`Já existe uma regra para ${name}.`)
    config.app_rules.push({ app: name, cleanup: null, tone: 'auto', note: '' })
    fresh = ''
  }
  async function reset() {
    try {
      await call('style_reset')
      await load()
      app.say('Perfil apagado. O Prosa recomeça do zero.')
    } catch (e) {
      app.fail(e)
    }
  }
</script>

<h1>Estilo</h1>

<Secao title="Revisão" hint="Quanto a IA pode mexer no que você falou.">
  <div class="niveis" role="radiogroup" aria-label="Nível de revisão">
    {#each LEVELS as l (l.key)}
      <label class={{ atual: config.cleanup === l.key }}>
        <span class="linha"><input type="radio" name="nivel" value={l.key} bind:group={config.cleanup} /><strong class={{ marca: config.cleanup === l.key }}>{l.name}</strong></span>
        <span class="miudo medio">{l.hint}</span>
        <span class="escrita prova">{#if l.key === 'verbatim'}{l.text}{:else}<Marcas before={SAID} after={l.text} />{/if}</span>
      </label>
    {/each}
  </div>
  <Excecoes bind:config />
  {#if config.cleanup !== 'verbatim'}
    <label class="curtos">Entregar sem a IA
      <select bind:value={config.short_words}>
        <option value={0}>nenhum ditado</option>
        {#each SHORT.includes(config.short_words) || !config.short_words ? SHORT : [config.short_words, ...SHORT] as n (n)}
          <option value={n}>ditados de até {n} palavras</option>
        {/each}
      </select>
    </label>
    <p class="miudo medio">Texto curto sai mais rápido, como foi transcrito. A IA ainda revisa se houver hesitação, correção no
      meio da fala ou um nome quase igual a um do dicionário, e nos apps com tom ou instrução próprios. No Histórico, <strong>Repetir</strong> sempre passa por ela.</p>
  {/if}
</Secao>

<Secao title="Por aplicativo" hint="Vale quando o nome aparece no app em foco. A regra mais específica ganha.">
  {#if config.app_rules.length}
    <ul>
      {#each config.app_rules as rule, i (rule)}
        <li>
          <strong>{rule.app}</strong>
          <label>Revisão
            <select bind:value={rule.cleanup}>
              <option value={null}>a geral</option>
              {#each LEVELS as l (l.key)}<option value={l.key}>{l.name.toLowerCase()}</option>{/each}
            </select>
          </label>
          <label>Tom
            <select bind:value={rule.tone}>{#each TONES as [k, name] (k)}<option value={k}>{name}</option>{/each}</select>
          </label>
          <button class="texto miudo tirar" aria-label="Tirar a regra de {rule.app}" onclick={() => {
            config.app_rules.splice(i, 1)
          }}>Tirar</button>
          <input class="nota" aria-label="Instrução para {rule.app}" placeholder="Instrução extra, se precisar" bind:value={rule.note} />
        </li>
      {/each}
    </ul>
  {/if}
  <form class="linha" onsubmit={add}>
    <input class="cresce" list="apps" aria-label="Nome do aplicativo" placeholder="Nome do app, como slack" bind:value={fresh} />
    <datalist id="apps">{#each apps as a (a)}<option value={a}></option>{/each}</datalist>
    <button class="botao" disabled={!fresh.trim()}>Criar regra</button>
  </form>
</Secao>

<Secao title="Como você escreve" hint="Perfil aprendido com os seus ditados. Fica guardado neste computador e vai junto com cada pedido de revisão.">
  <Chave bind:checked={config.learn_style} label="Aprender meu estilo"
    hint="De tempos em tempos, até 20 ditados recentes do mesmo tipo de app vão, como você os falou, para a IA que revisa ({reviser === 'local' ? `${providerName(config.llm.kind)}, neste computador` : whereText(reviser)}). Ela descreve o seu jeito de escrever. Ditados no nível literal nunca vão." />
  {#if !profile || error}
    <Estado loading={!error} {error} retry={load} />
  {:else if !profile.profiles.length && !config.learn_style}
    <p class="medio">Desligado, e nada foi aprendido.</p>
  {:else}
    <dl class={{ apagado: !config.learn_style }}>
      {#each profile.profiles as s (s.category)}
        <div><dt>{CATEGORY[s.category] ?? s.category}</dt><dd class="escrita">{s.text}</dd></div>
      {/each}
      {#if config.learn_style}
        {#each Object.entries(CATEGORY) as [key, label] (key)}
          {#if !profile.profiles.some((s) => s.category === key)}
            {const n = $derived(profile.remaining[key])}
            <div><dt>{label}</dt><dd class="medio">{n === 0 ? 'Já há ditados suficientes para a próxima análise.' : n === 1 ? 'Falta 1 ditado revisado.' : `Faltam ${n} ditados revisados.`}</dd></div>
          {/if}
        {/each}
      {/if}
    </dl>
    {#if !config.learn_style}<p class="miudo medio">O perfil está guardado, mas não é usado.</p>{/if}
    {#if profile.profiles.length}<button class="texto perigo" onclick={() => forget.ask()}>Esquecer meu estilo</button>{/if}
  {/if}
</Secao>

<Secao title="Formatação">
  <Chave bind:checked={config.cjk_latin_space} label="Espaço entre escrita asiática e latina" hint="Ligado: 東京 Tower. Desligado: 東京Tower." />
</Secao>

<Confirmar bind:this={forget} title="Esquecer meu estilo?" action="Esquecer" onconfirm={reset}
  text="O perfil é apagado e não há como desfazer. Ele se forma de novo com os próximos ditados." />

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
