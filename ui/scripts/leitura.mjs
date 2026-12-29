// node scripts/leitura.mjs [pasta das imagens] — monta só a transcrição ao vivo, em memória, sem Tauri nem servidor.
// Prova no Chromium o que pede evento de DOM: a chave Tradução / Original, Consultar e o acompanhamento da fala.
import assert from 'node:assert/strict'
import { mkdir } from 'node:fs/promises'
import { resolve } from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { build } from 'vite'
import { chromium } from 'playwright-core'

const root = resolve(import.meta.dirname, '..')
const entry = resolve(root, 'leitura.svelte.js')
const [bundle] = await build({
  root, configFile: false, logLevel: 'error', publicDir: false,
  plugins: [svelte(), {
    name: 'leitura',
    resolveId(id) { if (id === entry) return id },
    load(id) {
      if (id !== entry) return
      return `
        import { mount } from 'svelte'
        import './src/estilo.css'
        import Transcript from './src/components/AssistantTranscript.svelte'
        import { withTranslations } from './src/lib/assistant'
        window.asked = []
        const props = $state({ lines: [], partial: '', target: 'pt-BR', consult: (text) => window.asked.push(text) })
        window.feed = (content, partial) => { props.lines = withTranslations(content); props.partial = partial }
        mount(Transcript, { target: document.body, props })
      `
    },
  }],
  build: { write: false, lib: { entry, formats: ['iife'], name: 'Leitura' } },
})
const code = bundle.output.find(o => o.type === 'chunk').code
const css = bundle.output.filter(o => o.type === 'asset' && o.fileName.endsWith('.css')).map(o => o.source).join('\n')

const original = (n) => `Original line ${n}: they made the same call on whether something was noise most of the time.`
const translated = (n) => `Fala traduzida ${n}: eles tomaram a mesma decisão sobre o que era ruído na maior parte das vezes.`
/** `n` falas, da mais nova para a mais antiga, como a página nunca manda: a ordem é do componente. As duas mais novas ainda sem tradução. */
const session = (n) => ({
  lines: Array.from({ length: n }, (_, i) => ({ at: (n - i) * 4000, kind: (n - i) % 7 === 3 ? 'mic' : 'system', text: original(n - i) })),
  translations: Object.fromEntries(Array.from({ length: n }, (_, i) => [i, { lang: 'pt-BR', at: (n - i) * 4000, text: translated(n - i) }]).slice(2)),
})

const folder = process.argv[2] && resolve(process.argv[2])
if (folder) await mkdir(folder, { recursive: true })
const browser = await chromium.launch({ args: ['--disable-gpu'], executablePath: process.env.EXECUTAVEL })
try {
  const page = await browser.newPage({ viewport: { width: 1040, height: 800 } })
  page.setDefaultTimeout(4000)
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  // Um endereço de mentira, respondido aqui mesmo: `about:blank` não tem localStorage.
  await page.route('http://prosa.test/**', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><html lang="pt-BR"><body></body></html>' }))
  /** Cada chamada é uma montagem nova do componente, com o localStorage que ficou da anterior. */
  const open = async (lines, partial) => {
    await page.goto('http://prosa.test/')
    await page.addStyleTag({ content: css })
    await page.addScriptTag({ content: code })
    await feed(lines, partial)
  }
  const list = page.locator('.lista')
  const rows = page.locator('.fala:not(.andamento)')
  const feed = async (lines, partial) => {
    await page.evaluate(([content, partial]) => window.feed(content, partial), [session(lines), partial])
    await page.waitForFunction((n) => document.querySelectorAll('.fala:not(.andamento)').length === n, lines)
  }
  /** Quanto falta para o fim da lista. */
  const gap = () => list.evaluate(el => el.scrollHeight - el.scrollTop - el.clientHeight)
  const atEnd = () => page.waitForFunction(() => { const el = document.querySelector('.lista'); return el.scrollHeight - el.scrollTop - el.clientHeight === 0 })
  const shot = async (name) => { if (folder) await page.screenshot({ path: resolve(folder, name) }) }
  const live = page.getByRole('button', { name: 'Ao vivo ↓', exact: true })
  const key = (name) => page.getByRole('button', { name, exact: true })
  const stored = () => page.evaluate(() => localStorage.getItem('assistant.primary'))

  // ── Acompanhamento ──────────────────────────────────────────────────────
  await open(30, 'And the sentence in progr')
  assert.ok(await list.evaluate(el => el.scrollHeight > el.clientHeight + 400), 'a lista precisa rolar para o teste valer')
  await atEnd()
  assert.equal(await live.count(), 0)
  await feed(31, 'And the sentence in progress keeps growing')
  await atEnd()
  assert.equal(await page.locator('.fala.andamento .principal').innerText(), 'And the sentence in progress keeps growing')
  assert.equal(await rows.first().locator('.hora').innerText(), '0:04')
  await shot('janela-ao-vivo.png')

  await list.evaluate(el => { el.scrollTop = el.scrollHeight - el.clientHeight - 400 })
  await live.waitFor()
  const kept = await list.evaluate(el => el.scrollTop)
  await feed(32, 'Another one')
  assert.equal(await list.evaluate(el => el.scrollTop), kept, 'rolada para cima, a lista não acompanha a fala nova')
  assert.ok(await gap() > 400)
  assert.equal(await live.count(), 1)
  await shot('janela-rolada.png')

  await live.click()
  await atEnd()
  assert.equal(await gap(), 0)
  await live.waitFor({ state: 'detached' })
  await feed(33, 'Back to live')
  await atEnd()
  assert.equal(await live.count(), 0)

  // ── Consultar ───────────────────────────────────────────────────────────
  // Com a tradução em destaque, a consulta leva o original da fala, não o texto em destaque.
  const second = rows.nth(1)
  assert.equal(await second.locator('.principal').innerText(), translated(2))
  await second.getByRole('button', { name: 'Consultar', exact: true }).click()
  assert.deepEqual(await page.evaluate(() => window.asked), [original(2)])

  // ── Chave Tradução / Original ───────────────────────────────────────────
  const first = rows.first()
  assert.equal(await stored(), null)
  assert.equal(await key('Tradução').getAttribute('aria-pressed'), 'true')
  assert.equal(await key('Original').getAttribute('aria-pressed'), 'false')
  assert.equal(await first.locator('.principal').innerText(), translated(1))
  assert.equal(await first.locator('.principal').getAttribute('lang'), 'pt-BR')
  assert.equal(await first.locator('.secundario').innerText(), original(1))
  await key('Original').click()
  assert.equal(await stored(), 'original')
  assert.equal(await key('Tradução').getAttribute('aria-pressed'), 'false')
  assert.equal(await key('Original').getAttribute('aria-pressed'), 'true')
  assert.equal(await first.locator('.principal').innerText(), original(1))
  assert.equal(await first.locator('.principal').getAttribute('lang'), null)
  assert.equal(await first.locator('.secundario').innerText(), translated(1))
  assert.equal(await first.locator('.secundario').getAttribute('lang'), 'pt-BR')
  await shot('janela-original.png')

  // Uma montagem nova começa pela escolha guardada.
  await open(3, '')
  assert.equal(await key('Original').getAttribute('aria-pressed'), 'true')
  assert.equal(await rows.first().locator('.principal').innerText(), original(1))
  assert.equal(await rows.first().locator('.secundario').innerText(), translated(1))
  await key('Tradução').click()
  assert.equal(await stored(), 'translation')
  assert.equal(await rows.first().locator('.principal').innerText(), translated(1))

  assert.deepEqual(errors, [])
  console.log('leitura: ok')
} finally {
  await browser.close()
}
