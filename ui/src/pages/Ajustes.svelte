<script lang="ts">
  import { language, t } from '../lib/texto'
  import Frase from '../components/Frase.svelte'
  import Atalhos from '../components/Atalhos.svelte'
  import Atualizacao from '../components/Atualizacao.svelte'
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
  import { glows, omarchy, previewBuild } from '../lib/tema.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const guide = { pt: 'INSTALACAO.md', en: 'INSTALL.md', es: 'INSTALACION.md' }
  const about = call('about').catch(() => null)
  let os = $state('')
  void about.then((info) => (os = info?.os ?? ''))
  let site = $state({ name: '', url: '' })
  let siteError = $state('')
  let resetting = $state(false)
  const shown = $derived(config.indicator === 'glow' && !glows ? 'pill' : config.indicator)
  const edges: ['top' | 'bottom', string][] = [['top', t('No alto da tela')], ['bottom', t('No pé da tela')]]
  const place = {
    get value() {
      return config.pill_free ? 'free' : config.pill_edge
    },
    set value(v: 'top' | 'bottom' | 'free') {
      config.pill_free = v === 'free'
      if (v !== 'free') config.pill_edge = v
    },
  }
  const looks = {
    glow: t('As bordas da tela se acendem e seguem a sua voz, com uma cor para cada modo. A cápsula mostra os idiomas, o tempo que falta no último minuto e os avisos e erros.'),
    pill: t('Uma cápsula pequena com a sua voz, numa cor para cada modo. Passe o mouse para encerrar, cancelar ou trocar o idioma.'),
    bar: t('Uma faixa larga, que também mostra o tempo e para onde vão o áudio e o texto.'),
  }

  async function resetVoice() {
    resetting = true
    try {
      await app.flush()
      await call('voice_profile_reset')
      app.say(t('Perfil de voz redefinido.'))
    } catch (e) {
      app.fail(e)
    } finally {
      resetting = false
    }
  }

  function addSite(e: SubmitEvent) {
    e.preventDefault()
    const url = site.url.trim()
    if (!/^https?:\/\/\S+$/.test(url)) return void (siteError = t('O endereço precisa começar com https:// e não ter espaços.'))
    config.sites.push({ name: site.name.trim(), url })
    site = { name: '', url: '' }
    siteError = ''
  }
</script>

<h1>{t('Ajustes')}</h1>

