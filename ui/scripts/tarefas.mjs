// Execute dentro de ui com node scripts/tarefas.mjs. Sem servidor, gravação ou provedor.
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { build } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { chromium, webkit } from 'playwright-core'
import { t } from './idioma.mjs'

const entry = resolve('test-task.js')
const [bundle] = await build({
  configFile: false, logLevel: 'error',
  plugins: [svelte(), {
    name: 'test-task',
    resolveId(id) { if (id === entry) return entry },
    load(id) {
      if (id !== entry) return
      return `
        import { mount, unmount } from 'svelte'
        import Task from './src/components/AssistantTask.svelte'
        import Review from './src/components/AssistantReview.svelte'
        import { Assistant } from './src/lib/assistente.svelte'
        import { use } from './src/lib/texto'
        use(window.language)
        const point = {
          kind: 'task', line: 1, text: 'Revisar',
          owner: { text: 'Lia', line: 2, confirmed: true },
          deadline: { text: 'amanhã', line: 0, confirmed: true },
        }
        const data = {
          revision: 7, points: [point], summary: 'Resumo', notes: [], writing: false,
          lines: [
            { kind: 'system', text: 'Entregar amanhã.', at: 8200 },
            { kind: 'mic', text: 'Vamos revisar.', at: 1200 },
            { kind: 'system', text: 'Lia aceitou.', at: 4600 },
          ]
        }
        const task = mount(Task, { target: document.body, props: { point, data, jump: id => window.jumps.push(id) } })
        window.openReview = async () => {
          await unmount(task)
          const session = window.session = new Assistant()
          session.status = { phase: 'review', record: {}, models: { summary: ['local', 'test'] }, revision: 7 }
          session.content = structuredClone(data)
          mount(Review, { target: document.body, props: { session, speech: {} } })
          window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
            if (cmd === 'assistant_status') return { ...session.status, revision: window.fresh ? 10 : 8 }
            if (cmd === 'assistant_content' && window.fresh) return {
              ...data, points: [{ ...point, text: 'Ação nova' }],
            }
            if (cmd === 'assistant_content') return new Promise(resolve => {
              window.releaseOld = () => resolve(structuredClone(data))
            })
            window.calls.push({ command: cmd, args })
            if (cmd === 'assistant_control') return new Promise(resolve => window.releaseControl = resolve)
          }
        }
      `
    },
  }],
  build: { write: false, lib: { entry, formats: ['iife'], name: 'TaskTest' } },
})
const engine = process.env.MOTOR === 'webkit' ? webkit : chromium
const browser = await engine.launch({ executablePath: process.env.EXECUTAVEL })
try {
  const page = await browser.newPage()
  page.setDefaultTimeout(4000)
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  await page.evaluate(language => {
    window.language = language
    window.calls = []
    window.jumps = []
    window.__TAURI_INTERNALS__ = {
      async invoke(command, args) {
        window.calls.push({ command, args })
        // Na primeira confirmação o usuário desiste no seletor de arquivo.
        return window.calls.length === 1 ? null : args.name
      },
    }
  }, process.env.LINGUA || 'pt')
  await page.addScriptTag({ content: bundle.output.find(file => file.isEntry).code })
  const button = name => page.getByRole('button', { name: t(name), exact: true })
  const calls = () => page.evaluate(() => window.calls)
  await button('Revisar tarefa').press('Enter')
  for (const source of ['0:01 · Vamos revisar.', '0:04 · Lia aceitou.', '0:08 · Entregar amanhã.']) {
    await button(source).click()
  }
  assert.deepEqual(await page.evaluate(() => window.jumps), [1, 2, 0])
  await page.getByRole('checkbox').first().check()
  await button('Ver prévia da tarefa').click()
  await button('Cancelar').click()
  await button('Revisar tarefa').click()
  assert.equal(await page.locator(':checked').count(), 0)
  await page.getByLabel(t('Título para exportação')).fill('Editar minuta')
  await page.getByRole('checkbox').last().check()
  assert.equal(await page.locator('[type=date]').inputValue(), '')
  await page.locator('[type=date]').fill('2028-03-02')
  await button('Ver prévia da tarefa').click()
  await page.getByText('Editar minuta').waitFor()
  assert.deepEqual(await calls(), [])
  await button('Confirmar e salvar .ics').click()
  await page.waitForFunction(() => window.calls.length === 1 && !document.querySelector('button:disabled'))
  await button('Confirmar e salvar .ics').press('Enter')
  await page.getByRole('status').waitFor()
  const requests = await calls()
  assert.deepEqual(requests.map(r => r.command), ['save_file', 'save_file'])
  const { name, base64 } = requests[1].args
  assert.deepEqual(requests.map(r => r.args.taskRevision), [7, 7])
  assert.equal(name, 'Prosa.ics')
  const body = Buffer.from(base64, 'base64').toString().replaceAll('\r\n ', '')
  assert.match(body, /SUMMARY:Editar minuta/)
  assert.match(body, /DUE;VALUE=DATE:20280302/)
  assert.match(body, /amanhã · 0:08/)
  assert.doesNotMatch(body, /Lia|Vamos revisar|Entregar/)

  // Há uma leitura antiga em trânsito. O clique invalida a prévia no mesmo
  // evento, antes da resposta do comando e da consulta periódica de 300 ms.
  await page.evaluate(() => window.openReview())
  await button('Revisar tarefa').click()
  await button('Ver prévia da tarefa').click()
  await page.evaluate(() => { window.stopPoll = window.session.watch(true) })
  await page.waitForFunction(() => !!window.releaseOld)
  const blocked = await page.evaluate(([rerun, confirm]) => {
    const find = label => [...document.querySelectorAll('button')].find(el => el.textContent.trim() === label)
    const stale = find(confirm)
    find(rerun).click()
    stale.click()
    return window.session.content.writing && window.session.content.revision === undefined
  }, [t('Refazer análise'), t('Confirmar e salvar .ics')])
  assert.equal(blocked, true)
  await button('Confirmar e salvar .ics').waitFor({ state: 'detached' })
  await page.evaluate(() => window.releaseControl())
  await page.evaluate(() => window.releaseOld())
  await page.evaluate(() => window.stopPoll())
  assert.equal(await page.evaluate(() => window.session.content.writing), true)
  assert.equal(await button('Revisar tarefa').count(), 0)
  assert.deepEqual((await calls()).slice(2), [{ command: 'assistant_control', args: { action: 'summarize' } }])
  await page.evaluate(() => {
    window.fresh = true
    window.stopPoll = window.session.watch(true)
  })
  await page.getByText('Ação nova').waitFor()
  await page.evaluate(() => window.stopPoll())
  assert.equal(await button('Confirmar e salvar .ics').count(), 0)
  await button('Revisar tarefa').click()
  await button('Ver prévia da tarefa').click()
  await button('Confirmar e salvar .ics').click()
  await page.waitForFunction(() => window.calls.length === 4)
  const fresh = (await calls()).at(-1)
  assert.equal(fresh.command, 'save_file')
  assert.equal(fresh.args.taskRevision, 10)
  assert.match(Buffer.from(fresh.args.base64, 'base64').toString(), /SUMMARY:Ação nova/)
  assert.deepEqual(errors, [])
  console.log('ok', engine.name(), process.env.LINGUA || 'pt')
} finally {
  await browser.close()
}
