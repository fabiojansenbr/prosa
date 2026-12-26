<script lang="ts">
  import Atalhos from '../components/Atalhos.svelte'
  import Chave from '../components/Chave.svelte'
  import Escolha from '../components/Escolha.svelte'
  import Idiomas from '../components/Idiomas.svelte'
  import Interface from '../components/Interface.svelte'
  import Microfone from '../components/Microfone.svelte'
  import Numero from '../components/Numero.svelte'
  import Omarchy from '../components/Omarchy.svelte'
  import Permissoes from '../components/Permissoes.svelte'
  import Secao from '../components/Secao.svelte'
  import { repo } from '../lib/sobre'
  import { call, type Config } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { doneAt, llmWhere, sttWhere, wordsGoTo } from '../lib/format'
  import { glows, omarchy } from '../lib/tema.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const about = call('about').catch(() => null)
  let site = $state({ name: '', url: '' })
  let siteError = $state('')
  const shown = $derived(config.indicator === 'glow' && !glows ? 'pill' : config.indicator)
  const edges: ['top' | 'bottom', string][] = [['top', 'No alto da tela'], ['bottom', 'No pé da tela']]
  const looks = {
    glow: 'As bordas da tela se acendem e seguem a sua voz, com uma cor para cada modo. A cápsula mostra os idiomas, o tempo que falta no último minuto e os avisos e erros.',
    pill: 'Uma cápsula pequena com a sua voz, numa cor para cada modo. Passe o mouse para encerrar, cancelar ou trocar o idioma.',
    bar: 'Uma faixa larga, que também mostra o tempo e para onde vão o áudio e o texto.',
  }

  function addSite(e: SubmitEvent) {
    e.preventDefault()
    const url = site.url.trim()
    if (!/^https?:\/\/\S+$/.test(url)) return void (siteError = 'O endereço precisa começar com https:// e não ter espaços.')
    config.sites.push({ name: site.name.trim(), url })
    site = { name: '', url: '' }
    siteError = ''
  }
</script>

<h1>Ajustes</h1>

