// node scripts/vozes.mjs — monta só a revisão, em memória, sem Tauri ou áudio.
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { build } from 'vite'
import { chromium } from 'playwright-core'

const root = resolve(import.meta.dirname, '..')
const entry = resolve(root, 'vozes.js')
const [bundle] = await build({
  root, configFile: false, logLevel: 'error', publicDir: false,
  plugins: [svelte(), {
    name: 'vozes',
    resolveId(id) { if (id === entry) return id },
    load(id) {
      if (id !== entry) return
      return `
        import { mount } from 'svelte'
        import Review from './src/components/AssistantReview.svelte'
        import { Assistant } from './src/lib/assistente.svelte'
        import { markdown } from './src/lib/assistant'
        import { srt } from './src/lib/assistant-export'
        const session = window.session = new Assistant()
        session.status = { phase: 'review', models: {}, record: { voices: true, title:'Vozes' }, revision: 1 }
        session.content.lines = [
          { kind:'system', at:5500, text:'Fim' },
          { kind:'mic', at:3000, text:'Local' },
          { kind:'pause', at:4000, text:'Pausa' },
          { kind:'system', at:1000, text:'Início' },
        ]
        session.content.translations = {3:{lang:'en',at:1000,text:'Start'}}
        session.content.speakers = {0:1,3:2}
        session.content.names = {1:'Equipe A'}
        window.exported = () => [markdown(session.content,true), srt(session.content,8000)]
        window.actions = []
        const content = JSON.parse(JSON.stringify(session.content))
        window.__TAURI_INTERNALS__ = { invoke: async (command, {action,base64,name} = {}) => {
          if (command === 'assistant_status') return JSON.parse(JSON.stringify(session.status))
          if (command === 'save_file') { window.file = base64; window.filename = name; return name }
          if (command === 'assistant_content') {
            if (window.failRead) throw Error('Falha na leitura')
            const copy = structuredClone(content)
            if (window.hold) await new Promise(resolve => window[window.hold] = resolve)
            return copy
          }
          if (command !== 'assistant_control') throw Error(command)
          window.actions.push(action)
          if (window.fail) throw Error('Erro')
          if (action.speaker) {
            const {line,voice} = action.speaker
            if (voice) content.speakers[line] = voice
            else delete content.speakers[line]
          } else if (action.correct) {
            const {line,text} = action.correct
            content.lines[line].text = text.trim()
            delete content.translations[line]
          } else {
            const {voice,name} = action.name
            content.names[voice] = name
          }
        }}
        mount(Review, {target:document.body, props:{session,speech:{}}})
      `
    },
  }],
  build: { write: false, lib: { entry, formats: ['iife'], name: 'Vozes' } },
})
const browser = await chromium.launch({ args: ['--disable-gpu'], executablePath: process.env.EXECUTAVEL })
try {
  const page = await browser.newPage()
  page.setDefaultTimeout(4000)
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  await page.evaluate(() => { window.__TAURI_INTERNALS__ = {} })
  await page.addScriptTag({ content: bundle.output.find(o => o.type === 'chunk').code })
  await page.getByRole('button', { name: /^Transcrição/ }).click()
  assert.equal(await page.getByText('Corrigir voz', { exact: true }).count(), 2)
  const filter = page.getByRole('searchbox')
  await filter.fill('inicio')
  await page.getByText('Corrigir voz', { exact: true }).press('Enter')
  const select = page.getByLabel('Voz só deste trecho')
  assert.equal(await select.inputValue(), '2')
  await page.evaluate(() => window.fail = true)
  await select.selectOption('8')
  assert.equal(await select.inputValue(), '2')
  const download = page.getByRole('button', { name:'Exportar' })
  // Uma resposta antiga deve ser descartada mesmo se chegar depois da correção.
  await page.evaluate(() => {
    window.fail = false
    window.hold = 'oldRead'
    window.stopWatching = window.session.watch(true)
  })
  await page.waitForFunction(() => !!window.oldRead)
  await page.evaluate(() => window.hold = 'resumeRead')
  await select.selectOption('1')
  assert.equal(await download.isDisabled(), true)
  await page.waitForFunction(() => !!window.resumeRead)
  await page.evaluate(() => { window.hold = false; window.resumeRead() })
  const field = page.getByLabel('Nome para esta voz')
  assert.equal(await field.inputValue(), 'Equipe A')
  assert.equal(await download.isEnabled(), true)
  await page.evaluate(() => { window.stopWatching(); window.oldRead() })
  assert.equal(await select.inputValue(), '1')
  await download.click()
  await page.waitForFunction(() => !!window.file)
  assert.match(Buffer.from(await page.evaluate(() => window.file), 'base64').toString(), /Equipe A\*\* Início/)
  await field.fill(' Equipe B ')
  await field.blur()
  assert.equal(await page.evaluate(() => window.actions.length), 2)
  await field.press('Enter')
  await page.waitForFunction(() => window.session.content.names[1] === 'Equipe B')
  assert.deepEqual(await page.evaluate(() => window.actions.slice(1)), [
    {speaker:{line:3,voice:1}}, {name:{voice:1,name:'Equipe B'}},
  ])
  for (const text of await page.evaluate(() => window.exported())) {
    assert.match(text, /Equipe B.*Início.*Start.*Local.*Equipe B.*Fim/s)
  }
  await field.fill('')
  await page.evaluate(() => window.failRead = true)
  await page.getByRole('button', { name:'Salvar nome' }).click()
  await page.waitForFunction(() => window.session.failure.includes('Falha na leitura'))
  assert.equal(await download.isDisabled(), true)
  await page.evaluate(() => {
    window.failRead = false
    window.stopWatching = window.session.watch(true)
  })
  await page.waitForFunction(() => window.session.content.names[1] === '')
  await page.evaluate(() => window.stopWatching())
  assert.equal(await download.isEnabled(), true)
  await select.selectOption('0')
  await page.waitForFunction(() => !window.session.content.speakers[3])
  assert.equal(await field.count(), 0)
  assert.deepEqual(await page.evaluate(() => window.session.content.speakers), {0:1})
  assert.match(await page.evaluate(() => window.exported()[0]), /Sistema.*Início.*Voz 1.*Fim/s)
  await filter.fill('')
  await page.evaluate(() => window.session.status.record.voices = false)
  assert.equal(await page.getByText('Corrigir voz', { exact:true }).count(), 0)
  // Sem consulta periódica, a primeira exportação após salvar já deve refletir a correção.
  await page.getByLabel('Formato').selectOption('srt')
  await page.locator('#utterance-3').getByRole('button', { name:'Corrigir texto' }).click()
  await page.getByLabel('Corrigir texto').fill('Abertura corrigida')
  await page.evaluate(() => { window.file = null; window.hold = 'afterCorrect' })
  await page.getByRole('button', { name:'Salvar', exact:true }).click()
  assert.deepEqual(await page.evaluate(() => window.actions.at(-1)), {correct:{line:3,text:'Abertura corrigida'}})
  assert.equal(await download.isDisabled(), true)
  await page.waitForFunction(() => !!window.afterCorrect)
  assert.equal(await page.getByRole('button', { name:'Salvar', exact:true }).isDisabled(), true)
  assert.equal(await page.getByLabel('Corrigir texto').isDisabled(), true)
  assert.equal(await page.locator('#utterance-1').getByRole('button', { name:'Corrigir texto' }).isDisabled(), true)
  await page.evaluate(() => { window.hold = false; window.afterCorrect() })
  await download.click()
  await page.waitForFunction(() => !!window.file)
  assert.equal(await page.evaluate(() => window.filename), 'Vozes.srt')
  const subtitles = Buffer.from(await page.evaluate(() => window.file), 'base64').toString()
  assert.match(subtitles, /--> .*\nAbertura corrigida/)
  assert.doesNotMatch(subtitles, /Início|Start/)
  assert.equal(await page.locator('#utterance-3').getByRole('button', { name:'Corrigir texto' }).isEnabled(), true)
  assert.deepEqual(errors, [])
  console.log('ok    revisão de vozes, falha, teclado, remoção e exportação após corrigir texto')
} finally {
  await browser.close()
}
