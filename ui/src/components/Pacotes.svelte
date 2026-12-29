<script lang="ts">
  import { call, type WordPack } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { errorText } from '../lib/format'
  import { NAMES, language, n, t, type Lang } from '../lib/texto'
  import Estado from './Estado.svelte'

  const names = {
    technology: t('Tecnologia'),
    medicine: t('Medicina'),
    law: t('Direito'),
    engineering: t('Engenharia'),
  }
  const langs: Lang[] = ['pt', 'en', 'es']
  let lang = $state(language())
  let packs = $state.raw<WordPack[]>([])
  let pending = $state(false)
  let error = $state('')
  const active = $derived(packs.filter((p) => p.enabled))
  const shown = $derived(packs.filter((p) => p.lang === lang))

  function langLabel(code: Lang) {
    const count = active.filter((p) => p.lang === code).length
    return count ? NAMES[code] + ' · ' + n(count, '{n} instalado', '{n} instalados') : NAMES[code]
  }
  const action = (pack: WordPack) => pack.enabled ? t('Desinstalar') : t('Instalar')

  async function load() {
    pending = true
    error = ''
    try {
      packs = await call('word_packs_list')
    } catch (e) {
      error = errorText(e)
    } finally {
      pending = false
    }
  }
  $effect(() => { void load() })

  async function toggle(pack: WordPack) {
    if (pending) return
    pending = true
    const { topic, lang } = pack
    const enabled = !pack.enabled
    try {
      await call('word_pack_set', { topic, lang, enabled })
      packs = packs.map((p) => p === pack ? { ...p, enabled } : p)
      const values = { area: names[topic], idioma: NAMES[lang] }
      app.say(enabled
        ? t('Pacote instalado. {area} · {idioma}', values)
        : t('Pacote removido. {area} · {idioma}', values))
    } catch (e) {
      app.fail(e)
    } finally {
      pending = false
    }
  }
</script>

<details class="pacotes">
  <summary>
    {t('Pacotes de vocabulário')}
    {#if active.length}<span class="medio miudo"> · {n(active.length, '{n} instalado', '{n} instalados')}</span>{/if}
  </summary>
  <p class="medio miudo">{t('As listas já estão no Prosa. Os termos ativos podem ser enviados aos provedores de transcrição e revisão conforme seus ajustes. Remover um pacote mantém suas palavras e correções.')}</p>
  {#if error || !packs.length}
    <Estado loading={pending} {error} retry={load} />
  {:else}
    <label class="linha miudo">
      {t('Idioma dos pacotes')}
      <select bind:value={lang} disabled={pending}>
        {#each langs as code}
          <option value={code}>{langLabel(code)}</option>
        {/each}
      </select>
    </label>
    <ul aria-busy={pending}>
      {#each shown as pack (pack.topic + pack.lang)}
        <li>
          <details>
            <summary>{names[pack.topic]} <span class="miudo medio">· {n(pack.words.length, '{n} termo', '{n} termos')}</span></summary>
            <p class="escrita miudo" lang={pack.lang}>{pack.words.join(' · ')}</p>
          </details>
          <button class="botao" aria-label={action(pack) + ' ' + names[pack.topic] + ' · ' + NAMES[lang]} aria-disabled={pending} onclick={() => toggle(pack)}>
            {action(pack)}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</details>

<style>
  .pacotes { border-bottom: 1px solid var(--borda); padding: 0.9rem 0; }
  summary { cursor: pointer; }
  .pacotes > summary { font-weight: 600; }
  .pacotes > p, label, ul { margin-top: 0.7rem; }
  li { display: flex; align-items: baseline; gap: 0.65rem; flex-wrap: wrap; padding: 0.4rem 0; }
  li details { flex: 1 1 13rem; min-width: 0; }
  li p { margin-top: 0.5rem; overflow-wrap: anywhere; }
  button[aria-disabled='true'] { opacity: 0.6; }
</style>
