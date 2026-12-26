<script lang="ts">
  import { t } from '../lib/texto'
  import Frase from '../components/Frase.svelte'
  import MotorLocal from '../components/MotorLocal.svelte'
  import Chave from '../components/Chave.svelte'
  import Excecoes from '../components/Excecoes.svelte'
  import Provedor from '../components/Provedor.svelte'
  import Secao from '../components/Secao.svelte'
  import type { Config } from '../lib/api'
  import { isCli, LLM, STT } from '../lib/providers'

  let { config = $bindable(), only }: { config: Config; only?: 'stt' | 'llm' } = $props()
  const stt = [
    { title: t('Neste computador: o áudio não sai daqui'), items: STT.filter((p) => p.kind === 'local') },
    { title: t('Na nuvem, com a sua chave: o áudio vai para o provedor'), items: STT.filter((p) => p.kind !== 'local') },
  ]
  const llm = [
    { title: t('Com a assinatura que você já paga'), items: LLM.filter((p) => isCli(p.kind)) },
    { title: t('Com a sua chave'), items: LLM.filter((p) => !isCli(p.kind) && p.kind !== 'ollama') },
    { title: t('Neste computador'), items: LLM.filter((p) => p.kind === 'ollama') },
  ]
</script>

{#if !only}<h1>{t('Modelos')}</h1>{/if}

{#if only !== 'llm'}
  <Secao title={t('Transcrição')} hint={t('Transforma a fala em texto. É a única etapa que recebe o seu áudio.')}>
    <p class="nota">
      {#snippet local()}<strong>{t('O áudio pode ficar aqui.')}</strong>{/snippet}
      <Frase texto={'{local} Depois de baixar o modelo, a transcrição funciona sem internet. Na nuvem, a transcrição usa uma chave de API e pode ter custo à parte.'} partes={{ local }} />
    </p>
    <Provedor bind:config={config.stt} groups={stt} test="test_stt" simple={!!only}>
      {#snippet local()}<MotorLocal bind:config simple={!!only} />{/snippet}
    </Provedor>
  </Secao>
{/if}

{#if only !== 'stt'}
  <Secao title={t('Revisão')} hint={t('Pontua, corrige, traduz e responde. Recebe só o texto.')}>
    {#if config.cleanup === 'verbatim'}<p class="medio">{t('Os ditados estão no nível literal e não passam por aqui. Perguntas e traduções passam.')}</p>{/if}
    <Excecoes bind:config />
    <Provedor bind:config={config.llm} groups={llm} test="test_llm" />
    <Chave bind:checked={config.llm.web_search} label={t('Buscar na web quando a pergunta pedir')} hint={t('Vale para o modo Perguntar, nos provedores que oferecem busca.')} />
  </Secao>
{/if}

<style>
  h1 { margin-bottom: 1.2rem; }
  .nota { padding: 0.7rem 0.9rem; border-radius: 5px; background: var(--marca); color: var(--sobre-marca); }
</style>
