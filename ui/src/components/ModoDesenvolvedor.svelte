<script lang="ts">
  import type { Config } from '../lib/api'
  import { n, t } from '../lib/texto'
  import Chave from './Chave.svelte'

  let { config = $bindable() }: { config: Config } = $props()
  const literal = $derived(config.cleanup === 'verbatim' || config.app_rules.some((rule) => rule.cleanup === 'verbatim'))
  const examples = [
    [t('código camel case nome do cliente'), t('nomeDoCliente')],
    [t('código snake case nome do cliente'), t('nome_do_cliente')],
    [t('código pascal case nome do cliente'), t('NomeDoCliente')],
    [t('código caminho src barra main ponto rs'), 'src/main.rs'],
    [t('código URL exemplo ponto com'), t('https://exemplo.com')],
    [t('código símbolo seta'), '=>'],
    [t('código biblioteca react'), 'React'],
  ]
</script>

<Chave bind:checked={config.developer_mode} label={t('Modo desenvolvedor')}
  hint={t('Comece com “código” e dite um trecho por vez. O Prosa formata as instruções reconhecidas neste computador, sem revisão por IA.')} />
{#if config.developer_mode}
  {#if literal || config.short_words > 0}
    <div class="aviso miudo" role="status">
      {#if literal}
        <p>{t('Nos apps com revisão Literal, o texto fica como foi transcrito. Para formatar, use Leve ou Completa.')}</p>
      {/if}
      {#if config.short_words > 0}
        <p>{n(config.short_words, 'Ditados de até {n} palavra ficam sem formatação.', 'Ditados de até {n} palavras ficam sem formatação.')}
          {t('Para usar todos os exemplos, escolha “nenhum ditado” em “Entregar sem a IA”.')}</p>
      {/if}
    </div>
  {/if}
  <table class="miudo" aria-label={t('Exemplos de ditado de código')}>
    <thead><tr><th scope="col">{t('Diga')}</th><th scope="col">{t('Texto formatado')}</th></tr></thead>
    <tbody>
      {#each examples as [speech, result]}
        <tr><td>{speech}</td><td><code>{result}</code></td></tr>
      {/each}
    </tbody>
  </table>
{/if}

<style>
  .aviso { border-left: 3px solid var(--acafrao); padding-left: 0.8rem; }
  p + p { margin-top: 0.35rem; }
  table { width: 100%; table-layout: fixed; border-collapse: collapse; }
  th, td { text-align: left; overflow-wrap: anywhere; padding: 0.4rem 0; vertical-align: top; }
  th:first-child, td:first-child { width: 56%; padding-right: 0.75rem; }
  td { border-top: 1px solid var(--pauta); }
  code { color: var(--tinta); font-size: 0.87rem; }
</style>
