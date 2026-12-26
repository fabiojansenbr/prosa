<script lang="ts">
  import { onMount, tick } from 'svelte'
  import Atalhos from '../components/Atalhos.svelte'
  import Chave from '../components/Chave.svelte'
  import { motor } from '../lib/motor.svelte'
  import Interface from '../components/Interface.svelte'
  import MotorLocal from '../components/MotorLocal.svelte'
  import Microfone from '../components/Microfone.svelte'
  import Omarchy from '../components/Omarchy.svelte'
  import Secao from '../components/Secao.svelte'
  import { call, on, type Config, type Mode } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/format'
  import { comboLabel } from '../lib/shortcuts'
  import Modelos from './Modelos.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const STEPS = ['Começo', 'Transcrição', 'Revisão', 'Microfone', 'Atalhos', 'Prática'] as const
  const asked = Number(new URLSearchParams(location.search).get('passo'))
  let step = $state(asked >= 1 && asked <= STEPS.length ? asked - 1 : 0)
  let title = $state<HTMLElement>()
  let perms = $state.raw<{ microphone: boolean | null; accessibility: boolean | null }>()
  let permError = $state('')
  let done = $state<Record<Mode, boolean>>({ dictate: false, ask: false, translate: false })
  let mixed = $state<{ here: Mode; used: Mode }>()
  let boxes = $state<Record<Mode, string>>({
    dictate: '',
    ask: 'Venho por meio desta informar que a reunião que estava marcada para amanhã infelizmente não vai poder acontecer.',
    translate: '',
  })
  const TASKS: { mode: Mode; title: string; hint: string }[] = [
    { mode: 'dictate', title: 'Ditar', hint: 'Clique no campo, aperte o atalho e diga: “oi Bia, a gente se vê terça, não, quarta às nove”.' },
    { mode: 'ask', title: 'Perguntar', hint: 'Selecione o texto abaixo, aperte o atalho e diga: “deixa mais curto e direto”.' },
    { mode: 'translate', title: 'Traduzir', hint: 'Clique no campo, aperte o atalho e fale em português.' },
  ]

  // Um modelo que só saiu da memória volta com o próprio ditado, e isso não pode tirar os botões
  // de quem está gravando.
  const usable = $derived.by(() => {
    if (config.stt.kind !== 'local' || app.status.phase !== 'idle') return true
    const s = motor.status
    if (!s || s.opening || s.error || motor.progress) return false
    return s.ready || s.pending || !!config.stt.local_model_path.trim() || s.models.some((m) => m.chosen && m.installed)
  })

  async function go(n: number) {
    step = n
    await tick()
    title?.focus()
  }
  async function checkPerms() {
    permError = ''
    try {
      perms = await call('permissions')
    } catch (e) {
      permError = errorText(e)
    }
  }
  async function askPerms() {
    try {
      await call('request_permissions')
    } catch (e) {
      permError = errorText(e)
    }
    await checkPerms()
  }
  async function toggle(mode: Mode) {
    try {
      await call('toggle', { mode })
    } catch (e) {
      app.fail(e)
    }
  }
  onMount(() => {
    if (config.stt.kind === 'local') void motor.refresh()
    void checkPerms()
    window.addEventListener('focus', checkPerms)
    const off = on('finished', ({ mode }) => {
      done[mode] = true
      // Os atalhos são parecidos: quem ditou no campo de traduzir acharia que a tradução falhou.
      const here = TASKS.find((t) => document.activeElement?.id === `treino-${t.mode}`)?.mode
      mixed = here && here !== mode ? { here, used: mode } : undefined
    })
    return () => (off(), window.removeEventListener('focus', checkPerms))
  })
  const PERMS = [['microphone', 'Microfone', 'Para ouvir enquanto você grava.'], ['accessibility', 'Acessibilidade', 'Para escutar o atalho e colar o texto no app em foco.']] as const
</script>

