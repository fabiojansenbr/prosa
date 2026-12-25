<script lang="ts">
  import MotorLocal from '../components/MotorLocal.svelte'
  import Chave from '../components/Chave.svelte'
  import Excecoes from '../components/Excecoes.svelte'
  import Provedor from '../components/Provedor.svelte'
  import Secao from '../components/Secao.svelte'
  import type { Config } from '../lib/api'
  import { isCli, LLM, STT } from '../lib/providers'

  let { config = $bindable(), only }: { config: Config; only?: 'stt' | 'llm' } = $props()
  const stt = [
    { title: 'Neste computador: o áudio não sai daqui', items: STT.filter((p) => p.kind === 'local') },
    { title: 'Na nuvem, com a sua chave: o áudio vai para o provedor', items: STT.filter((p) => p.kind !== 'local') },
  ]
  const llm = [
    { title: 'Com a assinatura que você já paga', items: LLM.filter((p) => isCli(p.kind)) },
    { title: 'Com a sua chave', items: LLM.filter((p) => !isCli(p.kind) && p.kind !== 'ollama') },
    { title: 'Neste computador', items: LLM.filter((p) => p.kind === 'ollama') },
  ]
</script>

{#if !only}<h1>Modelos</h1>{/if}

{#if only !== 'llm'}
  <Secao title="Transcrição" hint="Transforma a fala em texto. É a única etapa que recebe o seu áudio.">
    <p class="nota"><strong>O áudio pode ficar aqui.</strong> Depois de baixar o modelo, a transcrição funciona sem internet. Na nuvem, a transcrição usa uma chave de API e pode ter custo à parte.</p>
    <Provedor bind:config={config.stt} groups={stt} test="test_stt" simple={!!only}>
      {#snippet local()}<MotorLocal bind:config simple={!!only} />{/snippet}
    </Provedor>
  </Secao>
{/if}

{#if only !== 'stt'}
  <Secao title="Revisão" hint="Pontua, corrige, traduz e responde. Recebe só o texto.">
    {#if config.cleanup === 'verbatim'}<p class="medio">Os ditados estão no nível literal e não passam por aqui. Perguntas e traduções passam.</p>{/if}
    <Excecoes bind:config />
    <Provedor bind:config={config.llm} groups={llm} test="test_llm" />
    <Chave bind:checked={config.llm.web_search} label="Buscar na web quando a pergunta pedir" hint="Vale para o modo Perguntar, nos provedores que oferecem busca." />
  </Secao>
{/if}

<style>
  h1 { margin-bottom: 1.2rem; }
  .nota { padding: 0.7rem 0.9rem; border-radius: 5px; background: var(--marca); color: var(--sobre-marca); }
</style>
