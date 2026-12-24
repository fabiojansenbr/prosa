<script lang="ts" generics="K extends SttKind | LlmKind">
  import { call, type LlmKind, type SttKind } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/format'
  import { needsKey, type Provider } from '../lib/providers'

  let { config = $bindable(), groups, test }: {
    config: { kind: K; model: string; base_url: string; local_model_path?: string }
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
  const isCli = (kind: string) => kind.endsWith('_cli')
  const isLocal = (kind: string) => kind === 'local' || kind === 'ollama'

  async function check(kind: K) {
    try {
      if (isCli(kind)) clis[kind] = await call('cli_status', { kind: kind as LlmKind })
      else if (hasKey(kind)) keys[kind] = await call('has_key', { provider: kind })
    } catch (e) {
      result = { ok: false, text: errorText(e) }
    }
  }
  $effect(() => {
    for (const g of groups) for (const p of g.items) void check(p.kind)
  })

  function pick(kind: K) {
    memory[config.kind] = { model: config.model, base_url: config.base_url }
    config = { ...config, kind, ...(memory[kind] ?? { model: '', base_url: '' }) }
    key = ''
    changing = false
    result = null
  }
  async function saveKey(kind: K, value: string) {
    saving = true
    result = null
    try {
      await call('set_key', { provider: kind, key: value.trim() })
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
      next = { ok: true, text: `Respondeu em ${((performance.now() - start) / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s: “${text}”` }
    } catch (e) {
      next = { ok: false, text: errorText(e) }
    }
    if (kind === config.kind) result = next
    testing = false
  }
  function note(kind: K): [string, boolean] {
    if (isLocal(kind)) {
      const away = kind === 'ollama' && config.kind === kind && config.base_url && !/^https?:\/\/(localhost|127\.|\[::1\])/.test(config.base_url)
      return away ? ['em outro computador', false] : ['sem internet', true]
    }
    if (isCli(kind)) {
      const s = clis[kind]
      if (!s) return ['', true]
      if (!s.installed) return ['não instalado', false]
      return s.logged_in === false ? ['falta entrar', false] : [s.logged_in ? 'conectado' : 'instalado', true]
    }
    if (kind in keys) return keys[kind] ? ['chave guardada', true] : [kind === 'custom' ? 'chave opcional' : 'sem chave', false]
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
            {#if hasKey(p.kind)}
              {#if keys[p.kind] && !changing}
                <div class="linha">
                  <span>A chave está no cofre do sistema.</span>
                  <button class="texto" onclick={() => (changing = true)}>Trocar</button>
                  <button class="texto perigo" disabled={saving} onclick={() => saveKey(p.kind, '')}>Apagar</button>
                </div>
              {:else}
                <form class="linha" onsubmit={(e) => { e.preventDefault(); void saveKey(p.kind, key) }}>
                  <label class="so-leitor" for="{id}-chave">Chave de {p.name}</label>
                  <input id="{id}-chave" class="cresce" type="password" autocomplete="off" spellcheck="false" bind:value={key} placeholder="Colar a chave" />
                  <button class="botao" disabled={!key.trim() || saving}>{saving ? 'Guardando…' : 'Guardar'}</button>
                  {#if changing}<button type="button" class="texto" onclick={() => { changing = false; key = '' }}>Manter a atual</button>{/if}
                </form>
                <p class="miudo fraco">
                  {#if p.keys}<button class="texto" onclick={() => app.open(p.keys!)}>Criar uma chave</button>&ensp;{/if}Vai para o cofre do sistema e não aparece mais aqui.
                </p>
              {/if}
            {/if}
            {#if isCli(p.kind) && clis[p.kind]}
              {const s = $derived(clis[p.kind])}
              <div class="linha">
                {#if !s.installed}<span>Instale o programa oficial e entre na sua conta com <code>{p.login}</code>.</span>
                {:else if s.logged_in === false}<span>Falta entrar na conta: rode <code>{p.login}</code> no terminal.</span>
                {:else}<span class="caminho">Usa o login que já existe em <code>{s.path ?? p.login}</code>.</span>{/if}
                <button class="texto" onclick={() => check(p.kind)}>Verificar de novo</button>
              </div>
            {/if}
            {#if p.kind === 'local'}
              <label class="campo"><span>Arquivo do modelo</span>
                <input spellcheck="false" bind:value={config.local_model_path} placeholder="/caminho/ggml-{p.model}.bin" /></label>
              <p class="miudo fraco">Usa o whisper.cpp instalado aqui. Se houver um <code>whisper-server</code> aberto na porta 8080, ele é usado e o arquivo é dispensado.</p>
            {:else}
              <label class="campo"><span>Modelo</span>
                <input spellcheck="false" bind:value={config.model} placeholder={p.model || 'nome do modelo'} /></label>
            {/if}
            {#if p.kind === 'custom' || p.kind === 'ollama'}
              <label class="campo"><span>Endereço</span>
                <input type="url" spellcheck="false" bind:value={config.base_url} placeholder={p.kind === 'ollama' ? 'http://localhost:11434/v1' : 'https://servidor/v1'} /></label>
            {/if}
            <div class="linha">
              <button class="botao" disabled={testing} onclick={run}>{testing ? 'Testando…' : 'Testar'}</button>
              {#if result}<p class={['miudo resultado', { erro: !result.ok, certo: result.ok }]} role="status">{result.text}</p>{/if}
            </div>
          </div>
        {/if}
      </div>
    {/each}
  </fieldset>
{/each}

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
  .resultado { flex: 1 1 12rem; overflow-wrap: anywhere; }
  code { font-family: var(--mono); font-size: 0.85em; overflow-wrap: anywhere; }
  @container pagina (max-width: 32rem) {
    .campo { grid-template-columns: minmax(0, 1fr); gap: 0.2rem; }
    .plano { display: none; }
  }
</style>
