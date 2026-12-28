<script lang="ts" generics="K extends SttKind | LlmKind">
  import { previewBuild } from '../lib/tema.svelte'
  import { locale, t } from '../lib/texto'
  import Frase from './Frase.svelte'
  import type { Snippet } from 'svelte'
  import { call, type LlmKind, type SttKind } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { hasCredentials, isExposed, isLoopback, parseServer } from '../lib/address'
  import { errorText } from '../lib/format'
  import { langName, systemLang } from '../lib/langs'
  import { keySlot, needsKey, type Provider } from '../lib/providers'
  import Confirmar from './Confirmar.svelte'

  let { config = $bindable(), groups, test, local, simple = false }: {
    config: { kind: K; model: string; base_url: string; languages?: string[] }
    local?: Snippet
    simple?: boolean
    groups: { title: string; items: Provider<K>[] }[]
    test: 'test_stt' | 'test_llm'
  } = $props()
  const id = $props.id()

  type Cli = Awaited<ReturnType<typeof call<'cli_status'>>>
  let keys = $state<Record<string, boolean>>({})
  let clis = $state<Record<string, Cli>>({})
  let key = $state('')
  let changing = $state(false)
  let saving = $state(false)
  let testing = $state(false)
  type Result = { ok: boolean; text: string } | null
  let result = $state<Result>(null)
  // Modelo e endereço são de cada provedor; ir e voltar não pode perdê-los.
  const memory: Record<string, { model: string; base_url: string }> = {}

  const hasKey = (kind: string) => needsKey(kind) || kind === 'custom'
  const slot = (kind: string) => keySlot(kind, test === 'test_stt' ? 'stt' : 'llm')
  const url = $derived(config.kind === 'custom' ? config.base_url.trim() : '')
  // Endereço incompleto ou com senha fica só na tela: não pode ir para o arquivo de preferências.
  let draft = $state('')
  const server = $derived(config.kind === 'custom' || config.kind === 'ollama')
  const exposed = $derived(server && isExposed(config.base_url))
  const what = $derived(test === 'test_stt' ? t('o áudio') : t('o texto'))
  const withKey = $derived(test === 'test_stt' ? t('o áudio e a chave') : t('o texto e a chave'))
  const own = systemLang(globalThis.navigator?.language)
  let confirmKey = $state<Confirmar>()
  function address(value: string) {
    draft = !value.trim() || (parseServer(value) && !hasCredentials(value)) ? '' : value
    config.base_url = draft ? '' : value
  }
  const isCli = (kind: string) => kind.endsWith('_cli')
  const isLocal = (kind: string) => kind === 'local' || kind === 'ollama'

  async function check(kind: K) {
    try {
      if (isCli(kind)) clis[kind] = await call('cli_status', { kind: kind as LlmKind })
      else if (hasKey(kind)) keys[kind] = await call('has_key', { provider: slot(kind) })
    } catch (e) {
      result = { ok: false, text: errorText(e) }
    }
  }
  $effect(() => {
    for (const g of groups) for (const p of g.items) void check(p.kind)
  })
  // A chave de um servidor próprio só vale para o endereço em que foi guardada.
  $effect(() => {
    if (!url) return
    const kind = config.kind
    const timer = setTimeout(async () => {
      await app.flush()
      await check(kind)
    }, 400)
    return () => clearTimeout(timer)
  })

  function pick(kind: K) {
    memory[config.kind] = { model: config.model, base_url: config.base_url }
    config = { ...config, kind, ...(memory[kind] ?? { model: '', base_url: '' }) }
    key = draft = ''
    changing = false
    result = null
  }
  async function saveKey(kind: K, value: string) {
    saving = true
    result = null
    try {
      await app.flush()
      await call('set_key', { provider: slot(kind), key: value.trim() })
      key = ''
      changing = false
      await check(kind)
    } catch (e) {
      result = { ok: false, text: errorText(e) }
    }
    saving = false
  }
  async function run() {
    testing = true
    result = null
    const kind = config.kind
    const start = performance.now()
    let next: Result
    try {
      await app.flush()
      const text = await call(test)
      next = { ok: true, text: t('Respondeu em {tempo} s: “{texto}”', {
        tempo: ((performance.now() - start) / 1000).toLocaleString(locale(), { maximumFractionDigits: 1 }), texto: text,
      }) }
    } catch (e) {
      next = { ok: false, text: errorText(e) }
    }
    if (kind === config.kind) result = next
    testing = false
  }
  function note(kind: K): [string, boolean] {
    if (draft && config.kind === kind) return [t('falta o endereço'), false]
    if (isLocal(kind)) {
      const away = kind === 'ollama' && config.kind === kind && config.base_url.trim() && !isLoopback(config.base_url)
      return away ? [t('em outro computador'), false] : [t('sem internet'), true]
    }
    if (isCli(kind)) {
      const s = clis[kind]
      if (!s) return ['', true]
      if (!s.installed) return [t('não instalado'), false]
      return s.logged_in === false ? [t('falta entrar'), false] : [s.logged_in ? t('conectado') : t('instalado'), true]
    }
    if (kind in keys) return keys[kind] ? [t('chave guardada'), true] : [kind === 'custom' ? t('chave opcional') : t('sem chave'), false]
    return ['', true]
  }
