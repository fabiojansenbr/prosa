// node scripts/leitura.mjs [pasta das imagens] — monta a transcrição ao vivo e o indicador, cada um no seu pacote, em memória, sem Tauri nem servidor.
// Prova no Chromium o que pede medida ou evento de DOM: o palco fixo (nada muda de lugar nem de tamanho enquanto a fala corre),
// a chave Tradução / Original, Consultar e o acompanhamento da fala.
import assert from 'node:assert/strict'
import { mkdir } from 'node:fs/promises'
import { resolve } from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { build } from 'vite'
import { chromium } from 'playwright-core'

const root = resolve(import.meta.dirname, '..')
/** Um pacote só com o módulo de entrada dado. `swap` troca um módulo importado por outro, escrito aqui. */
async function pack(name, source, swap = {}) {
  const entry = resolve(root, name + '.svelte.js')
  const fakes = Object.fromEntries(Object.keys(swap).map((id, i) => [id, resolve(root, `${name}-${i}.svelte.js`)]))
  const [bundle] = await build({
    root, configFile: false, logLevel: 'error', publicDir: false,
    plugins: [svelte(), {
      name,
      enforce: 'pre',
      resolveId(id) { return id === entry ? id : fakes[id] },
      load(id) {
        if (id === entry) return source
        const swapped = Object.keys(fakes).find(key => fakes[key] === id)
        if (swapped) return swap[swapped]
      },
    }],
    build: { write: false, lib: { entry, formats: ['iife'], name: 'Leitura' } },
  })
  return {
    code: bundle.output.find(o => o.type === 'chunk').code,
    css: bundle.output.filter(o => o.type === 'asset' && o.fileName.endsWith('.css')).map(o => o.source).join('\n'),
  }
}
// Os dois componentes nunca no mesmo pacote: o estilo global de `body` do indicador vaza.
const janela = await pack('leitura', `
  import { mount, tick } from 'svelte'
  import './src/estilo.css'
  import Transcript from './src/components/AssistantTranscript.svelte'
  import { withTranslations } from './src/lib/assistant'
  window.asked = []
  const props = $state({ lines: [], partial: '', target: 'pt-BR', listening: true, consult: (text) => window.asked.push(text) })
  window.feed = (content, partial) => { props.lines = withTranslations(content); props.partial = partial; return tick() }
  mount(Transcript, { target: document.body, props })
`)
const indicador = await pack('indicador', `
  import { mount } from 'svelte'
  import './src/estilo.css'
  import Escuta from './src/Escuta.svelte'
  mount(Escuta, { target: document.getElementById('app') })
`, {
  // A sessão de mentira: o que o Rust devolveria em \`assistant_status\`, posto pela prova.
  './lib/assistente.svelte': `
    import { tick } from 'svelte'
    export class Assistant {
      status = $state()
      failure = ''
      label = 'Ouvindo'
      paused = false
      active = true
      constructor() { window.show = (status) => { this.status = status; return tick() } }
      act() {}
      watch() { return () => {} }
    }
  `,
})

const original = (n) => `Original line ${n}: they made the same call on whether something was noise most of the time.`
const translated = (n) => `Fala traduzida ${n}: eles tomaram a mesma decisão sobre o que era ruído na maior parte das vezes.`
const long = 'Esta é uma fala bem comprida, dita de um fôlego só, sem pausa para respirar. '.repeat(5).trim()
/** `n` falas, da mais nova para a mais antiga, como a página nunca manda: a ordem é do componente. Só as `done` mais antigas têm tradução. */
const session = (n, done, texts = {}) => ({
  lines: Array.from({ length: n }, (_, i) => ({ at: (n - i) * 4000, kind: (n - i) % 7 === 3 ? 'mic' : 'system', text: original(n - i) })),
  translations: Object.fromEntries(Array.from({ length: n }, (_, i) => [i, { lang: 'pt-BR', at: (n - i) * 4000, text: texts[n - i] ?? translated(n - i) }]).filter((_, i) => n - i <= done)),
})
const words = 'And the sentence in progress keeps growing here'.split(' ')
assert.equal(words.length, 8)

