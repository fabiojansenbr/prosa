// Executar em ui com node scripts/memoria.mjs. Página isolada, sem servidor ou biblioteca real.
import assert from 'node:assert/strict'
import { chromium } from 'playwright-core'
import { build } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const entry = 'virtual:memory-test'
const [bundle] = await build({
  configFile: false, logLevel: 'error',
  plugins: [svelte(), {
    name: 'memory-test',
    resolveId(id) { if (id.endsWith(entry)) return '\0' + entry },
    load(id) {
      if (id !== '\0' + entry) return
      return `
        import { mount } from 'svelte'
        import { Assistant } from '/src/lib/assistente.svelte'
        import Review from '/src/components/AssistantReview.svelte'
        const record = { id: 10, group: 'Teste', title: 'Atual', created: 10, days: 0 }
        const related = [1,2,3,4,5].map(id => ({ ...record, id, title: 'Teste ' + id }))
        const session = new Assistant()
        session.status = { record, models: {}, can_suggest: true }
        window.switchReview = id => {
          session.status = { ...session.status, record: { ...record, id } }
        }
        window.expireSource = () => {
          related[0].created = Date.now()
          related[0].days = 7
        }
        let saved = []
        window.questions = []
        window.__TAURI_INTERNALS__ = {
          async invoke(command, {request}) {
            if (command !== 'assistant_library') throw Error(command)
            if (request.excerpt) {
              if (request.excerpt.id !== 1 || ![4,5].includes(request.excerpt.line)) throw Error('source')
              if (window.refused) throw Error('recusado')
              if (window.delay) await new Promise(resolve => { window.release = resolve })
              return { text: request.excerpt.line === 4 ? 'Fala completa da fonte.' : 'Outra fala da mesma sessão.' }
            }
            if (request.memory.id !== session.status.record.id) throw Error('record')
            const {action} = request.memory
            if (action.save) saved = action.save.sessions.map(id => [id, Date.now() + action.save.days * 86400000])
            if (action === 'forget') saved = []
            saved = saved.filter(([, expiry]) => expiry > Date.now())
            if (action.compare) return [[
              {session: 10, at: 2000, line: 0, text: 'Aprovamos A.'},
              {session: 1, at: 3000, line: 4, text: 'Rejeitamos A.'},
            ]]
            return structuredClone({
              related: related.filter(item => !item.days || item.created + item.days * 86400000 > Date.now()),
              saved,
            })
          }
        }
        session.content = {
          lines: [{kind:'system', at:2000, text:'Aprovamos A.'}], notes: [],
          chat: [{ question: 'Anterior', answer: 'Resposta salva', sources: [
            {kind:'speech', session:1, line:4, at:3000, title:'Fonte externa'},
            {kind:'speech', session:1, line:5, at:4000, title:'Segunda fala'},
          ] }],
        }
        session.act = async action => window.questions.push(JSON.parse(JSON.stringify(action.ask)))
        mount(Review, {target: document.body, props: {session, speech:{}}})
      `
    },
  }],
  build: { write: false, lib: { entry, name: 'ReviewTest', formats: ['iife'] } },
})

const browser = await chromium.launch({ executablePath: process.env.EXECUTAVEL })
try {
  const page = await browser.newPage({ locale: 'pt-BR' })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  page.setDefaultTimeout(4000)
  await page.clock.install()
  await page.addScriptTag({ content: bundle.output.find(file => file.type === 'chunk').code })
  const click = name => page.getByRole('button', { name, exact: true }).click()
  const open = async () => {
    await click('Conversa')
    await page.getByText(/Comparar com outras sessões/).click()
  }
  await open()
  const boxes = page.locator('details input[type=checkbox]')
  for (let i = 0; i < 4; i++) await boxes.nth(i).check()
  assert.ok(await boxes.nth(4).isDisabled())
  await click('Guardar seleção')
  await click('Comparar decisões neste dispositivo')
  assert.deepEqual(await page.locator('blockquote').count(), 2)
  await page.getByText(/Rejeitamos A/).waitFor()
  await click('Ver trecho')
  await page.locator('#utterance-0').waitFor()
  await open()
  assert.equal(await page.locator('details input:checked').count(), 0)
  await click('Marcar sessões da memória')
  assert.equal(await page.locator('details input:checked').count(), 4)
  assert.deepEqual(await page.evaluate(() => window.questions), [])
  await page.getByLabel('Pergunta', { exact: true }).fill('Teste')
  await click('Perguntar')
  assert.deepEqual(await page.evaluate(() => window.questions), [{ question: 'Teste', sessions: [1,2,3,4] }])
  assert.equal(await page.locator('details input:checked').count(), 0)
  const excerpt = page.getByRole('button', {name: /Fonte externa/})
  const reveal = async () => {
    await excerpt.click()
    await page.getByText(/Fala completa da fonte/).waitFor()
  }
  const hidden = async () => {
    assert.equal(await page.getByText(/Fala completa da fonte/).count(), 0)
    assert.match(await excerpt.innerText(), /Ver trecho/)
    await page.getByText('Resposta salva').waitFor()
  }
  await reveal()
  await page.getByRole('button', {name: /Segunda fala/}).click()
  await page.getByText(/Outra fala da mesma sessão/).waitFor()
  await page.evaluate(() => { window.refused = true })
  await excerpt.click()
  await hidden()
  assert.equal(await page.getByText(/Outra fala da mesma sessão/).count(), 0)
  await page.evaluate(() => { window.refused = false })
  await reveal()
  await click('Excluir memória do projeto')
  await hidden()
  await page.getByText('Guardar seleção').waitFor()
  assert.equal(await boxes.count(), 5)
  await boxes.first().check()
  await click('Guardar seleção')
  await page.getByText('Excluir memória do projeto').waitFor()
  await reveal()
  await page.clock.fastForward(7 * 86400000 + 500)
  await hidden()
  await page.getByText(/Comparar com outras sessões/).waitFor()
  assert.equal(await page.locator('details input:checked').count(), 0)
  assert.equal(await page.getByText('Excluir memória do projeto').count(), 0)
  assert.equal(await boxes.count(), 5)
  await reveal()
  // A atualização periódica do status mantém a mesma revisão.
  await page.evaluate(() => window.switchReview(10))
  await page.getByText(/Fala completa da fonte/).waitFor()
  await click('Resumo')
  await open()
  await hidden()
  await reveal()
  await page.evaluate(() => window.switchReview(11))
  await hidden()
  await page.evaluate(() => { window.delay = true })
  await excerpt.click()
  await page.waitForFunction(() => !!window.release)
  await page.evaluate(() => {
    window.expireSource()
    window.switchReview(12)
  })
  await page.evaluate(() => { window.delay = false; window.release() })
  await hidden()
  await reveal()
  await page.clock.fastForward(7 * 86400000 + 500)
  await hidden()
  assert.equal(await boxes.count(), 4)
  assert.ok(await excerpt.isDisabled())
  assert.deepEqual(errors, [])
  console.log('OK', browser.version(), 'seleção, divergência, reabertura, consentimento, exclusão, expiração e retenção das falas')
} finally {
  await browser.close()
}