</script>

{#each groups as g (g.title)}
  <fieldset>
    <legend class="miudo fraco">{g.title}</legend>
    {#each g.items as p (p.kind)}
      {const [status, good] = $derived(note(p.kind))}
      {const chosen = $derived(config.kind === p.kind)}
      <div class="item">
        <label class={{ chosen }}>
          <input type="radio" name={id} checked={chosen} onchange={() => pick(p.kind)} />
          <span class="nome">{p.name}</span>
          {#if p.plan}<small class="fraco plano">{p.plan}</small>{/if}
          <small class={{ fraco: !good, certo: good && !!status }}>{status}</small>
        </label>
        {#if chosen}
          <div class="detalhe">
            {#if p.note}<p class="miudo medio">{p.note}</p>{/if}
            {#if p.kind === 'custom' || p.kind === 'ollama'}
              <label class="campo"><span>{t('Endereço')}</span>
                <input type="url" spellcheck="false" bind:value={() => draft || config.base_url, address} aria-invalid={hasCredentials(draft)} aria-describedby="{id}-aviso"
                  placeholder={p.kind === 'ollama' ? 'http://localhost:11434' : t('https://servidor/v1')} /></label>
              <div id="{id}-aviso" role="status">
                {#if hasCredentials(draft)}<p class="erro miudo">{t('O Prosa não aceita endereço com usuário ou senha: tire o que vem antes de @.')}{#if p.kind === 'custom'} {t('A chave tem um campo só para ela.')}{/if}</p>
                {:else if draft}<p class="fraco miudo">{t('Escreva o endereço completo, a partir de http:// ou https://.')}</p>
                {:else if exposed}<p class="alerta miudo">
                  {#snippet alerta()}<strong>{t('Conexão sem criptografia.')}</strong>{/snippet}
                  <Frase texto={'{alerta} Com http://, quem estiver no caminho até esse servidor pode ler {dados}. Só use numa rede em que você confia; fora dela, use https://.'} partes={{ alerta }} valores={{ dados: p.kind === 'custom' ? withKey : what }} />
                </p>{/if}
              </div>
            {/if}
            {#if p.kind === 'custom' && !parseServer(url)}
              <p class="miudo fraco">{t('Preencha o endereço antes da chave: ela só é enviada para ele.')}</p>
            {:else if hasKey(p.kind)}
              {#if keys[p.kind] && !changing}
                <div class="linha">
                  <span>{previewBuild ? t('As chaves de API desta versão ficam na memória até sair do aplicativo.') : t('A chave está no cofre do sistema.')}</span>
                  <button class="texto" onclick={() => (changing = true)}>{t('Trocar')}</button>
                  <button class="texto perigo" disabled={saving} onclick={() => saveKey(p.kind, '')}>{t('Apagar')}</button>
                </div>
              {:else}
                <form class="linha" onsubmit={(e) => { e.preventDefault(); if (exposed) confirmKey?.ask(); else void saveKey(p.kind, key) }}>
                  <label class="so-leitor" for="{id}-chave">{t('Chave de {nome}', { nome: p.name })}</label>
                  <input id="{id}-chave" class="cresce" type="password" autocomplete="off" spellcheck="false" bind:value={key} placeholder={t('Colar a chave')} />
                  <button class="botao" disabled={!key.trim() || saving}>{saving ? t('Guardando…') : t('Guardar')}</button>
                  {#if changing}<button type="button" class="texto" onclick={() => { changing = false; key = '' }}>{t('Manter a atual')}</button>{/if}
                </form>
                <p class="miudo fraco">
                  {#if p.keys}<button class="texto" onclick={() => app.open(p.keys!)}>{t('Criar uma chave')}</button>&ensp;{/if}{previewBuild ? t('As chaves de API desta versão ficam na memória até sair do aplicativo.') : t('Vai para o cofre do sistema e não aparece mais aqui.')}{#if p.kind === 'custom'} {t('Se o endereço mudar, ela é pedida de novo.')}{/if}
                </p>
              {/if}
            {/if}
            {#if isCli(p.kind) && clis[p.kind]}
              {const s = $derived(clis[p.kind])}
              {#snippet comando()}<code>{p.login}</code>{/snippet}
              {#snippet caminho()}<code>{s.path ?? p.login}</code>{/snippet}
              <div class="linha">
                {#if !s.installed}
                  <span><Frase texto={'Instale o programa oficial e entre na sua conta com {comando}.'} partes={{ comando }} /></span>
                {:else if s.logged_in === false}
                  <span><Frase texto={'Falta entrar na conta: rode {comando} no terminal.'} partes={{ comando }} /></span>
                {:else}
                  <span class="caminho"><Frase texto={'Usa o login que já existe em {comando}.'} partes={{ comando: caminho }} /></span>
                {/if}
                <button class="texto" onclick={() => check(p.kind)}>{t('Verificar de novo')}</button>
              </div>
            {/if}
            {#if p.kind === 'local'}
              {@render local?.()}
              {#if !simple && config.languages}
                {const spoken = $derived(config.languages)}
                <div class="linha miudo idioma">
                  {#if spoken.length === 1}
                    <span class="medio">
                      {#snippet idioma()}<strong>{langName(spoken[0])}</strong>{/snippet}
                      <Frase texto={'Idioma fixo: {idioma}. Isso ajuda a evitar erros em frases curtas.'} partes={{ idioma }} />
                    </span>
                    <button class="texto miudo" onclick={() => (config.languages = [])}>{t('Detectar a cada ditado')}</button>
                  {:else}
                    <span class="medio">{t('Fala sempre no mesmo idioma? Fixá-lo ajuda a evitar erros em frases curtas. Se você mistura idiomas, deixe como está.')}</span>
                    {#if own}<button class="botao" onclick={() => (config.languages = [own])}>{t('Usar só {idioma}', { idioma: langName(own) })}</button>{/if}
                  {/if}
                </div>
              {/if}
            {:else}
              <label class="campo"><span>{t('Modelo')}</span>
                <input spellcheck="false" bind:value={config.model} placeholder={p.model || t('nome do modelo')} /></label>
            {/if}
            {#if p.kind !== 'local' || !simple}
              <div class="linha">
                <button class="botao" disabled={testing || !!draft} onclick={run}>{testing ? t('Testando…') : t('Testar')}</button>
                {#if result}<p class={['miudo resultado', { erro: !result.ok, certo: result.ok }]} role="status">{result.text}</p>{/if}
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
  </fieldset>
{/each}

<Confirmar bind:this={confirmKey} title={t('Guardar a chave mesmo sem criptografia?')} action={t('Guardar mesmo assim')} perigo={false}
  text={t('A chave e {dados} vão sem proteção até {servidor}. Quem estiver na mesma rede pode ler os dois e usar a sua chave.', { dados: what, servidor: parseServer(config.base_url)?.host ?? '' })} onconfirm={() => void saveKey(config.kind, key)} />

<style>
  fieldset { min-width: 0; margin: 0; padding: 0; border: 0; }
  legend { padding: 0 0 0.25rem; }
  .item { border-top: 1px solid var(--pauta); }
  .item > label { display: flex; align-items: center; gap: 0.65rem; min-height: 2.3rem; cursor: pointer; }
  .item > label:hover .nome { text-decoration: underline; text-decoration-color: var(--acafrao); text-decoration-thickness: 2px; text-underline-offset: 0.25em; }
  .item > label small:last-child { margin-left: auto; }
  .chosen .nome { font-weight: 650; }
  .detalhe { display: grid; gap: 0.6rem; padding: 0.2rem 0 1rem 1.7rem; }
  .campo { display: grid; grid-template-columns: 8.5rem minmax(0, 1fr); align-items: center; gap: 0.5rem; }
  .alerta { padding: 0.5rem 0.7rem; border-radius: 5px; background: var(--marca); color: var(--sobre-marca); }
  .resultado { flex: 1 1 12rem; overflow-wrap: anywhere; }
  code { font-family: var(--mono); font-size: 0.85em; overflow-wrap: anywhere; }
  @container pagina (max-width: 32rem) {
    .campo { grid-template-columns: minmax(0, 1fr); gap: 0.2rem; }
    .plano { display: none; }
  }
</style>