const folder = process.argv[2] && resolve(process.argv[2])
if (folder) await mkdir(folder, { recursive: true })
const browser = await chromium.launch({ args: ['--disable-gpu'], executablePath: process.env.EXECUTAVEL })
try {
  const errors = []
  /** Uma página em um endereço de mentira, respondido aqui mesmo: `about:blank` não tem localStorage. */
  const tab = async (viewport, body) => {
    const page = await browser.newPage({ viewport })
    page.setDefaultTimeout(4000)
    page.on('pageerror', e => errors.push(e.message))
    await page.route('http://prosa.test/**', r => r.fulfill({ contentType: 'text/html', body: `<!doctype html><html lang="pt-BR">${body}</html>` }))
    return page
  }
  /** Posição e tamanho de cada seletor, para comparar entre os passos. */
  const boxes = (page, selectors) => page.evaluate((selectors) => selectors.map((selector) => {
    const box = document.querySelector(selector).getBoundingClientRect()
    return [selector, box.x, box.y, box.width, box.height]
  }), selectors)
  const frame = (page) => page.evaluate(() => new Promise(done => requestAnimationFrame(done)))
  const text = async (locator) => (await locator.textContent()).trim()
  /** A caixa de dentro passa da faixa pelo começo e termina junto com ela: o fim do texto está à vista. */
  const showsEnd = (page, selector, axis) => page.evaluate(([selector, axis]) => {
    const outer = document.querySelector(selector).getBoundingClientRect()
    const inner = document.querySelector(selector + ' > span > span').getBoundingClientRect()
    return axis === 'x'
      ? inner.left < outer.left - 20 && Math.abs(inner.right - outer.right) < 1
      : inner.top < outer.top - 10 && Math.abs(inner.bottom - outer.bottom) < 1
  }, [selector, axis])

  // ══ Indicador ═══════════════════════════════════════════════════════════
  {
    const page = await tab({ width: 680, height: 164 }, '<body class="escuta"><div id="app"></div></body>')
    await page.goto('http://prosa.test/')
    await page.addStyleTag({ content: indicador.css })
    await page.addScriptTag({ content: indicador.code })
    const now = page.locator('.agora')
    const under = page.locator('.original')
    const said = (text) => ({ lang: 'pt-BR', at: 1000, text })
    let status = {
      phase: 'listening', elapsed: 107_000, level: 0, mic: false, discreet: false, has_card: false, translating: false,
      caption: 'The first sentence is done.', partial: '', waiting: '', target: 'pt-BR',
      translation: said('A primeira frase acabou.'), translation_error: '',
    }
    const bands = ['.agora', '.original']
    let fixed
    /** Um passo da fala: muda o estado, espera o texto chegar à tela e confere que as duas faixas não saíram do lugar. */
    const step = async (name, change, main, below) => {
      status = { ...status, ...change }
      await page.evaluate((status) => window.show(status), status)
      assert.equal(await text(now), main, name)
      assert.equal(await text(under), below, name)
      await frame(page)
      const measured = await boxes(page, bands)
      fixed ??= measured
      assert.deepEqual(measured, fixed, `${name}: as faixas do indicador mudaram de lugar ou de tamanho`)
    }
    await step('início', {}, 'A primeira frase acabou.', '')
    assert.deepEqual(fixed.map(box => box[4]), [78, 17], '.agora mede 78px e .original 17px')
    assert.equal(await page.locator('.antes').count(), 0)
    assert.equal(await page.locator('.legenda').evaluate(el => el.getBoundingClientRect().height), 118)
    for (let n = 1; n <= words.length; n++) {
      const partial = words.slice(0, n).join(' ')
      await step(`frase em andamento, ${n} palavras`, { partial }, 'A primeira frase acabou.', partial)
    }
    const second = 'And the sentence in progress keeps growing here, long enough to pass the width of the band when the next one starts.'
    await step('fala confirmada espera a tradução', { waiting: second, partial: '' }, 'A primeira frase acabou.', second)
    await step('outra frase começa', { partial: 'Then another one begins' }, 'A primeira frase acabou.', second + ' Then another one begins')
    assert.ok(await showsEnd(page, '.original', 'x'), 'a linha de baixo, quando não cabe, mostra o fim')
    assert.equal(await now.getAttribute('lang'), 'pt-BR')
    assert.equal(await now.evaluate(el => el.classList.contains('longa')), false)
    assert.equal(await now.evaluate(el => getComputedStyle(el).fontSize), '20px')
    const fade = () => now.locator('span').evaluate(el => [getComputedStyle(el).animationName !== 'none', getComputedStyle(el).animationDuration])
    await step('a tradução chega', { caption: second, translation: said('E a frase em andamento continua crescendo aqui.'), waiting: '' },
      'E a frase em andamento continua crescendo aqui.', 'Then another one begins')
    assert.deepEqual(await fade(), [true, '0.18s'], 'a frase nova entra esmaecendo em 180ms')
    await shot(page, 'indicador.png')
    const big = 'x'.repeat(40) + ' ' + 'palavra '.repeat(15).trim()
    assert.equal(big.length, 160)
    await step('frase com 160 caracteres', { translation: said(big) }, big, 'Then another one begins')
    assert.equal(await now.evaluate(el => el.classList.contains('longa')), false)
    await step('frase com 161 caracteres', { translation: said(big + 's') }, big + 's', 'Then another one begins')
    assert.equal(await now.evaluate(el => el.classList.contains('longa')), true)
    assert.equal(await now.evaluate(el => getComputedStyle(el).fontSize), '16px')
    await step('frase que não cabe nem com a letra menor', { translation: said(long + ' ' + long) }, long + ' ' + long, 'Then another one begins')
    await step('nada sendo dito', { partial: '' }, long + ' ' + long, '')
    await step('sem idioma, a fala no original', { target: '', translation: null, caption: 'Plain speech.', partial: 'And mo' }, 'Plain speech.', 'And mo')
    assert.equal(await now.getAttribute('lang'), null)
    await step('tradução indisponível', { translation_error: 'Tradução indisponível' }, 'Plain speech.', 'Tradução indisponível')
    assert.equal(await under.evaluate(el => el.classList.contains('falha')), true)
    await step('antes da primeira fala', { translation_error: '', caption: '', partial: '' }, 'Aguardando fala…', '')
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await step('sem animação', { caption: 'Still.' }, 'Still.', '')
    assert.equal((await fade())[0], false, 'com movimento reduzido a frase troca sem esmaecer')
    await page.close()
  }

  // ══ Janela ══════════════════════════════════════════════════════════════
  const page = await tab({ width: 1040, height: 800 }, '<body></body>')
  let shown = []
  const feed = async (...state) => {
    shown = state
    await page.evaluate(([content, partial]) => window.feed(content, partial), [session(state[0], state[1], state[3]), state[2] ?? ''])
  }
  /** Cada chamada é uma montagem nova do componente, com o localStorage que ficou da anterior. */
  const open = async (...state) => {
    await page.goto('http://prosa.test/')
    await page.addStyleTag({ content: janela.css })
    await page.addScriptTag({ content: janela.code })
    await feed(...state)
  }
  const list = page.locator('.lista')
  const rows = page.locator('.lista .fala')
  const phrase = page.locator('.frase')
  const tail = page.locator('.cauda')
  /** Quanto falta para o fim da lista. */
  const gap = () => list.evaluate(el => el.scrollHeight - el.scrollTop - el.clientHeight)
  const atEnd = () => page.waitForFunction(() => { const el = document.querySelector('.lista'); return el.scrollHeight - el.scrollTop - el.clientHeight === 0 })
  /** A imagem sai depois do esmaecer e do deslize, com a tela parada. */
  async function shot(page, name) {
    if (!folder) return
    await page.evaluate(() => Promise.all(document.getAnimations().map(a => a.finished)).then(() => {}))
    await page.screenshot({ path: resolve(folder, name) })
  }
  const live = page.getByRole('button', { name: 'Ao vivo ↓', exact: true })
  const key = (name) => page.getByRole('button', { name, exact: true })
  const stored = () => page.evaluate(() => localStorage.getItem('assistant.primary'))
  const isLong = () => phrase.evaluate(el => el.classList.contains('longa'))
  const translating = () => page.locator('.status').evaluate(el => getComputedStyle(el).visibility === 'visible')

  // ── Palco fixo ──────────────────────────────────────────────────────────
  // 30 falas, 28 traduzidas: a 28 está no palco, a 29 e a 30 esperam e 27 estão no histórico.
  await open(30, 28)
  assert.equal(await rows.count(), 27)
  assert.ok(await list.evaluate(el => el.scrollHeight > el.clientHeight + 400), 'a lista precisa rolar para o teste valer')
  await atEnd()
  // As 27 falas chegaram de uma vez e deslizaram juntas: esperar esse deslize acabar antes de conferir os seguintes.
  const slide = () => page.locator('.falas').evaluate(el => el.getAnimations().map(a => a.effect.getTiming().duration))
  const settled = () => page.locator('.falas').evaluate(el => Promise.all(el.getAnimations().map(a => a.finished)).then(() => {}))
  await settled()
  assert.deepEqual(await slide(), [])
  const parts = ['.palco', '.frase', '.cauda']
  let fixed
  /** Um passo da fala: muda o estado, espera o texto chegar ao palco e, um quadro depois, confere que nada saiu do lugar. */
  const step = async (name, state, now, heard, history) => {
    await feed(...state)
    assert.equal(await text(phrase), now, name)
    assert.equal(await text(tail), heard, name)
    assert.equal(await rows.count(), history, name)
    await frame(page)
    assert.equal(await live.count(), 0, `${name}: "Ao vivo" não aparece para quem acompanha`)
    assert.equal(await gap(), 0, `${name}: a lista fica no fim`)
    const measured = [...await boxes(page, parts), await list.evaluate(el => el.getBoundingClientRect().height)]
    fixed ??= measured
    assert.deepEqual(measured, fixed, `${name}: o palco ou a lista mudaram de lugar ou de tamanho`)
  }
  const waiting = `${original(29)} ${original(30)}`
  await step('início', [30, 28], translated(28), waiting, 27)
  assert.equal(await phrase.getAttribute('lang'), 'pt-BR')
  assert.equal(await translating(), true)
  for (let n = 1; n <= words.length; n++) {
    const partial = words.slice(0, n).join(' ')
    await step(`frase em andamento, ${n} palavras`, [30, 28, partial], translated(28), `${waiting} ${partial}`, 27)
    assert.equal(await isLong(), false, 'a frase curta não diminui a letra')
  }
  // A fala confirmada entra na espera: três falas atrasadas, e a atual continua no palco.
  const more = 'Next comes another long sentence, started right away, with enough words to pass the two lines of the tail.'
  await step('fala confirmada sem tradução', [31, 28, more], translated(28), `${waiting} ${original(31)} ${more}`, 27)
  assert.ok(await showsEnd(page, '.cauda', 'y'), '"Ouvindo", quando não cabe, mostra o fim')
  assert.deepEqual(await slide(), [], 'sem fala nova no histórico, nada desliza')
  // A tradução da 29 chega: ela assume o palco e a 28 entra no histórico.
  await step('a tradução chega', [31, 29, 'Next one'], translated(29), `${original(30)} ${original(31)} Next one`, 28)
  assert.deepEqual(await slide(), [350], 'a fala que entra no histórico desliza por 350ms')
  assert.equal(await list.evaluate(el => getComputedStyle(el).scrollBehavior), 'auto')
  assert.equal(await text(rows.last().locator('.principal')), translated(28))
  assert.deepEqual(await phrase.locator('span').evaluate(el => [getComputedStyle(el).animationName !== 'none', getComputedStyle(el).animationDuration]), [true, '0.18s'])
  assert.equal(await isLong(), false)
  await shot(page, 'palco.png')
  await step('frase que passa de 3 linhas', [31, 30, 'Next one', { 30: long }], long, `${original(31)} Next one`, 29)
  assert.equal(await isLong(), true, 'a frase que passa de 3 linhas diminui a letra')
  assert.equal(await text(rows.last().locator('.principal')), translated(29))
  await step('nada sendo dito', [31, 30, '', { 30: long }], long, original(31), 29)
  assert.equal(await isLong(), true)
  await step('a fala seguinte assume, de novo curta', [31, 31, '', { 30: long }], translated(31), '', 30)
  assert.equal(await isLong(), false)
  assert.equal(await translating(), false)
  assert.equal(await page.locator('.status').count(), 1)
  // O texto inteiro da fala comprida aparece no histórico.
  assert.equal(await text(rows.last().locator('.principal')), long)
  // A tradução não acompanha: com 4 falas sem tradução, a mais antiga delas assume o palco, no original e esmaecida.
  await step('tradução atrasada', [35, 31], original(32), `${original(33)} ${original(34)} ${original(35)}`, 31)
  assert.equal(await phrase.evaluate(el => el.classList.contains('espera')), true)
  assert.equal(await phrase.getAttribute('lang'), null)

  // ── Acompanhamento ──────────────────────────────────────────────────────
  await open(31, 29, 'And the sentence in progress keeps growing')
  await atEnd()
  assert.equal(await live.count(), 0)
  assert.equal(await text(rows.first().locator('.hora')), '0:04')
  await shot(page, 'janela-ao-vivo.png')

  await list.evaluate(el => { el.scrollTop = el.scrollHeight - el.clientHeight - 400 })
  await live.waitFor()
  const kept = await list.evaluate(el => el.scrollTop)
  await feed(32, 30, 'Another one')
  assert.equal(await rows.count(), 29)
  await frame(page)
  assert.equal(await list.evaluate(el => el.scrollTop), kept, 'rolada para cima, a lista não acompanha a fala nova')
  assert.ok(await gap() > 400)
  assert.equal(await live.count(), 1)
  await shot(page, 'janela-rolada.png')

  await live.click()
  await atEnd()
  assert.equal(await gap(), 0)
  await live.waitFor({ state: 'detached' })
  await feed(33, 31, 'Back to live')
  assert.equal(await rows.count(), 30)
  await atEnd()
  assert.equal(await live.count(), 0)

  // ── Consultar ───────────────────────────────────────────────────────────
  // Com a tradução em destaque, a consulta leva o original da fala, não o texto em destaque.
  assert.equal(await text(phrase), translated(31))
  await page.locator('.palco').getByRole('button', { name: 'Consultar', exact: true }).click()
  assert.deepEqual(await page.evaluate(() => window.asked), [original(31)])
  // No histórico o botão fica por cima da fala, invisível até o ponteiro passar por ela ou o foco chegar a ele.
  const second = rows.nth(1)
  const ask = second.getByRole('button', { name: 'Consultar', exact: true })
  const opacity = () => ask.evaluate(el => getComputedStyle(el).opacity)
  await list.evaluate(el => { el.scrollTop = 0 })
  await page.mouse.move(5, 5)
  assert.equal(await text(second.locator('.principal')), translated(2))
  assert.equal(await opacity(), '0')
  assert.equal(await ask.evaluate(el => getComputedStyle(el).position), 'absolute')
  // O foco chega pelo teclado, vindo do botão da fala anterior.
  await rows.first().getByRole('button', { name: 'Consultar', exact: true }).focus()
  await page.keyboard.press('Tab')
  assert.equal(await ask.evaluate(el => el === document.activeElement), true)
  assert.equal(await opacity(), '1')
  await ask.blur()
  assert.equal(await opacity(), '0')
  await second.hover()
  assert.equal(await opacity(), '1')
  await ask.click()
  assert.deepEqual(await page.evaluate(() => window.asked), [original(31), original(2)])

  // ── Chave Tradução / Original ───────────────────────────────────────────
  const first = rows.first()
  assert.equal(await stored(), null)
  assert.equal(await key('Tradução').getAttribute('aria-pressed'), 'true')
  assert.equal(await key('Original').getAttribute('aria-pressed'), 'false')
  assert.equal(await text(first.locator('.principal')), translated(1))
  assert.equal(await first.locator('.principal').getAttribute('lang'), 'pt-BR')
  assert.equal(await text(first.locator('.secundario')), original(1))
  await key('Original').click()
  assert.equal(await stored(), 'original')
  assert.equal(await key('Tradução').getAttribute('aria-pressed'), 'false')
  assert.equal(await key('Original').getAttribute('aria-pressed'), 'true')
  assert.equal(await text(first.locator('.principal')), original(1))
  assert.equal(await first.locator('.principal').getAttribute('lang'), null)
  assert.equal(await text(first.locator('.secundario')), translated(1))
  assert.equal(await first.locator('.secundario').getAttribute('lang'), 'pt-BR')
  // No original nada espera tradução: a última fala assume o palco, e só a frase em andamento corre.
  assert.equal(await text(phrase), original(33))
  assert.equal(await phrase.getAttribute('lang'), null)
  assert.equal(await text(tail), 'Back to live')
  assert.equal(await rows.count(), 32)
  await shot(page, 'janela-original.png')

  // Uma montagem nova começa pela escolha guardada.
  await open(3, 2)
  assert.equal(await key('Original').getAttribute('aria-pressed'), 'true')
  assert.equal(await text(rows.first().locator('.principal')), original(1))
  assert.equal(await text(rows.first().locator('.secundario')), translated(1))
  assert.equal(await text(phrase), original(3))
  // Poucas falas ficam encostadas no palco, com o espaço livre em cima.
  assert.equal(await rows.count(), 2)
  await settled()
  const [bottom, end, top, start] = await page.evaluate(() => {
    const list = document.querySelector('.lista').getBoundingClientRect()
    const falas = [...document.querySelectorAll('.lista .fala')].map(el => el.getBoundingClientRect())
    return [falas.at(-1).bottom, list.bottom, falas[0].top, list.top]
  })
  assert.ok(Math.abs(bottom - end) < 1, 'a fala mais nova do histórico encosta no palco')
  assert.ok(top - start > 40, 'o espaço livre do histórico fica em cima')
  await key('Tradução').click()
  assert.equal(await stored(), 'translation')
  assert.equal(await text(rows.first().locator('.principal')), translated(1))
  assert.equal(await text(phrase), translated(2))
  assert.equal(await phrase.getAttribute('lang'), 'pt-BR')
  assert.equal(await text(tail), original(3))

  // ── Movimento reduzido ──────────────────────────────────────────────────
  // Com movimento normal, a fala que entra desliza; com movimento reduzido, a mesma entrada não anima nada.
  await settled()
  await feed(4, 3)
  assert.equal(await rows.count(), 2)
  assert.deepEqual(await slide(), [350])
  await settled()
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await feed(5, 4)
  assert.equal(await text(phrase), translated(4))
  assert.equal(await rows.count(), 3)
  assert.deepEqual(await slide(), [], 'com movimento reduzido o histórico não desliza')
  assert.equal(await phrase.locator('span').evaluate(el => getComputedStyle(el).animationName), 'none')

  assert.deepEqual(errors, [])
  console.log('leitura: ok')
} finally {
  await browser.close()
}