<div class="livro">
  <nav aria-label="Etapas">
    <p class="escrita nome">Prosa</p>
    <ol>
      {#each STEPS as s, i (s)}
        <li><button aria-current={i === step ? 'step' : undefined} onclick={() => go(i)}><span class={{ marca: i === step }}>{s}</span></button></li>
      {/each}
    </ol>
  </nav>
  <main>
    <div class="folha">
      <h1 bind:this={title} tabindex="-1">
        {['Fale. O texto sai escrito.', 'Quem transcreve a sua fala', 'Quem revisa o texto', 'Microfone', 'Atalhos', 'Três exercícios curtos'][step]}
      </h1>
      {#if step === 0}
        <div class="abre">
          <Interface bind:value={config.interface} />
          <p>O Prosa escreve no campo em que o cursor estiver, em qualquer app. Tira os “é…”, entende quando você se corrige e pontua por você.</p>
          <dl>
            <div><dt>Sem conta</dt><dd>Nada para criar nem para assinar aqui.</dd></div>
            <div><dt>Você escolhe o destino</dt><dd>O áudio vai para o provedor que você escolher, ou não sai deste computador.</dd></div>
            <div><dt>Guardado aqui</dt><dd>Histórico, dicionário e estilo ficam nesta máquina. As palavras do dicionário também vão, com cada pedido, para quem transcreve e para quem revisa; o estilo, só para quem revisa.</dd></div>
          </dl>
        </div>
      {:else if step === 1}<Modelos bind:config only="stt" />
      {:else if step === 2}
        <Secao title="Ditados">
          <Chave bind:checked={() => config.cleanup !== 'verbatim', (on) => (config.cleanup = on ? 'full' : 'verbatim')}
            label="Revisar os meus ditados com IA"
            hint="Desligado, o texto sai como foi transcrito, sem chave nem internet. Perguntar e traduzir sempre usam a IA escolhida abaixo." />
        </Secao>
        <Modelos bind:config only="llm" />
      {:else if step === 3}
        {#if perms && (perms.microphone !== null || perms.accessibility !== null)}
          <Secao title="Permissões" hint="O sistema pede a sua autorização.">
            {#each PERMS as [key, name, why] (key)}
              {#if perms[key] !== null}
                <p><strong>{name}.</strong> {why} <span class={{ certo: perms[key], erro: !perms[key] }}>{perms[key] ? 'Autorizado' : 'Falta autorizar'}</span></p>
              {/if}
            {/each}
            {#if perms.microphone === false || perms.accessibility === false}<button class="botao fim" onclick={askPerms}>Autorizar</button>{/if}
          </Secao>
        {/if}
        {#if permError}<p class="erro" role="alert">{permError}</p>{/if}
        <Secao title="Qual usar" hint="Teste antes de seguir."><Microfone bind:value={config.microphone} /></Secao>
      {:else if step === 4}
        <Secao title="Para cada modo" hint="Segure e fale, ou toque uma vez para começar e outra para encerrar.">
          <Atalhos bind:value={config.shortcuts} />
          <Omarchy />
        </Secao>
      {:else if !usable}
        <div class="pilha">
          <p>A prática começa quando o modelo estiver pronto.</p>
          <MotorLocal bind:config simple />
          <div><button class="texto" onclick={() => go(1)}>Escolher outra transcrição</button></div>
        </div>
      {:else}
        {#each TASKS as t (t.mode)}
          {const live = $derived(app.status.phase === 'recording' && app.status.mode === t.mode)}
          <Secao title={t.title} hint={config.shortcuts[t.mode].map(comboLabel).join(' ou ')}>
            <label for="treino-{t.mode}">{t.hint}</label>
            <textarea id="treino-{t.mode}" class="escrita" rows="2" bind:value={boxes[t.mode]}></textarea>
            <div class="linha">
              <!-- O clique não pode tirar o foco do campo que vai receber o texto. -->
              <button class="botao" onmousedown={(e) => e.preventDefault()} onclick={() => toggle(t.mode)}>{live ? 'Encerrar' : 'Gravar sem o atalho'}</button>
              {#if done[t.mode]}<span class="certo" role="status">Feito</span>{/if}
            </div>
            {#if mixed?.here === t.mode}
              <p class="miudo" role="status">O atalho usado foi o de {TASKS.find((o) => o.mode === mixed?.used)?.title.toLowerCase()}. Para {t.title.toLowerCase()}, use {config.shortcuts[t.mode].map(comboLabel).join(' ou ') || 'o botão acima'}.</p>
            {/if}
          </Secao>
        {/each}
      {/if}
      <div class="linha passos">
        {#if step > 0}<button class="botao" onclick={() => go(step - 1)}>Voltar</button>{/if}
        {#if step < STEPS.length - 1}
          <button class="botao cheio" onclick={() => go(step + 1)}>Continuar</button>
          <button class="texto fraco" onclick={() => (config.onboarded = true)}>Pular tudo</button>
        {:else}<button class="botao cheio" onclick={() => (config.onboarded = true)}>Abrir o Prosa</button>{/if}
      </div>
    </div>
  </main>
</div>

<style>
  .livro { display: grid; grid-template-columns: 13rem minmax(0, 1fr); height: 100vh; }
  nav { padding: 1.6rem 1.25rem; border-right: 1px solid var(--pauta); overflow: auto; }
  .nome { font-size: 1.5rem; font-weight: 600; margin-bottom: 1.6rem; }
  ol { padding-left: 1.4rem; font-variant-numeric: tabular-nums; }
  li::marker { color: var(--tinta-3); }
  li button { width: 100%; padding: 0.35rem 0.2rem; border: 0; background: none; text-align: left; }
  li button:hover { text-decoration: underline; text-decoration-color: var(--acafrao); text-decoration-thickness: 2px; text-underline-offset: 0.25em; }
  [aria-current] { font-weight: 600; }
  main { overflow: auto; container: pagina / inline-size; }
  .folha { max-width: 54rem; padding: 2.6rem clamp(1.25rem, 5cqi, 3.5rem); }
  h1 { margin-bottom: 1.4rem; font-size: 1.9rem; }
  .abre { display: grid; gap: 1.6rem; max-width: 36rem; font-size: 1.08rem; }
  dl { display: grid; gap: 0.9rem; border-top: 1px solid var(--pauta); padding-top: 1.4rem; }
  dt { font-weight: 650; }
  dd { color: var(--tinta-2); }
  textarea { width: 100%; font-size: 1.05rem; line-height: 1.5; resize: vertical; }
  .passos { margin-top: 1.8rem; gap: 0.8rem; }
  .fim { justify-self: start; }
  @media (max-width: 44rem) {
    .livro { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    nav { padding: 0.6rem 1.25rem; border: 0; border-bottom: 1px solid var(--pauta); }
    .nome { display: none; }
    ol { display: flex; gap: 0.5rem; padding: 0; list-style: none; }
  }
</style>