{#if !previewBuild}
<Secao title={t('Atalhos')} hint={t('Segure e fale, ou toque uma vez para começar e outra para encerrar.')}>
  <Atalhos bind:value={config.shortcuts} />
  {#if !config.shortcuts.dictate.length}
    <p class="erro" role="status">{t('Sem atalho para Ditar, nenhuma tecla inicia um ditado. Você ainda pode usar a bandeja.')}</p>
  {/if}
  <Omarchy />
</Secao>
{/if}

<Secao title={t('Idiomas que você fala')} hint={t('Ajuda a transcrição a não trocar de idioma.')}>
  <Idiomas bind:value={config.stt.languages} label={t('Idiomas que você fala')} />
  {#if !config.stt.languages.length}<p class="miudo medio">{t('Lista vazia: o idioma é detectado em cada ditado.')}</p>{/if}
  {#if config.stt.kind === 'local' && config.stt.languages.length !== 1}<p class="miudo medio">{t('Com um idioma só na lista, a transcrição neste computador fica mais rápida.')}</p>{/if}
</Secao>

<Secao title={t('Traduzir para')} hint={t('O primeiro é o padrão. Com mais de um idioma, dá para trocar enquanto grava.')}>
  <Idiomas bind:value={config.translate_targets} label={t('Traduzir para')} ordered min={1} />
</Secao>

<Secao title={t('Microfone')} hint={t('Só fica aberto enquanto você grava ou testa.')}>
  <Microfone bind:value={config.microphone} />
  <Chave bind:checked={config.whisper_boost} label={t('Reforçar fala baixa')} hint={t('Aumenta o volume quando você sussurra.')} />
  <Chave bind:checked={config.voice_profile} label={t('Adaptar à minha voz')}
    hint={t('Ajusta o ganho e a espera final ao seu ritmo e às suas pausas. O perfil de cada microfone fica só na memória e é apagado ao desligar esta opção.')} />
  {#if config.voice_profile}
    <button class="texto fim" disabled={resetting} onclick={resetVoice}>{t('Redefinir perfil de voz')}</button>
  {/if}
</Secao>

<Secao title={t('Gravação')}>
  <Chave bind:checked={config.sounds} label={t('Sons ao começar e encerrar')} />
  <Chave bind:checked={config.terminal_lines} label={t('Colar várias linhas no terminal')}
    hint={t('Desligado, um texto com mais de uma linha aparece num cartão, para você copiar. Ligue se o seu terminal só cola e espera o Enter; em alguns, cada linha seria executada.')} />
  <Chave bind:checked={config.mute_others} label={t('Silenciar outros apps enquanto gravo')} />
  <Numero bind:value={config.max_minutes} min={1} max={60} label={t('Limite por ditado')} unit={t('minutos')} />
  <p class="miudo fraco">{t('O último minuto é avisado na tela. No fim, o texto é entregue normalmente.')}</p>
</Secao>

<Secao title={t('Sites')} hint={t('Peça “procure tênis de corrida na Amazon” e a busca abre pronta.')}>
  <ul>
    {#each config.sites as s, i (s)}
      <li><strong>{s.name}</strong><span class="miudo medio">{s.url}</span>
        <button class="texto miudo" aria-label={t('Tirar {nome}', { nome: s.name })} onclick={() => config.sites.splice(i, 1)}>{t('Tirar')}</button></li>
    {/each}
  </ul>
  <form class="linha" onsubmit={addSite}>
    <input class="nome" aria-label={t('Nome do site')} placeholder={t('Nome')} bind:value={site.name} />
    <input class="cresce" aria-label={t('Endereço da busca')} placeholder={t('https://site.com/busca?q={q}')} spellcheck="false" bind:value={site.url} aria-invalid={!!siteError} oninput={() => (siteError = '')} />
    <button class="botao" disabled={!site.name.trim() || !site.url.trim()}>{t('Adicionar')}</button>
  </form>
  {#if siteError}<p class="erro miudo" role="alert">{siteError}</p>
  {:else}<p class="miudo fraco">{t('Ponha {q} no lugar da busca. Sem ele, o Prosa só abre o endereço.')}</p>{/if}
</Secao>

<Secao title={t('Aparência e início')}>
  <Interface bind:value={config.interface} />
  <Escolha bind:value={config.theme} label={t('Tema')} options={[['system', omarchy.found ? t('Como o Omarchy') : t('Como o sistema')], ['light', t('Papel claro')], ['dark', t('Papel escuro')]]} />
  {#if omarchy.found}<p class="miudo fraco">{config.theme === 'system' ? t('Usa as cores do tema ativo do Omarchy e muda junto com ele.') : t('Usa as cores do próprio Prosa, qualquer que seja o tema do Omarchy.')}</p>{/if}
  <div class="linha">
    <span>{t('Enquanto grava')}</span>
    <Escolha bind:value={() => shown, (v) => (config.indicator = v)} label={t('Enquanto grava')} options={[...(glows ? [['glow', t('Brilho nas bordas')] as [string, string]] : []), ['pill', t('Cápsula')], ['bar', t('Faixa')]]} />
  </div>
  <p class="miudo fraco">{looks[shown]}</p>
  <div class="linha">
    <span>{shown !== 'bar' ? t('Lugar da cápsula') : t('Lugar da faixa')}</span>
    {#if shown === 'bar'}<Escolha bind:value={config.strip_edge} label={t('Lugar da faixa')} options={edges} />
    {:else}<Escolha bind:value={place.value} label={t('Lugar da cápsula')} options={[...edges, ['free', t('Livre')]]} />{/if}
  </div>
  {#if shown !== 'bar' && config.pill_free}<p class="miudo fraco">{t('Arraste a cápsula enquanto grava. Ela volta a aparecer onde você a soltar.')}</p>{/if}
  {#if !previewBuild}<Chave bind:checked={config.autostart} label={t('Abrir o Prosa ao entrar no sistema')} />{/if}
  <button class="texto fim" onclick={() => (config.onboarded = false)}>{t('Rever as boas-vindas')}</button>
</Secao>

<Permissoes />

<Secao title={t('Privacidade')}>
  <p>
    {#snippet mudar()}<button class="texto" onclick={() => (app.page = 'modelos')}>{t('Mudar')}</button>{/snippet}
    <Frase texto={'Agora o áudio é transcrito {audio}, e o texto é revisado {texto}. {mudar}'} partes={{ mudar }} valores={{ audio: doneAt(sttWhere(config.stt)), texto: doneAt(llmWhere(config.llm)) }} />
  </p>
  <Chave bind:checked={config.send_app_context} label={t('Informar o app em foco à IA')} hint={t('Envia o nome do app e o título da janela, para ajustar o tom.')} />
  <p class="miudo medio">{wordsGoTo(config)} {t('O perfil de estilo também fica aqui e vai com o texto para quem revisa.')}</p>
  <p class="miudo medio">
    {#snippet aprender()}<button class="texto miudo" onclick={() => (app.page = 'estilo')}>{t('aprender o seu estilo')}</button>{/snippet}
    {#snippet escolher()}<button class="texto miudo" onclick={() => (app.page = 'historico')}>{t('Escolher o que fica guardado')}</button>{/snippet}
    {#if previewBuild}
      {t('As chaves de API desta versão ficam na memória até sair do aplicativo.')}
    {:else}
    <Frase texto={'O histórico não sai deste computador, salvo as transcrições usadas para {aprender}. As chaves ficam no cofre do sistema. {escolher}'} partes={{ aprender, escolher }} />
    {/if}
  </p>
</Secao>

{#if !previewBuild}<Atualizacao bind:mode={config.updates} os={os} />{/if}

<Secao title={t('Sobre')}>
  <p>Prosa {#await about then info}{info?.version ?? ''}{/await} {t('· Licença MIT')}</p>
  <div class="linha">
    <button class="texto" onclick={() => app.open(repo + '/blob/main/docs/' + guide[language()])}>{t('Guia')}</button>
    <button class="texto" onclick={() => app.open(repo + '/releases')}>{t('Ver versões novas')}</button>
    <button class="texto" onclick={() => app.report()}>{t('Relatar um problema')}</button>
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