<Secao title="Atalhos" hint="Segure e fale, ou toque uma vez para começar e outra para encerrar.">
  <Atalhos bind:value={config.shortcuts} />
  {#if !config.shortcuts.dictate.length}
    <p class="erro" role="status">Sem atalho para Ditar, nenhuma tecla inicia um ditado. Você ainda pode usar a bandeja.</p>
  {/if}
  <Omarchy />
</Secao>

<Secao title="Idiomas que você fala" hint="Ajuda a transcrição a não trocar de idioma.">
  <Idiomas bind:value={config.stt.languages} label="Idiomas que você fala" />
  {#if !config.stt.languages.length}<p class="miudo medio">Lista vazia: o idioma é detectado em cada ditado.</p>{/if}
  {#if config.stt.kind === 'local' && config.stt.languages.length !== 1}<p class="miudo medio">Com um idioma só na lista, a transcrição neste computador fica mais rápida.</p>{/if}
</Secao>

<Secao title="Traduzir para" hint="O primeiro é o padrão. Com mais de um idioma, dá para trocar enquanto grava.">
  <Idiomas bind:value={config.translate_targets} label="Traduzir para" ordered min={1} />
</Secao>

<Secao title="Microfone" hint="Só fica aberto enquanto você grava ou testa.">
  <Microfone bind:value={config.microphone} />
  <Chave bind:checked={config.whisper_boost} label="Reforçar fala baixa" hint="Aumenta o volume quando você sussurra." />
</Secao>

<Secao title="Gravação">
  <Chave bind:checked={config.sounds} label="Sons ao começar e encerrar" />
  <Chave bind:checked={config.terminal_lines} label="Colar várias linhas no terminal"
    hint="Desligado, um texto com mais de uma linha aparece num cartão, para você copiar. Ligue se o seu terminal só cola e espera o Enter; em alguns, cada linha seria executada." />
  <Chave bind:checked={config.mute_others} label="Silenciar outros apps enquanto gravo" />
  <Numero bind:value={config.max_minutes} min={1} max={60} label="Limite por ditado" unit="minutos" />
  <p class="miudo fraco">O último minuto é avisado na tela. No fim, o texto é entregue normalmente.</p>
</Secao>

<Secao title="Sites" hint="Peça “procure tênis de corrida na Amazon” e a busca abre pronta.">
  <ul>
    {#each config.sites as s, i (s)}
      <li><strong>{s.name}</strong><span class="miudo medio">{s.url}</span>
        <button class="texto miudo" aria-label="Tirar {s.name}" onclick={() => config.sites.splice(i, 1)}>Tirar</button></li>
    {/each}
  </ul>
  <form class="linha" onsubmit={addSite}>
    <input class="nome" aria-label="Nome do site" placeholder="Nome" bind:value={site.name} />
    <input class="cresce" aria-label="Endereço da busca" placeholder="https://site.com/busca?q=&#123;q&#125;" spellcheck="false" bind:value={site.url} aria-invalid={!!siteError} oninput={() => (siteError = '')} />
    <button class="botao" disabled={!site.name.trim() || !site.url.trim()}>Adicionar</button>
  </form>
  {#if siteError}<p class="erro miudo" role="alert">{siteError}</p>
  {:else}<p class="miudo fraco">Ponha &#123;q&#125; no lugar da busca. Sem ele, o Prosa só abre o endereço.</p>{/if}
</Secao>

<Secao title="Aparência e início">
  <Interface bind:value={config.interface} />
  <Escolha bind:value={config.theme} label="Tema" options={[['system', omarchy.found ? 'Como o Omarchy' : 'Como o sistema'], ['light', 'Papel claro'], ['dark', 'Papel escuro']]} />
  {#if omarchy.found}<p class="miudo fraco">{config.theme === 'system' ? 'Usa as cores do tema ativo do Omarchy e muda junto com ele.' : 'Usa as cores do próprio Prosa, qualquer que seja o tema do Omarchy.'}</p>{/if}
  <div class="linha">
    <span>Enquanto grava</span>
    <Escolha bind:value={() => shown, (v) => (config.indicator = v)} label="Enquanto grava" options={[...(glows ? [['glow', 'Brilho nas bordas'] as [string, string]] : []), ['pill', 'Cápsula'], ['bar', 'Faixa']]} />
  </div>
  <p class="miudo fraco">{looks[shown]}</p>
  <div class="linha">
    <span>{shown !== 'bar' ? 'Lugar da cápsula' : 'Lugar da faixa'}</span>
    {#if shown === 'bar'}<Escolha bind:value={config.strip_edge} label="Lugar da faixa" options={edges} />
    {:else}<Escolha bind:value={config.pill_edge} label="Lugar da cápsula" options={edges} />{/if}
  </div>
  <Chave bind:checked={config.autostart} label="Abrir o Prosa ao entrar no sistema" />
  <button class="texto fim" onclick={() => (config.onboarded = false)}>Rever as boas-vindas</button>
</Secao>

<Permissoes />

<Secao title="Privacidade">
  <p>Agora o áudio é transcrito {doneAt(sttWhere(config.stt))}, e o texto é revisado {doneAt(llmWhere(config.llm))}. <button class="texto" onclick={() => (app.page = 'modelos')}>Mudar</button></p>
  <Chave bind:checked={config.send_app_context} label="Informar o app em foco à IA" hint="Envia o nome do app e o título da janela, para ajustar o tom." />
  <p class="miudo medio">{wordsGoTo(config)} O perfil de estilo também fica aqui e vai com o texto para quem revisa.</p>
  <p class="miudo medio">O histórico não sai deste computador, salvo as transcrições usadas para <button class="texto miudo" onclick={() => (app.page = 'estilo')}>aprender o seu estilo</button>. As chaves ficam no cofre do sistema. <button class="texto miudo" onclick={() => (app.page = 'historico')}>Escolher o que fica guardado</button></p>
</Secao>

<Secao title="Sobre">
  <p>Prosa {#await about then info}{info?.version ?? ''}{/await} · Licença MIT</p>
  <div class="linha">
    <button class="texto" onclick={() => app.open(repo + '/blob/main/docs/INSTALACAO.md')}>Guia</button>
    <button class="texto" onclick={() => app.open(repo + '/releases')}>Ver versões novas</button>
    <button class="texto" onclick={() => app.report()}>Relatar um problema</button>
  </div>
</Secao>

<style>
  h1 { margin-bottom: 1.2rem; }
  ul { list-style: none; }
  li { display: grid; grid-template-columns: 7rem minmax(0, 1fr) auto; gap: 1rem; align-items: center; padding: 0.35rem 0; border-bottom: 1px solid var(--pauta); }
  li span { overflow-wrap: anywhere; }
  .nome { width: 7rem; }
  .fim { justify-self: start; }
</style>
