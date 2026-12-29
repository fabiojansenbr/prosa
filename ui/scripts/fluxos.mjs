// Percorre os fluxos principais no navegador, contra o backend de mentira.
// Uso: npm run build && npm run fluxos
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import * as playwright from 'playwright-core'
import { preview } from 'vite'
import { locale, url } from './idioma.mjs'

const server = await preview({ root: resolve(import.meta.dirname, '..'), preview: { port: 4327 }, logLevel: 'error' })
const base = server.resolvedUrls.local[0]
// MOTOR=webkit aproxima o WebKitGTK e o WKWebView, que são os motores do Tauri no Linux e no macOS.
const browser = await playwright[process.env.MOTOR ?? 'chromium'].launch({ args: !process.env.MOTOR || process.env.MOTOR === 'chromium' ? ['--disable-gpu'] : [], executablePath: process.env.EXECUTAVEL })
let failed = 0

async function flow(name, path, run, again = !!process.env.CI) {
  const context = await browser.newContext({ viewport: { width: 1040, height: 800 }, locale, acceptDownloads: true })
  const page = await context.newPage()
  page.setDefaultTimeout(4000)
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  try {
    await page.goto(url(base + path))
    await page.waitForTimeout(250)
    await run(page)
    assert.deepEqual(errors, [])
    console.log(`ok    ${name}`)
  } catch (e) {
    // A máquina do CI às vezes trava por segundos; um defeito de verdade falha duas vezes.
    if (again) {
      console.log(`de novo ${name}: ${e.message.split('\n')[0]}`)
      await context.close()
      return flow(name, path, run, false)
    }
    failed++
    console.log(`FALHA ${name}\n      ${e.message.split('\n').slice(0, 6).join('\n      ')}`)
  }
  await context.close()
}
const button = (p, name, exact = true) => p.getByRole('button', { name, exact })
const gone = (l) => l.waitFor({ state: 'detached' })
/** Relê as preferências do backend, como ao voltar para a janela. */
const reread = async (p) => {
  await p.waitForTimeout(400)
  await p.evaluate(() => window.dispatchEvent(new Event('focus')))
  await p.waitForTimeout(100)
}

await flow('permissão perdida e recuperada', '?estado=mac', async (p) => {
  await p.getByText(/Autorize Acessibilidade/).waitFor()
  await button(p, 'Autorizar').click()
  await gone(button(p, 'Autorizar'))
  await button(p, 'Ajustes', false).first().click()
  await p.getByText('Acessibilidade — acesso permitido').waitFor()
})
for (const path of ['ajustes', 'boas-vindas&passo=4']) {
  await flow(`recuperar acesso no macOS em ${path}`, `?estado=mac&pagina=${path}`, async (p) => {
    const hint = p.getByText(/Ajustes do Sistema > Privacidade e Segurança/)
    await hint.waitFor()
    await button(p, 'Autorizar').click()
    await gone(hint)
  })
}
await flow('permissão pendente fora do macOS', '?estado=vazio&pagina=ajustes', async (p) => {
  await p.getByText('Acessibilidade — sem acesso').waitFor()
  assert.equal(await p.getByText(/Ajustes do Sistema/).count(), 0)
})
await flow('último atalho e links de Sobre', '?pagina=ajustes', async (p) => {
  const remove = p.getByRole('button', { name: /^Tirar .* de Ditar$/ })
  await remove.first().click()
  assert.equal(await p.getByText(/nenhuma tecla inicia/).count(), 0)
  await remove.first().click()
  await p.getByText(/nenhuma tecla inicia/).waitFor()
  assert.equal(await p.getByText('Permissões', { exact: true }).count(), 0)
  await p.evaluate(() => { window.open = (u) => { window.lastUrl = u } })
  await button(p, 'Ver versões novas').click()
  await p.waitForFunction(() => window.lastUrl?.endsWith('/releases'))
  await button(p, 'Relatar um problema').click()
  await p.waitForFunction(() => window.lastUrl?.includes('/issues/new?body='))
})
await flow('relatório no histórico omite os detalhes da falha', '?pagina=historico', async (p) => {
  await p.evaluate(() => { window.open = (u) => { window.lastUrl = u } })
  await p.getByText('Sem conexão com Groq').first().click()
  await button(p, 'Relatar um problema').click()
  await p.waitForFunction(() => window.lastUrl)
  const body = new URL(await p.evaluate(() => window.lastUrl)).searchParams.get('body')
  assert.match(body, /Erro: Conexão$/)
  assert.doesNotMatch(body, /Groq|store.rs|code/)
})
await flow('perfil parcial por categoria', '?pagina=estilo', async (p) => {
  await p.getByText('Falta 1 ditado revisado.').waitFor()
  await p.getByText('Faltam 3 ditados revisados.').waitFor()
  await p.getByText(/suficientes para a próxima análise/).waitFor()
})
await flow('Ctrl+número troca de página', '', async (p) => {
  await p.keyboard.press('Control+3')
  await p.getByRole('heading', { name: 'Dicionário' }).waitFor()
  assert.equal(await p.title(), 'Dicionário, Prosa')
})
await flow('preferência é salva e relida', '?pagina=ajustes', async (p) => {
  await p.getByRole('switch', { name: 'Silenciar outros apps' }).check()
  await p.getByLabel('Limite por ditado').fill('999')
  await p.getByLabel('Limite por ditado').press('Tab')
  await reread(p)
  assert.equal(await p.getByRole('switch', { name: 'Silenciar outros apps' }).isChecked(), true)
  assert.equal(await p.getByLabel('Limite por ditado').inputValue(), '60')
  await p.getByLabel('Limite por ditado').fill('')
  await p.getByLabel('Limite por ditado').press('Tab')
  assert.equal(await p.getByLabel('Limite por ditado').inputValue(), '60')
})
await flow('captura de teclas, recusa e botão do mouse', '?pagina=ajustes', async (p) => {
  await button(p, 'Adicionar atalho para Ditar').click()
  await p.keyboard.press('Shift+KeyA')
  await p.getByText('Dispararia durante a digitação').waitFor()
  await p.keyboard.press('Control+Alt+KeyD')
  await p.getByText('Ctrl esq. + D', { exact: false }).or(p.getByText('Option esq. + Ctrl esq. + D')).first().waitFor()
  await button(p, 'Adicionar atalho para Perguntar').click()
  await p.locator('.alvo').click({ button: 'middle' })
  await p.getByText('Botão do meio').waitFor()
  await button(p, 'Adicionar atalho para Traduzir').click()
  await p.getByLabel('Escrever o atalho').fill('altgr')
  await button(p, 'Usar').click()
  await p.getByText('Já é o atalho de ditar').waitFor()
  await p.locator('.alvo').focus()
  await p.keyboard.press('Escape')
  await gone(p.locator('.alvo'))
})
await flow('idiomas: busca, teclado, mover e arrastar', '?pagina=ajustes', async (p) => {
  const names = () => p.locator('ol.ordenada .nome').allInnerTexts().then((l) => l.map((t) => t.split(/\s/)[0]))
  const box = p.getByRole('combobox', { name: 'Adicionar em Traduzir para' })
  await box.fill('alem')
  await box.press('Enter')
  assert.deepEqual(await names(), ['Inglês', 'Espanhol', 'Japonês', 'Alemão'])
  await box.press('Escape')
  await button(p, 'Subir Alemão').click()
  assert.deepEqual(await names(), ['Inglês', 'Espanhol', 'Alemão', 'Japonês'])
  const from = await p.locator('ol.ordenada .pega').nth(3).boundingBox()
  const to = await p.locator('ol.ordenada li').first().boundingBox()
  await p.mouse.move(from.x + 8, from.y + 8)
  await p.mouse.down()
  await p.mouse.move(from.x + 8, to.y + 10, { steps: 8 })
  await p.mouse.up()
  assert.deepEqual(await names(), ['Japonês', 'Inglês', 'Espanhol', 'Alemão'])
  await reread(p)
  assert.deepEqual(await names(), ['Japonês', 'Inglês', 'Espanhol', 'Alemão'])
})
await flow('dicionário: adicionar, repetir, corrigir, lote, desfazer', '?pagina=dicionario', async (p) => {
  const add = async (w) => (await p.getByLabel('Palavra nova').fill(w), await p.keyboard.press('Enter'))
  await add('Quixadá')
  await button(p, 'Quixadá').waitFor()
  await add('quixadá')
  await p.getByText('já está no dicionário').waitFor()
  await button(p, 'Quixadá').click()
  await p.getByLabel('Corrigir Quixadá').fill('Quixeramobim')
  await p.keyboard.press('Enter')
  await button(p, 'Quixeramobim').waitFor()
  await p.getByLabel('Escolher Quixeramobim').check()
  await p.getByLabel('Escolher Rafa').check()
  await button(p, 'Apagar').click()
  await gone(button(p, 'Rafa'))
  await button(p, 'Desfazer').click()
  await button(p, 'Rafa').waitFor()
  await p.getByLabel('Escolher Rafa').check()
  await button(p, 'Apagar').click()
  await button(p, 'Fechar aviso').click()
  await p.keyboard.press('Control+1')
  await p.keyboard.press('Control+3')
  await button(p, 'Quixeramobim').waitFor()
  assert.equal(await button(p, 'Rafa').count(), 0)
})
await flow('dicionário: CSV vai e volta', '?pagina=dicionario', async (p) => {
  await p.locator('input[type=file]').setInputFiles({ name: 'a.csv', mimeType: 'text/csv', buffer: Buffer.from('Xingu\nIguaçu\n') })
  await p.getByText('2 palavras novas.').waitFor()
  const [file] = await Promise.all([p.waitForEvent('download'), button(p, 'Exportar').click()])
  const csv = await readFile(await file.path(), 'utf8')
  assert.match(csv, /^palavra\nXingu\nIguaçu\nHyprland\n/)
})
await flow('histórico: busca, repetir, apagar com desfazer, mais antigos', '?pagina=historico', async (p) => {
  assert.equal(await p.locator('article').count(), 50)
  await button(p, 'Mostrar mais antigos').click()
  await p.waitForFunction(() => document.querySelectorAll('article').length === 77)
  await p.getByRole('radio', { name: 'Falhas' }).check({ force: true })
  await p.waitForFunction(() => document.querySelectorAll('article').length === 2)
  await p.locator('.cabeca').first().click()
  await button(p, 'Repetir').click()
  await p.getByText('Agora foi.').waitFor()
  await p.getByRole('radio', { name: 'Tudo' }).check({ force: true })
  await p.getByLabel('Buscar no histórico').fill('migracao')
  await p.waitForFunction(() => document.querySelectorAll('article').length === 1)
  if (!(await button(p, 'Copiar').count())) await p.locator('.cabeca').first().click()
  await button(p, 'Apagar').click()
  await p.getByText('Nada encontrado').waitFor()
  await button(p, 'Desfazer').click()
  await p.waitForFunction(() => document.querySelectorAll('article').length === 1)
})
await flow('incertas: teclado, sugestão, edição sem aprendizado e desfazer', '?pagina=historico&estado=incertas', async (p) => {
  await p.locator('article .cabeca').first().click()
  const uncertain = button(p, 'Revisar palavra incerta “Hiprland”')
  await uncertain.focus()
  await p.keyboard.press('Enter')
  const suggestion = button(p, 'Hyprland')
  await suggestion.waitFor()
  assert.equal(await suggestion.evaluate((el) => el === document.activeElement), true)
  await p.keyboard.press('Escape')
  await gone(suggestion)
  assert.equal(await uncertain.evaluate((el) => el === document.activeElement), true)
  await uncertain.click()
  await suggestion.click()
  const text = p.getByRole('region', { name: 'Texto completo' })
  await p.getByText('Histórico atualizado e correção registrada.').waitFor()
  assert.equal(await text.textContent(), 'Vamos usar Hyprland amanhã.')
  const undo = button(p, 'Desfazer correção')
  assert.equal(await undo.evaluate((el) => el === document.activeElement), true)
  await p.keyboard.press('Enter')
  await uncertain.waitFor()
  assert.equal(await text.textContent(), 'Vamos usar Hiprland amanhã.')
  assert.equal(await uncertain.evaluate((el) => el === document.activeElement), true)
  await uncertain.click()
  await p.getByLabel('Aprender esta correção no dicionário').uncheck()
  const input = p.getByLabel('Grafia correta')
  await input.fill('abc@def')
  assert.ok(await button(p, 'Corrigir').isDisabled())
  await input.fill('Hyprlândia')
  await input.press('Enter')
  await p.getByText('Correção salva apenas no histórico.').waitFor()
  assert.equal(await text.textContent(), 'Vamos usar Hyprlândia amanhã.')
  await p.getByText('Bruto', { exact: true }).click()
  assert.equal(await text.textContent(), 'vamos usar Hiprland amanhã')
  await p.getByText('Revisado', { exact: true }).click()
  await undo.click()
  await uncertain.waitFor()
})

await flow('histórico: encurtar o prazo e apagar tudo pedem confirmação', '?pagina=historico', async (p) => {
  await p.getByRole('combobox', { name: /Guardar textos/ }).selectOption('week')
  await button(p, 'Voltar').click()
  assert.equal(await p.getByRole('combobox', { name: /Guardar textos/ }).inputValue(), 'forever')
  await p.getByRole('combobox', { name: /Guardar textos/ }).selectOption('week')
  await button(p, 'Mudar e apagar').click()
  await p.waitForTimeout(100)
  assert.equal(await p.getByRole('combobox', { name: /Guardar textos/ }).inputValue(), 'week')
  await button(p, 'Apagar todo o histórico').click()
  await button(p, 'Apagar tudo').click()
  await p.getByText('O que você ditar aparece aqui').waitFor()
})
await flow('chave não volta para a tela', '?pagina=modelos', async (p) => {
  await p.getByRole('radio', { name: /Deepgram/ }).check()
  await p.getByLabel('Chave de Deepgram').fill('segredo-123')
  await button(p, 'Guardar').click()
  await p.getByText('A chave está no cofre do sistema.').first().waitFor()
  assert.equal(await p.evaluate(() => document.documentElement.outerHTML.includes('segredo-123') || [...document.querySelectorAll('input')].some((i) => i.value.includes('segredo'))), false)
  await button(p, 'Testar').first().click()
  await p.getByText('Chave ou login recusado').waitFor()
})
await flow('chave de servidor próprio: uma por função e por endereço', '?pagina=modelos', async (p) => {
  const section = (name) => p.getByRole('region', { name })
  const [stt, llm] = [section('Transcrição'), section('Revisão')]
  const key = (s) => s.getByLabel('Chave de Servidor próprio')
  for (const s of [stt, llm]) {
    await s.getByRole('radio', { name: /Servidor próprio/ }).check()
    await s.getByText('Preencha o endereço antes da chave').waitFor()
    assert.equal(await key(s).count(), 0)
    await s.getByLabel('Endereço').fill('https://ia.exemplo.com/v1')
  }
  await key(stt).fill('segredo-da-transcricao')
  await button(stt, 'Guardar').click()
  await stt.getByText('A chave está no cofre do sistema.').waitFor()
  await p.waitForTimeout(600)
  assert.equal(await key(llm).count(), 1, 'a revisão não herda a chave da transcrição')
  await stt.getByLabel('Endereço').fill('https://outro.exemplo.com/v1')
  await key(stt).waitFor()
  await stt.getByLabel('Endereço').fill('https://ia.exemplo.com/v2')
  await stt.getByText('A chave está no cofre do sistema.').waitFor()
})
await flow('servidor em http:// fora daqui: aviso e confirmação antes de guardar a chave', '?pagina=modelos', async (p) => {
  const s = p.getByRole('region', { name: 'Transcrição' })
  await s.getByRole('radio', { name: /Servidor próprio/ }).check()
  await s.getByLabel('Endereço').fill('http://127.0.0.1:9000/v1')
  assert.equal(await s.getByText('Conexão sem criptografia').count(), 0)
  await s.getByLabel('Endereço').fill('http://192.168.0.7:9000/v1')
  await s.getByText('Conexão sem criptografia').waitFor()
  await s.getByLabel('Chave de Servidor próprio').fill('segredo')
  await button(s, 'Guardar').click()
  await p.locator('dialog[open]').getByText('até 192.168.0.7:9000').waitFor()
  await button(p, 'Voltar').click()
  await p.waitForTimeout(500)
  assert.equal(await s.getByText('A chave está no cofre do sistema.').count(), 0)
  await button(s, 'Guardar').click()
  await button(p, 'Guardar mesmo assim').click()
  await s.getByText('A chave está no cofre do sistema.').waitFor()
})
await flow('transcrição local: sugere fixar o idioma e deixa voltar', '?pagina=modelos', async (p) => {
  const s = p.getByRole('region', { name: 'Transcrição' })
  await s.getByRole('radio', { name: /Neste computador/ }).check()
  await button(s, 'Usar só Português (Brasil)').click()
  await s.getByText('Idioma fixo').waitFor()
  await reread(p)
  await button(s, 'Detectar a cada ditado').click()
  await button(s, 'Usar só Português (Brasil)').waitFor()
  await s.getByLabel('Onde rodar').selectOption('cpu')
  await s.getByLabel('Soltar a memória').selectOption({ label: 'Nunca' })
  await s.getByRole('switch', { name: 'Mostrar o texto enquanto falo' }).check()
  await s.getByText('Usar um arquivo meu').press('Enter')
  await s.getByLabel('Arquivo do modelo').fill('/dados/modelo.bin')
  await reread(p)
  await s.getByText('Rodando no processador · Arquivo próprio').waitFor()
  assert.equal(await s.getByLabel('Soltar a memória').inputValue(), '0')
  assert.ok(await s.getByRole('switch').isChecked())
})
await flow('modelo local: perfis, threads e memória respeitam as escolhas manuais', '?pagina=modelos&local=pronto', async (p) => {
  const profile = p.getByLabel('Perfil de transcrição')
  const threads = p.getByLabel('Threads do processador')
  const adaptive = p.getByRole('switch', { name: 'Liberar a memória mais cedo' })
  assert.equal(await profile.inputValue(), 'balanced')
  assert.equal(await threads.inputValue(), '0')
  assert.equal(await threads.getByRole('option').count(), 17)
  assert.equal(await adaptive.isChecked(), false)
  await profile.selectOption('fast')
  await threads.selectOption('16')
  await adaptive.check()
  await reread(p)
  assert.equal(await profile.inputValue(), 'fast')
  assert.equal(await threads.inputValue(), '16')
  assert.equal(await adaptive.isChecked(), true)
  await profile.selectOption('accurate')
  await p.getByLabel('Soltar a memória').selectOption('0')
  await reread(p)
  assert.equal(await profile.inputValue(), 'accurate')
  assert.equal(await adaptive.count(), 0)
})
await flow('calibração: arquivo próprio sem download e troca do arquivo', '?pagina=modelos&local=vazio', async (p) => {
  const start = button(p, 'Calibrar')
  assert.ok(await start.isDisabled())
  await p.getByText('Usar um arquivo meu').click()
  const file = p.getByLabel('Arquivo do modelo')
  await file.fill('/dados/modelo.bin')
  await start.click()
  const results = p.getByLabel('Resultados da calibração')
  await results.waitFor()
  assert.ok((await results.locator('option').allTextContents()).every(label => label.includes('Arquivo próprio')))
  await button(p, 'Aplicar configuração').click()
  await reread(p)
  assert.equal(await file.inputValue(), '/dados/modelo.bin')
  assert.equal(await p.getByLabel('Onde rodar').inputValue(), 'gpu')
  await start.click()
  await results.waitFor()
  await file.fill('/dados/outro.bin')
  await gone(results)
})
await flow('calibração: falha preserva o aparelho e as threads', '?pagina=modelos&local=pronto&calibrar=erro', async (p) => {
  await p.getByLabel('Onde rodar').selectOption('cpu')
  await p.getByLabel('Threads do processador').selectOption('3')
  await button(p, 'Calibrar').click()
  await p.getByText('O Prosa teve um erro interno').waitFor()
  await button(p, 'Calibrar').click({ trial: true })
  assert.equal(await p.getByLabel('Onde rodar').inputValue(), 'cpu')
  assert.equal(await p.getByLabel('Threads do processador').inputValue(), '3')
  assert.equal(await button(p, 'Aplicar configuração').count(), 0)
})
await flow('modelo local: cancelar, retomar, escolher e confirmar antes de apagar', '?pagina=modelos&local=pronto', async (p) => {
  const row = p.locator('li').filter({ hasText: 'Preciso compacto' })
  await button(row, 'Baixar').click()
  await p.waitForFunction(() => document.querySelector('progress')?.value > 0)
  await button(row, 'Cancelar').click()
  await button(row, 'Retomar').click()
  await row.getByText('Selecionado').waitFor()
  await button(p, 'Usar').first().click()
  await button(row, 'Usar').waitFor()
  await button(row, 'Apagar').click()
  await p.keyboard.press('Escape')
  await button(row, 'Apagar').click()
  await button(p, 'Apagar modelo').click()
  await button(row, 'Baixar').waitFor()
})
await flow('modelo local: avisa antes se não couber', '?pagina=boas-vindas&passo=2&local=espaco', async (p) => {
  await p.getByText('Espaço insuficiente').waitFor()
  assert.equal(await button(p, 'Baixar', false).count(), 0)
})
await flow('modelo local: falha de rede deixa tentar de novo', '?pagina=boas-vindas&passo=2&local=rede', async (p) => {
  await button(p, 'Baixar o modelo recomendado (874 MB)').click()
  await p.getByText('Sem conexão com o servidor dos modelos').waitFor()
  // Espera o botão aceitar um clique, sem clicar.
  await button(p, 'Baixar', false).click({ trial: true })
})
await flow('modelo local: tentar a placa de novo', '?pagina=modelos&local=placa', async (p) => {
  await p.getByText('Rodando no processador').waitFor()
  await button(p, 'Tentar a placa de novo').click()
  await p.getByText('Rodando em Apple M2').waitFor()
})
await flow('modelo local: escolher um mais leve', '?pagina=modelos&local=lento', async (p) => {
  await button(p, 'Baixar Equilibrado', false).click()
  await p.locator('li').filter({ hasText: 'Para computador sem placa' }).getByText('Selecionado').waitFor()
})
await flow('boas-vindas: prática espera o motor enquanto o download continua', '?pagina=boas-vindas&passo=2', async (p) => {
  await button(p, 'Baixar o modelo recomendado (874 MB)').click()
  await button(p, 'Continuar').click()
  await button(p, 'Prática').click()
  await p.getByRole('progressbar').waitFor()
  assert.equal(await button(p, 'Gravar sem o atalho').count(), 0)
  await p.getByText('Preparando o modelo…').waitFor()
  await button(p, 'Gravar sem o atalho').first().waitFor()
})
await flow('boas-vindas: na nuvem a prática não espera o motor', '?pagina=boas-vindas&passo=2', async (p) => {
  await p.getByRole('radio', { name: /Groq/ }).check()
  await button(p, 'Prática').click()
  await button(p, 'Gravar sem o atalho').first().waitFor()
})
await flow('faixa: prévia só visual e limpa ao encerrar', 'faixa.html?indicador=bar&cena=parcial', async (p) => {
  const preview = p.getByText('Pode ser às nove?')
  assert.equal(await preview.getAttribute('aria-hidden'), 'true')
  await p.setViewportSize({ width: 560, height: 48 })
  assert.ok(await preview.evaluate(e => {
    const range = document.createRange()
    range.selectNodeContents(e)
    const text = range.getBoundingClientRect()
    const box = e.getBoundingClientRect()
    return text.left < box.left && Math.abs(text.right - box.right) < 1 && text.height <= box.height
  }))
  await button(p, 'Encerrar').click()
  await gone(preview)
})
await flow('faixa: sem a preferência o texto parcial não aparece', '', async (p) => {
  const calls = await tauri(p, 'faixa.html')
  await p.evaluate(() => {
    window.fire('state', { phase: 'recording', mode: 'dictate', elapsed_ms: 0, remaining_ms: 9e5, where: 'local', text_where: '' })
    window.fire('partial', { text: 'Esta frase é só uma prévia' })
  })
  await button(p, 'Encerrar').waitFor()
  assert.equal(await p.getByText('Esta frase é só uma prévia').count(), 0)
  assert.deepEqual(await calls('copy'), [])
})
await flow('trecho de uma pergunta aparece no histórico', '?pagina=historico', async (p) => {
  await p.locator('article .cabeca').nth(1).click()
  await p.getByText('Trecho que estava selecionado').click()
  await p.getByText('readers do not block writers').waitFor()
  assert.equal((await p.locator('.integra').innerText()).includes('**'), false)
})
await flow('cartão com números sai em PNG 1200x630', '', async (p) => {
  await button(p, 'Fazer cartão').click()
  await p.waitForTimeout(300)
  const [file] = await Promise.all([p.waitForEvent('download'), button(p, 'Salvar PNG').click()])
  const png = await readFile(await file.path())
  assert.equal(png.subarray(1, 4).toString(), 'PNG')
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1200, 630])
})
await flow('a conta do tempo poupado refaz com outra velocidade', '', async (p) => {
  const before = await p.locator('.grande').innerText()
  await p.getByLabel('Sua velocidade de digitação').fill('30')
  await p.keyboard.press('Enter')
  await p.waitForFunction((b) => document.querySelector('.grande').innerText !== b, before)
})
await flow('mapa de atividade pelas setas', '', async (p) => {
  const map = p.getByRole('slider')
  await map.focus()
  const last = await map.getAttribute('aria-valuetext')
  await map.press('ArrowLeft')
  assert.notEqual(await map.getAttribute('aria-valuetext'), last)
})
for (const [language, show, table, remove, confirm, empty, median] of [
  ['pt', 'Ver medições', 'Tempos do ditado', 'Apagar medições', 'Apagar', 'Ainda não há medições de ditado.', '10,5 ms'],
  ['en', 'Show measurements', 'Dictation times', 'Clear measurements', 'Delete', 'No dictation measurements yet.', '10.5 ms'],
  ['es', 'Ver mediciones', 'Tiempos del dictado', 'Borrar mediciones', 'Eliminar', 'Aún no hay mediciones de dictado.', '10,5 ms'],
]) {
  await flow(`diagnóstico em ${language}: medições da sessão e limpeza`, `?lingua=${language}`, async (p) => {
    await button(p, show).press('Enter')
    const times = p.getByRole('table', { name: table })
    await times.waitFor()
    assert.equal(await times.locator('tbody tr').count(), 5)
    assert.deepEqual(await times.locator('tbody tr').first().locator('td').allInnerTexts(), ['20', median, '19 ms'])
    assert.deepEqual(await times.locator('tbody tr').nth(2).locator('td').allInnerTexts(), ['8', '265 ms', '584 ms'])
    await button(p, remove).click()
    await button(p.getByRole('dialog'), confirm).click()
    await p.getByText(empty).waitFor()
    assert.equal(await times.count(), 0)
    assert.equal(await button(p, remove).isDisabled(), true)
  })
}
await flow('boas-vindas do começo ao fim', '?pagina=boas-vindas', async (p) => {
  for (const title of ['Quem transcreve a sua fala', 'Quem revisa o texto', 'Microfone', 'Atalhos', 'Três exercícios curtos']) {
    await button(p, 'Continuar').click()
    await p.getByRole('heading', { name: title, level: 1 }).waitFor()
    if (title === 'Quem transcreve a sua fala') await button(p, 'Baixar o modelo recomendado (874 MB)').click()
  }
  await button(p, 'Gravar sem o atalho').first().click()
  await button(p, 'Encerrar').first().click()
  await p.getByText('Feito').waitFor()
  await button(p, 'Abrir o Prosa').click()
  await p.getByText('Tempo poupado').waitFor()
})
await flow('faixa: encerrar, trocar idioma e cancelar', 'faixa.html?cena=traduzindo', async (p) => {
  await p.locator('div.faixa').hover()
  await p.getByRole('radio', { name: 'Espanhol' }).click()
  assert.equal(await p.getByRole('radio', { name: 'Espanhol' }).getAttribute('aria-checked'), 'true')
  await button(p, 'Encerrar').click()
  await p.getByText('Escrevendo o texto').waitFor({ state: 'attached' })
  // Sem um dos botões a cápsula encolhe e pode sair de baixo do mouse.
  await p.mouse.move(0, 0)
  await p.locator('div.faixa').hover()
  await button(p, 'Cancelar', false).click()
  await gone(button(p, 'Cancelar', false))
})
await flow('faixa: diz para onde vai o áudio e, depois, o texto', 'faixa.html?indicador=bar&cena=gravando', async (p) => {
  await p.getByText('Áudio: Groq, na nuvem').waitFor()
  assert.equal(await p.getByText('Texto:').count(), 0)
  await button(p, 'Encerrar').click()
  await p.getByText('Texto: Claude Code, na nuvem').waitFor()
  await p.goto(url(base + 'faixa.html?indicador=bar&cena=processando-literal'))
  await p.getByText('Texto: sem IA').waitFor()
})
await flow('faixa: contagem do último minuto desce sozinha', 'faixa.html?cena=final', async (p) => {
  const read = async () => Number((await p.locator('.tempo').innerText()).match(/0:(\d\d)/)[1])
  const a = await read()
  await p.waitForTimeout(2200)
  assert.ok(a - (await read()) >= 2)
})
await flow('faixa: repetir depois do erro', 'faixa.html?cena=erro', async (p) => {
  await button(p, 'Repetir').click()
  await p.getByText('O texto foi copiado').waitFor()
})
await flow('faixa: erro sem áudio não oferece repetir', 'faixa.html?cena=sem-audio', async (p) => {
  await p.getByText('Nada foi inserido.').waitFor()
  assert.equal(await button(p, 'Repetir').count(), 0)
})
await flow('cartão: HTML da resposta não vira elemento', 'cartao.html', async (p) => {
  await p.getByText('<script>alert("isto é só texto")</script>').waitFor()
  assert.equal(await p.locator('.md script').count(), 0)
  await button(p, 'Copiar').click()
  await p.getByText('Copiado').waitFor()
})

// Ponte falsa no lugar do Tauri: confere nomes e argumentos do que sai para o Rust.
async function tauri(p, path) {
  await p.addInitScript(() => {
    const language = new URLSearchParams(location.search).get('lingua') || 'pt'
    const cfg = {
      interface: language,
      onboarded: true, live_text: false, voice_profile: false, skip_ready: false, developer_mode: false, short_words: 5,
      stt: { local_device: '', local_idle_minutes: 30, local_threads: 0, local_profile: 'balanced', local_adaptive_idle: false, kind: 'local', model: '', base_url: '', languages: [], local_model_path: '' },
      llm: { kind: 'ollama', model: '', base_url: '', web_search: true }, cleanup: 'full', app_rules: [],
      shortcuts: { dictate: ['AltRight'], ask: [], translate: [], cancel: ['Escape'] }, translate_targets: ['en'], microphone: '',
      sounds: true, mute_others: false, whisper_boost: true, terminal_lines: false, updates: 'notify', max_minutes: 15, tap_ms: 300, retention: 'forever', keep_audio: true,
      learn_style: true, learn_words: true, send_app_context: true, cjk_latin_space: false, typing_wpm: 45, sites: [], theme: 'system', strip_edge: 'bottom', indicator: 'bar', pill_edge: 'bottom', autostart: false,
    }
    const reply = {
      language,
      get_config: cfg, word_packs_list: [], project_words_list: [], words_list: [{ id: 1, word: 'Prosa', source: 'manual' }], history_list: [], style_get: { profiles: [], remaining: { chat: 5, email: 5, code: 5, docs: 5, other: 5 } }, microphones: [],
      get_status: { phase: 'idle', mode: 'dictate', elapsed_ms: 0, remaining_ms: 0, where: 'local', text_where: 'local', card: { title: 'T', source: '', body: '**corpo** e `a ** b`', markdown: true } },
      stats: { sessions: 0, words: 0, minutes: 0, avg_wpm: 0, saved_minutes: 0, typing_wpm: 45, active_days: 0, current_streak: 0, longest_streak: 0, heatmap: [] },
      save_file: '/tmp/prosa.csv',
      system_theme: { mode: 'dark', colors: { background: '#1a1b26', foreground: '#a9b1d6', accent: '#7aa2f7' } },
      strip_ready: true,
    }
    window.calls = []
    window.handlers = {}
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
      transformCallback: (fn) => ((window.cb ??= []).push(fn), window.cb.length - 1),
      unregisterCallback: () => {},
      invoke: async (cmd, args) => {
        window.calls.push([cmd, args])
        // A janela e o teste do microfone ouvem o mesmo erro.
        if (cmd === 'plugin:event|listen') {
          const listeners = window.handlers[args.event] ??= new Set()
          listeners.add(args.handler)
          return args.handler
        }
        if (cmd === 'plugin:event|unlisten') window.handlers[args.event]?.delete(args.eventId)
        if (window.hold?.[cmd]) await new Promise((done) => ((window.release ??= {})[cmd] = done))
        if (window.slow) await new Promise((done) => setTimeout(done, window.slow))
        return structuredClone({ ...reply, ...window.instead?.(reply) }[cmd] ?? null)
      },
    }
    window.fire = (event, payload) => {
      for (const id of window.handlers[event]) window.cb[id]({ event, id, payload })
    }
  })
  await p.goto(url(base + path))
  await p.waitForTimeout(300)
  // A ponte é carregada sob demanda, então a chamada sai logo depois do clique.
  return async (cmd) => (await p.waitForTimeout(80), p.evaluate((c) => window.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd))
}
for (const [lang, title, area, languageName, install, uninstall] of [
  ['pt', 'Pacotes de vocabulário', 'Tecnologia', 'Português', 'Instalar', 'Desinstalar'],
  ['en', 'Vocabulary packs', 'Technology', 'English', 'Install', 'Uninstall'],
  ['es', 'Paquetes de vocabulario', 'Tecnología', 'Español', 'Instalar', 'Desinstalar'],
]) {
  await flow(`pacotes: prévia e remoção preservam o termo pessoal em ${lang}`, `?pagina=dicionario&lingua=${lang}`, async (p) => {
    await p.setViewportSize({ width: 420, height: 620 })
    const heading = p.locator('summary').filter({ hasText: title })
    await heading.press('Enter')
    await p.locator('summary').filter({ hasText: area }).press('Space')
    await p.getByText(/Kubernetes · PostgreSQL/).waitFor()
    const add = button(p, `${install} ${area} · ${languageName}`)
    await add.press('Enter')
    const remove = button(p, `${uninstall} ${area} · ${languageName}`)
    await remove.waitFor()
    assert.equal(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), true)
    const select = p.locator('select').filter({ has: p.locator('option[value=pt]') })
    await select.selectOption(lang === 'pt' ? 'en' : 'pt')
    assert.equal(await remove.count(), 0)
    await select.selectOption(lang)
    await remove.press('Enter')
    await add.waitFor()
    await button(p, 'PostgreSQL').waitFor()
    assert.equal(await button(p, 'Kubernetes').count(), 0)
  })
}
await flow('pacotes: erros permitem nova tentativa e o IPC não recebe o dicionário', '', async (p) => {
  await p.addInitScript(() => {
    let first = true
    let writeFails = true
    window.instead = () => {
      const command = window.calls.at(-1)[0]
      if (command === 'word_packs_list' && first) {
        first = false
        throw new Error('falha de leitura')
      }
      if (command === 'word_pack_set' && writeFails) {
        writeFails = false
        throw new Error('falha de gravação')
      }
      return { word_packs_list: [{ topic: 'law', lang: 'pt', enabled: false, words: ['Acórdão'] }] }
    }
  })
  const calls = await tauri(p, '?pagina=dicionario')
  await p.locator('summary').filter({ hasText: 'Pacotes de vocabulário' }).click()
  await p.getByText('falha de leitura').waitFor()
  await button(p, 'Tentar de novo').click()
  const add = button(p, 'Instalar Direito · Português')
  await add.click()
  await p.getByText('falha de gravação').waitFor()
  await add.press('Enter')
  await button(p, 'Desinstalar Direito · Português').click()
  await add.waitFor()
  assert.deepEqual(await calls('word_pack_set'), [true, true, false].map(enabled => ({ topic: 'law', lang: 'pt', enabled })))
  assert.deepEqual(await calls('words_delete'), [])
})
await flow('projeto: filtros mantêm escolhas, edição e desfazer protegem os termos', '?pagina=dicionario', async (p) => {
  await button(p, 'Escolher pasta').press('Enter')
  const dialog = p.getByRole('dialog')
  await dialog.getByText(/1 termo já está no dicionário/).waitFor()
  assert.ok(await button(dialog, 'Importar seleção').isDisabled())
  await dialog.getByText(/podem ser enviados aos provedores/).waitFor()
  await dialog.getByRole('checkbox', { name: /PedidoCliente/ }).press('Space')
  await dialog.getByRole('combobox').selectOption('library')
  await dialog.getByText(/1 oculto pelos filtros/).waitFor()
  const visible = dialog.getByRole('checkbox', { name: 'Selecionar termos visíveis' })
  await visible.check()
  await dialog.getByText(/3 selecionados/).waitFor()
  await visible.uncheck()
  await dialog.getByText(/1 selecionado/).waitFor()
  const search = dialog.getByRole('searchbox')
  await search.fill('XXX')
  await dialog.getByText('Nenhum termo corresponde aos filtros.').waitFor()
  assert.ok(await visible.isDisabled())
  await search.fill('svelte')
  await visible.check()
  await dialog.getByText(/2 selecionados/).waitFor()
  await button(dialog, 'Importar seleção').press('Enter')
  await button(p, 'SvelteKit').waitFor()
  await p.getByRole('radio', { name: 'De projetos' }).check({ force: true })
  await gone(button(p, 'Tauri'))
  await button(p, 'PedidoCliente').waitFor()
  assert.equal(await button(p, 'Zod').count(), 0)
  await p.getByText('1 importação de pasta').click()
  await button(p, 'PedidoCliente').click()
  await p.getByLabel('Corrigir PedidoCliente').fill('PedidoDoCliente')
  await p.keyboard.press('Enter')
  await gone(button(p, 'PedidoCliente'))
  await p.locator('details').filter({ hasText: /· 1 termo\b/ }).waitFor()
  const remove = p.getByRole('button', { name: /Remover importação/ })
  await p.getByLabel('Escolher SvelteKit').check()
  await button(p, 'Apagar').click()
  assert.ok(await remove.isDisabled())
  await button(p, 'Desfazer').click()
  await button(p, 'SvelteKit').waitFor()
  await remove.click()
  await button(dialog, 'Voltar').click()
  await button(p, 'SvelteKit').waitFor()
  await remove.click()
  await button(dialog, 'Remover').click()
  await p.getByText('Nenhum termo de projeto ainda.').waitFor()
  await p.getByRole('radio', { name: 'Todas' }).check({ force: true })
  await button(p, 'PedidoDoCliente').waitFor()
  await button(p, 'Tauri').waitFor()
  assert.equal(await button(p, 'SvelteKit').count(), 0)
})
for (const [lang, choose, submit, cancel] of [
  ['pt', 'Escolher pasta', 'Importar seleção', 'Cancelar'],
  ['en', 'Choose folder', 'Import selection', 'Cancel'],
  ['es', 'Elegir carpeta', 'Importar selección', 'Cancelar'],
]) {
  await flow(`projeto: cancelamento, nova prévia e confirmação explícita em ${lang}`, `?pagina=dicionario&lingua=${lang}`, async (p) => {
    const dialog = p.getByRole('dialog')
    await button(p, choose).click()
    await dialog.getByRole('checkbox', { name: /SvelteKit/ }).check()
    await button(dialog, cancel).click()
    await gone(dialog)
    assert.equal(await button(p, 'SvelteKit').count(), 0)
    await button(p, choose).click()
    await button(dialog, submit).waitFor()
    assert.ok(await button(dialog, submit).isDisabled())
    await dialog.getByRole('checkbox', { name: /SvelteKit/ }).check()
    await button(dialog, submit).click()
    await button(p, 'SvelteKit').waitFor()
  })
}
await flow('projeto: descartar ao sair, inclusive se a pasta só retornar depois', '', async (p) => {
  const calls = await tauri(p, '?pagina=dicionario')
  await p.evaluate(() => {
    window.hold = { project_words_pick: true }
    window.instead = () => ({ project_words_pick: { token: 'tardia', name: 'loja', terms: [], existing: 0, files: 0, limited: true } })
  })
  await button(p, 'Escolher pasta').click()
  await p.waitForFunction(() => window.release?.project_words_pick)
  await p.keyboard.press('Control+1')
  await gone(button(p, 'Escolher pasta'))
  await p.evaluate(() => {
    window.hold = {}
    window.release.project_words_pick()
  })
  assert.deepEqual(await calls('project_words_discard'), [{ token: 'tardia' }])
  await p.keyboard.press('Control+3')
  await button(p, 'Escolher pasta').click()
  await p.getByText(/Nenhuma sugestão nova nesta pasta/).waitFor()
  await p.getByText(/A leitura atingiu o limite/).waitFor()
  await p.keyboard.press('Escape')
  await gone(p.getByRole('dialog'))
  assert.equal((await calls('project_words_discard')).length, 2)
  assert.deepEqual(await calls('project_words_apply'), [])
})
await flow('projeto: a confirmação envia só os termos escolhidos e o identificador da prévia', '', async (p) => {
  const calls = await tauri(p, '?pagina=dicionario')
  await p.evaluate(() => {
    window.hold = { project_words_apply: true }
    window.instead = () => ({
      project_words_pick: { token: 'atual', name: 'loja', terms: [
        { word: 'PedidoCliente', count: 10, kind: 'identifier' },
        { word: 'Zod', count: 3, kind: 'library' },
      ], existing: 1, files: 12, limited: false },
      project_words_apply: { added: 0, skipped: 1 },
    })
  })
  await button(p, 'Escolher pasta').click()
  await p.getByRole('checkbox', { name: /PedidoCliente/ }).check()
  assert.deepEqual(await calls('project_words_apply'), [])
  await button(p, 'Importar seleção').click()
  await p.waitForFunction(() => window.release?.project_words_apply)
  assert.ok(await button(p, 'Importar seleção').isDisabled())
  await p.keyboard.press('Escape')
  assert.ok(await p.getByRole('dialog').isVisible())
  await p.evaluate(() => window.release.project_words_apply())
  await p.getByText(/1 termo ignorado/).waitFor()
  assert.deepEqual(await calls('project_words_apply'), [{ token: 'atual', words: ['PedidoCliente'] }])
  assert.deepEqual(await calls('project_words_discard'), [])
})
await flow('projeto: teclado e seleção no limite de 300 sugestões em tela estreita', '', async (p) => {
  const calls = await tauri(p, '?pagina=dicionario')
  await p.setViewportSize({ width: 480, height: 670 })
  await p.evaluate(() => {
    const terms = Array.from({ length: 300 }, (_, i) => ({
      word: 'PedidoCliente' + 's'.repeat(60) + i, count: 300 - i, kind: i % 2 ? 'identifier' : 'library',
    }))
    window.instead = () => ({
      project_words_pick: { token: 'atual', name: 'x'.repeat(230), terms, existing: 1, files: 300, limited: true },
      project_words_apply: { added: 300, skipped: 0 },
    })
  })
  await button(p, 'Escolher pasta').press('Enter')
  const dialog = p.getByRole('dialog')
  await dialog.getByText(/300 sugestões novas/).waitFor()
  assert.ok(await dialog.evaluate((d) => d.scrollWidth <= d.clientWidth + 1))
  assert.ok(await dialog.getByRole('searchbox').evaluate((e) => e === document.activeElement))
  // No WebKit do macOS, Option+Tab inclui as caixas de seleção na navegação.
  const tab = process.platform === 'darwin' && process.env.MOTOR === 'webkit' ? 'Alt+Tab' : 'Tab'
  await p.keyboard.press(tab)
  await p.keyboard.press(tab)
  await p.keyboard.press('Space')
  await dialog.getByText(/300 selecionados/).waitFor()
  await dialog.getByRole('combobox').selectOption('identifier')
  await dialog.getByText(/150 ocultos/).waitFor()
  await button(dialog, 'Importar seleção').press('Enter')
  await p.getByText(/300 palavras novas/).waitFor()
  assert.equal((await calls('project_words_apply'))[0].words.length, 300)
})
await flow('projeto: apagar o último termo também remove a importação', '?pagina=dicionario', async (p) => {
  await button(p, 'Escolher pasta').click()
  await p.getByRole('checkbox', { name: /SvelteKit/ }).check()
  await button(p, 'Importar seleção').click()
  await p.getByText('1 importação de pasta').waitFor()
  await button(p, 'Fechar aviso').click()
  await p.getByLabel('Escolher SvelteKit').check()
  await button(p, 'Apagar').click()
  await button(p, 'Fechar aviso').click()
  await gone(p.getByText('1 importação de pasta'))
  await button(p, 'Escolher pasta').click()
  await p.getByRole('checkbox', { name: /SvelteKit/ }).waitFor()
})
await flow('projeto: cancelar o seletor não altera o dicionário, falha descarta a prévia', '', async (p) => {
  const calls = await tauri(p, '?pagina=dicionario')
  await button(p, 'Escolher pasta').click()
  assert.equal((await calls('project_words_pick')).length, 1)
  assert.equal(await p.getByRole('dialog').count(), 0)
  assert.deepEqual(await calls('project_words_apply'), [])
  await p.evaluate(() => {
    window.instead = () => ({ project_words_pick: { token: 'revogada', name: 'loja', terms: [
      { word: 'PedidoCliente', count: 10, kind: 'identifier' },
    ], existing: 0, files: 12, limited: false } })
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.__TAURI_INTERNALS__.invoke = (cmd, args) => cmd === 'project_words_apply' ? Promise.reject('Prévia expirada.') : invoke(cmd, args)
  })
  await button(p, 'Escolher pasta').click()
  await p.getByRole('checkbox', { name: /PedidoCliente/ }).check()
  await button(p, 'Importar seleção').click()
  await p.getByText('Prévia expirada.').waitFor()
  await gone(p.getByRole('dialog'))
  assert.deepEqual(await calls('project_words_discard'), [{ token: 'revogada' }])
  assert.equal(await button(p, 'PedidoCliente').count(), 0)
  await button(p, 'Prosa').waitFor()
})
await flow('diagnóstico sem histórico: atualiza aberto e ignora respostas anteriores à limpeza', '', async (p) => {
  const calls = await tauri(p, '')
  await p.getByText('A página está em branco.').waitFor()
  await p.evaluate(() => {
    const measured = { count: 1, median_ms: 0, p95_ms: 0 }
    const missing = { count: 0, median_ms: null, p95_ms: null }
    window.sample = {
      total: measured, transcription: measured, opening: measured, paste: measured, review: missing,
      observed: 1, corrected: 0, signal_db: -21.5, ram_bytes: 422e6, device: 'CPU', vram_bytes: null,
    }
    window.empty = {
      total: missing, transcription: missing, opening: missing, paste: missing, review: missing,
      observed: 0, corrected: 0, signal_db: null, ram_bytes: 377e6, device: null, vram_bytes: null,
    }
    window.instead = () => ({ diagnostics: window.sample })
    window.fire('history')
    window.fire('diagnostics-changed')
  })
  assert.equal((await calls('diagnostics')).length, 0)
  await button(p, 'Ver medições').click()
  const times = p.getByRole('table', { name: 'Tempos do ditado' })
  await times.waitFor()
  assert.deepEqual(await times.getByRole('row', { name: /Revisão com IA/ }).locator('td').allInnerTexts(), ['0', '—', '—'])
  assert.deepEqual(await times.getByRole('row', { name: /Colagem/ }).locator('td').allInnerTexts(), ['1', '0 ms', '0 ms'])
  const values = () => p.getByRole('region', { name: 'Diagnóstico' }).locator('dd').allInnerTexts()
  assert.deepEqual(await values(), ['-21,5 dBFS', '0 de 1', '422 MB', 'CPU', 'Indisponível'])
  await p.evaluate(() => { window.sample.corrected = 1; window.fire('diagnostics-changed') })
  await p.getByText('1 de 1', { exact: true }).waitFor()
  await p.evaluate(() => {
    Object.assign(window.sample, { device: 'GPU local', vram_bytes: 8e9 })
    window.fire('state', { phase: 'processing', mode: 'dictate' })
    window.fire('state', { phase: 'idle', mode: 'dictate' })
  })
  await p.getByText('GPU local', { exact: true }).waitFor()
  assert.equal((await values()).at(-1), '8 GB')
  // Prende uma leitura do histórico até depois de a resposta nova aparecer.
  await p.evaluate(() => { window.hold = { diagnostics: true, diagnostics_clear: true }; window.fire('history') })
  await p.waitForFunction(() => window.release?.diagnostics)
  await button(p, 'Apagar medições').click()
  await button(p.getByRole('dialog'), 'Apagar').click()
  await p.waitForFunction(() => window.release?.diagnostics_clear)
  const before = (await calls('diagnostics')).length
  await p.evaluate(() => {
    window.hold.diagnostics = false
    window.instead = () => ({ diagnostics: window.empty })
    window.fire('diagnostics-changed')
    window.release.diagnostics_clear()
  })
  await p.getByText('Ainda não há medições de ditado.').waitFor()
  assert.equal((await calls('diagnostics')).length, before + 1)
  await p.evaluate(() => {
    window.instead = () => ({ diagnostics: window.sample })
    window.release.diagnostics()
  })
  assert.equal((await calls('diagnostics_clear')).length, 1)
  assert.equal((await calls('history_clear')).length, 0)
  assert.equal(await times.count(), 0)
  assert.deepEqual(await values(), ['Indisponível', 'Indisponível', '377 MB', 'Indisponível', 'Indisponível'])
  await button(p, 'Ocultar medições').click()
  await p.evaluate(() => { window.fire('history'); window.fire('diagnostics-changed') })
  assert.equal((await calls('diagnostics')).length, before + 1)
})
async function calibration(p) {
  await p.addInitScript(() => {
    window.instead = () => ({
      local_status: {
        models: [
          { id: 'small', name: 'Equilibrado', installed: true, chosen: true, size: 250e6, memory: 810e6 },
          { id: 'base', name: 'Leve', installed: true, size: 85e6, memory: 400e6 },
        ],
        devices: [{ id: 'gpu', name: 'GPU local' }], device: 'cpu', ready: true, opening: false, pending: false, free: null,
        instant: { installed: false, size: 34138702, partial: 0 },
      },
      local_calibrate: [
        { model: 'base', device: 'gpu', name: 'GPU local', threads: 0, ms: 87 },
        { model: 'base', device: 'cpu', name: 'CPU', threads: 4, ms: 153 },
        { model: 'small', device: 'cpu', name: 'CPU', threads: 0, ms: 315 },
      ],
    })
  })
  return tauri(p, '?pagina=modelos')
}
await flow('calibração: mede sob demanda e aplica só a combinação escolhida', '', async (p) => {
  const calls = await calibration(p)
  const start = button(p, 'Calibrar')
  await start.waitFor()
  assert.deepEqual(await calls('local_calibrate'), [])
  await p.evaluate(() => window.fire('state', { phase: 'recording', mode: 'dictate' }))
  assert.ok(await start.isDisabled())
  await p.evaluate(() => window.fire('state', { phase: 'idle', mode: 'dictate' }))
  await start.click()
  const results = p.getByLabel('Resultados da calibração')
  await results.waitFor()
  assert.equal((await calls('local_calibrate')).length, 1)
  assert.equal(await results.locator('option:checked').innerText(), 'Leve · GPU local · Threads automáticas · 87 ms')
  await results.selectOption('1')
  assert.deepEqual(await calls('set_config'), [])
  await button(p, 'Aplicar configuração').click()
  const saved = await calls('set_config')
  assert.equal(saved.length, 1)
  const { model, local_device, local_threads, local_profile } = saved[0].config.stt
  assert.deepEqual([model, local_device, local_threads, local_profile], ['base', 'cpu', 4, 'balanced'])
  assert.deepEqual(await calls('local_download'), [])
})
await flow('calibração: cancelar ou trocar de provedor descarta resultados atrasados', '', async (p) => {
  const calls = await calibration(p)
  for (const leave of [false, true]) {
    await p.evaluate(() => { window.hold = { local_calibrate: true }; window.release = {} })
    await button(p, 'Calibrar').click()
    await p.waitForFunction(() => !!window.release.local_calibrate)
    if (leave) await p.getByRole('region', { name: 'Transcrição' }).getByRole('radio', { name: /Groq/ }).check()
    else await button(p, 'Cancelar calibração').click()
    assert.equal((await calls('local_calibrate_cancel')).length, leave ? 2 : 1)
    await p.evaluate(() => window.release.local_calibrate())
    if (!leave) await button(p, 'Calibrar').click({ trial: true })
    assert.equal(await button(p, 'Aplicar configuração').count(), 0)
  }
  assert.deepEqual((await calls('set_config')).map(a => a.config.stt.kind), ['groq'])
})
await flow('voz: perfil começa desligado, permite redefinir e desligar', '', async (p) => {
  const calls = await tauri(p, '?pagina=ajustes')
  const voice = p.getByRole('switch', { name: 'Adaptar à minha voz' })
  const reset = button(p, 'Redefinir perfil de voz')
  assert.equal(await voice.isChecked(), false)
  assert.equal(await reset.count(), 0)
  await voice.check()
  await reset.click()
  await p.getByText('Perfil de voz redefinido.').waitFor()
  assert.equal((await calls('voice_profile_reset')).length, 1)
  assert.ok(await voice.isChecked())
  await voice.uncheck()
  await gone(reset)
  assert.deepEqual((await calls('set_config')).map(a => a.config.voice_profile), [true, false])
})
for (const [lang, add, label, field, save, edit, remove, confirm, phrase] of [
  ['pt', 'Novo atalho de texto', 'Nome do atalho', 'Texto do atalho', 'Salvar atalho', 'Editar atalho Ação', 'Apagar atalho Ação', 'Apagar atalho', 'inserir meu atalho de texto Ação'],
  ['en', 'New text shortcut', 'Shortcut name', 'Shortcut text', 'Save shortcut', 'Edit shortcut Ação', 'Delete shortcut Ação', 'Delete shortcut', 'insert my saved text shortcut Ação'],
  ['es', 'Nuevo atajo de texto', 'Nombre del atajo', 'Texto del atajo', 'Guardar atajo', 'Editar atajo Ação', 'Eliminar atajo Ação', 'Eliminar atajo', 'insertar mi atajo de texto Ação'],
]) {
  await flow('atalhos de texto: criar, editar e apagar em ' + lang, '?pagina=estilo&lingua=' + lang, async (p) => {
    const name = p.getByLabel(label, { exact: true })
    const value = p.getByLabel(field, { exact: true })
    await button(p, add).press('Enter')
    await p.waitForFunction(() => document.activeElement?.tagName === 'INPUT')
    assert.equal(await button(p, save).isDisabled(), true)
    await name.fill('Ação')
    await value.fill('Assinatura\nhttps://example.test/')
    await button(p, save).press('Enter')
    await p.getByText(phrase, { exact: true }).waitFor()
    assert.equal(await p.locator('a[href="https://example.test/"]').count(), 0)
    await button(p, edit).click()
    assert.equal(await value.inputValue(), 'Assinatura\nhttps://example.test/')
    await value.fill('Resposta editada')
    await button(p, save).click()
    await button(p, remove).click()
    await p.keyboard.press('Escape')
    await button(p, edit).click()
    assert.equal(await value.inputValue(), 'Resposta editada')
    await button(p, save).click()
    await button(p, remove).click()
    await button(p.getByRole('dialog'), confirm).click()
    await gone(button(p, edit))
  })
}
await flow('atalhos de texto: colisões e nomes inválidos não alteram o original', '?pagina=estilo', async (p) => {
  const name = p.getByLabel('Nome do atalho', { exact: true })
  const value = p.getByLabel('Texto do atalho', { exact: true })
  await button(p, 'Novo atalho de texto').click()
  await name.fill('Meu   endereço')
  await value.fill('Rua Um')
  await button(p, 'Salvar atalho').click()
  await button(p, 'Novo atalho de texto').click()
  await value.fill('Rua Dois')
  await name.fill('MEU endereco')
  await p.getByText('Já existe um atalho de texto com esse nome.').waitFor()
  assert.equal(await button(p, 'Salvar atalho').isDisabled(), true)
  await name.fill('teste!')
  assert.equal(await button(p, 'Salvar atalho').isDisabled(), true)
  await button(p, 'Cancelar').click()
  await button(p, 'Editar atalho Meu endereço').click()
  assert.equal(await value.inputValue(), 'Rua Um')
})

await flow('estilo: pular a IA em frases prontas requer revisão leve e adesão explícita', '', async (p) => {
  const calls = await tauri(p, '?pagina=estilo')
  const skip = p.getByRole('switch', { name: 'Pular a IA em frases prontas' })
  assert.equal(await skip.count(), 0)
  await p.getByRole('radio', { name: /^Leve/ }).check()
  assert.equal(await skip.isChecked(), false)
  await skip.check()
  assert.equal((await calls('set_config')).at(-1).config.skip_ready, true)
  await p.getByRole('radio', { name: /^Literal/ }).check()
  await gone(skip)
})
await flow('estilo: modo desenvolvedor salva de imediato e preserva as demais opções', '', async (p) => {
  const calls = await tauri(p, '?pagina=estilo')
  const toggle = p.getByRole('switch', { name: 'Modo desenvolvedor' })
  await toggle.press('Space')
  const [on] = await calls('set_config')
  assert.ok(on.config.developer_mode)
  assert.equal(on.config.short_words, 5)
  assert.equal(on.config.cleanup, 'full')
  await toggle.press('Space')
  const [, off] = await calls('set_config')
  assert.deepEqual(off.config, { ...on.config, developer_mode: false })
})
for (const [lang, label, title, result, limit, literal, levels] of [
  ['pt', 'Modo desenvolvedor', 'Exemplos de ditado de código', 'nomeDoCliente', 'até 5 palavras', 'revisão Literal', 'Nível de revisão'],
  ['en', 'Developer mode', 'Code dictation examples', 'lastPaymentDate', 'up to 5 words', 'set to Verbatim', 'Cleanup level'],
  ['es', 'Modo desarrollador', 'Ejemplos de dictado de código', 'nombreDelCliente', 'hasta 5 palabras', 'revisión Literal', 'Nivel de revisión'],
]) {
  await flow(`modo desenvolvedor em ${lang} mantém a escolha e mostra as exceções`, `?pagina=estilo&lingua=${lang}`, async (p) => {
    const toggle = p.getByRole('switch', { name: label })
    const table = p.getByRole('table', { name: title })
    assert.equal(await toggle.isChecked(), false)
    assert.equal(await table.count(), 0)
    await toggle.check()
    await reread(p)
    assert.ok(await toggle.isChecked())
    assert.equal(await table.locator('tbody tr').count(), 7)
    assert.equal(await table.locator('code').first().innerText(), result)
    const warning = p.getByRole('status').filter({ hasText: limit })
    await warning.waitFor()
    await p.locator('label.curtos select').selectOption('0')
    await gone(warning)
    await p.getByRole('radiogroup', { name: levels }).getByRole('radio').first().check()
    await p.getByRole('status').filter({ hasText: literal }).waitFor()
    await toggle.uncheck()
    await gone(table)
    await reread(p)
    assert.equal(await toggle.isChecked(), false)
  })
}
await flow('bandeja abre Ajustes e seleciona o microfone', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = () => ({ take_settings: true, microphones: [{ id: 'usb', name: 'Mesa' }] })
  })
  await tauri(p, '')
  await p.getByRole('heading', { name: 'Ajustes' }).waitFor()
  await p.evaluate(() => window.fire('microphone', 'usb'))
  assert.equal(await p.getByRole('combobox', { name: 'Microfone' }).inputValue(), 'usb')
})
await flow('ponte do Tauri: começar no computador e salvar a escolha depois de avançar', '', async (p) => {
  await p.addInitScript(() => {
    window.slow = 60
    window.instead = ({ get_config }) => ({
      get_config: { ...get_config, onboarded: false, stt: { ...get_config.stt, kind: 'local' } },
      has_key: false,
      local_status: {
        models: [{ id: 'small-q8_0', name: 'Equilibrado', recommended: true, installed: false, partial: 0, size: 264464607 }],
        devices: [], ready: false, opening: false, pending: false, free: null,
        instant: { installed: false, size: 34138702, partial: 0 },
      },
    })
  })
  const calls = await tauri(p, '?pagina=boas-vindas&passo=2')
  await button(p, 'Baixar o modelo recomendado (264 MB)').click()
  await button(p, 'Continuar').click()
  await p.waitForFunction(() => window.calls.some(([cmd, args]) => cmd === 'set_config' && args.config.stt.model === 'small-q8_0'))
  assert.deepEqual(await calls('local_download'), [{ id: 'small-q8_0' }])
  assert.equal((await calls('set_config')).at(-1).config.stt.kind, 'local')
})
await flow('ponte do Tauri: janela principal', '', async (p) => {
  const calls = await tauri(p, '?pagina=dicionario')
  await p.getByRole('switch', { name: 'Aprender com as minhas correções' }).uncheck()
  await p.waitForTimeout(400)
  const [{ config }] = await calls('set_config')
  assert.equal(config.learn_words, false)
  await button(p, 'Exportar').click()
  await p.getByText('Dicionário salvo em /tmp/prosa.csv.').waitFor()
  const [{ name, base64 }] = await calls('save_file')
  assert.deepEqual([name, Buffer.from(base64, 'base64').toString()], ['prosa-dicionario.csv', 'palavra\nProsa'])
  await p.evaluate(() => window.fire('notice', { text: 'Aprendi “Xingu”', undo: [7] }))
  await button(p, 'Desfazer').click()
  assert.deepEqual(await calls('words_delete'), [{ ids: [7] }])
  await p.evaluate(() => window.fire('error', { kind: 'no_speech' }))
  await p.getByText('Não ouvi nenhuma fala').waitFor()
})
await flow('ponte do Tauri: endereço com senha não chega às preferências', '', async (p) => {
  const calls = await tauri(p, '?pagina=modelos')
  const field = p.getByRole('region', { name: 'Revisão' }).getByRole('textbox', { name: 'Endereço' })
  await field.pressSequentially('http://localhost:x@evil.example/v1', { delay: 30 })
  await p.getByText('não aceita endereço com usuário ou senha').waitFor()
  await p.waitForTimeout(400)
  assert.equal(JSON.stringify(await calls('set_config')).includes('evil'), false)
  await field.fill('http://127.evil.example/v1')
  await p.getByText('em outro computador').first().waitFor()
  await p.waitForTimeout(400)
  assert.equal((await calls('set_config')).at(-1).config.llm.base_url, 'http://127.evil.example/v1')
})
await flow('ponte do Tauri: o cartão copia sem as marcas do Markdown, e um texto não colado como está', '', async (p) => {
  const calls = await tauri(p, 'cartao.html')
  await button(p, 'Copiar').click()
  assert.deepEqual(await calls('copy'), [{ text: 'corpo e a ** b' }])
  const body = 'ls **/*.rs *.toml\n  *fim*'
  await p.evaluate((b) => window.fire('card', { title: 'Não colado', source: '', body: b, markdown: false }), body)
  assert.equal(await p.locator('.cru').innerText(), body)
  await button(p, 'Copiar').click()
  assert.deepEqual((await calls('copy')).at(-1), { text: body })
})
const paint = (p) => p.evaluate(() => [document.documentElement.dataset.tema, getComputedStyle(document.documentElement).backgroundColor])
const swap = (p) => p.evaluate(() => window.fire('system_theme', { mode: 'light', colors: { background: '#fbf1c7', foreground: '#3c3836', accent: '#458588' } }))
for (const page of ['?pagina=ajustes', 'cartao.html'])
  await flow(`tema do Omarchy ao vivo em ${page}`, '', async (p) => {
    await tauri(p, page)
    assert.deepEqual(await paint(p), ['dark', 'rgb(26, 27, 38)'])
    await swap(p)
    assert.deepEqual(await paint(p), ['light', 'rgb(251, 241, 199)'])
    if (!page.includes('ajustes')) return
    await p.getByText('muda junto com ele').waitFor()
    await p.getByRole('radio', { name: 'Papel escuro' }).check({ force: true })
    assert.deepEqual(await paint(p), ['dark', 'rgb(18, 23, 38)'])
    await swap(p)
    assert.deepEqual(await paint(p), ['dark', 'rgb(18, 23, 38)'])
    await p.getByRole('radio', { name: 'Como o Omarchy' }).check({ force: true })
    assert.deepEqual(await paint(p), ['light', 'rgb(251, 241, 199)'])
  })
// O mesmo script que o app roda antes da página: nenhum quadro, do primeiro ao último, sai em outro tema.
const firstLook = await readFile(resolve(import.meta.dirname, '../../crates/prosa/src/tema.js'), 'utf8')
const omarchy = { mode: 'dark', colors: { background: '#1a1b26', foreground: '#a9b1d6', accent: '#7aa2f7' } }
for (const [theme, system, paper] of [
  ['system', omarchy, 'dark rgb(26, 27, 38)'],
  ['dark', null, 'dark rgb(18, 23, 38)'],
  ['light', omarchy, 'light rgb(248, 249, 246)'],
  ['system', null, 'light rgb(248, 249, 246)'],
])
  await flow(`primeiro quadro já no tema: ${theme}${system ? ', no Omarchy' : ''}`, '', async (p) => {
    await p.addInitScript(`(${firstLook})(${JSON.stringify({ theme, system })})`)
    await p.addInitScript(([theme, system]) => {
      window.slow = 80
      window.instead = (reply) => ({ system_theme: system, get_config: { ...reply.get_config, theme } })
      const seen = (window.seen = new Set())
      const watch = () => {
        const root = document.documentElement
        if (root && document.styleSheets.length) seen.add(`${root.dataset.tema} ${getComputedStyle(root).backgroundColor}`)
        requestAnimationFrame(watch)
      }
      watch()
    }, [theme, system])
    await tauri(p, 'cartao.html')
    assert.deepEqual(await p.evaluate(() => [...window.seen]), [paper])
  })
await flow('faixa: gravação que já corria não é trocada pelo ensaio', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = () => ({ get_status: { phase: 'recording', mode: 'translate', elapsed_ms: 900, remaining_ms: 9e5, where: 'local', text_where: 'local', card: null } })
  })
  const calls = await tauri(p, 'faixa.html')
  await p.waitForTimeout(200)
  assert.equal((await calls('strip_painted')).length, 1)
  await p.getByText('Traduzir', { exact: true }).waitFor()
  await button(p, 'Encerrar').waitFor()
})
await flow('faixa à vista: não ensaia, e o app só entrega o aviso com os ouvintes prontos', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = () => ({ strip_ready: false })
    window.shown = []
    new MutationObserver(() => window.shown.push(document.querySelector('.faixa')?.textContent ?? '')).observe(document, { childList: true, subtree: true })
  })
  const calls = await tauri(p, 'faixa.html')
  await p.waitForTimeout(200)
  assert.equal((await calls('strip_painted')).length, 0)
  const order = await p.evaluate(() => window.calls.map(([cmd, args]) => (cmd === 'plugin:event|listen' ? args.event : cmd)))
  for (const event of ['state', 'error', 'notice']) assert.ok(order.indexOf(event) >= 0 && order.indexOf(event) < order.indexOf('strip_ready'), event)
  await p.evaluate(() => window.fire('error', { kind: 'microphone', detail: '' }))
  await button(p, 'Fechar').waitFor()
  assert.ok(!(await p.evaluate(() => window.shown)).some((t) => t.includes('Encerrar')))
})
await flow('ponte do Tauri: faixa e cartão', '', async (p) => {
  const calls = await tauri(p, 'faixa.html')
  await p.waitForTimeout(200)
  assert.equal((await calls('strip_painted')).length, 1)
  await p.evaluate(() => window.fire('state', { phase: 'recording', mode: 'ask', elapsed_ms: 0, remaining_ms: 9e5, where: 'local', text_where: 'local' }))
  await p.getByText('neste computador').first().waitFor()
  await button(p, 'Encerrar').click()
  assert.deepEqual(await calls('toggle'), [{ mode: 'ask' }])
  await p.evaluate(() => window.fire('state', { phase: 'idle', mode: 'ask', elapsed_ms: 0, remaining_ms: 0, where: 'local', text_where: 'local' }))
  await p.evaluate(() => window.fire('error', { kind: 'network', detail: 'Groq', entry: 7 }))
  assert.equal(await p.locator('div.faixa').evaluate((e) => getComputedStyle(e).borderBottomWidth), '0px')
  await button(p, 'Repetir').click()
  assert.deepEqual(await calls('history_retry'), [{ id: 7 }])
  assert.deepEqual(await calls('history_list'), [])
  await button(p, 'Fechar').click()
  assert.equal((await calls('plugin:window|hide')).length, 1)
  await p.goto(url(base + 'cartao.html'))
  await p.getByText('corpo').waitFor()
  await p.keyboard.press('Escape')
  assert.equal((await calls('card_close')).length, 1)
})

await flow('ponte do Tauri: o destino da voz é salvo na hora do clique, e as mudanças vão em ordem', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = ({ get_config }) => ({ get_config: { ...get_config, stt: { ...get_config.stt, kind: 'groq' } }, has_key: true })
  })
  const calls = await tauri(p, '?pagina=modelos')
  await p.evaluate(() => (window.slow = 120))
  const s = p.getByRole('region', { name: 'Transcrição' })
  await s.getByRole('radio', { name: /Neste computador/ }).check()
  await p.waitForFunction(() => window.calls.some(([c, a]) => c === 'set_config' && a.config.stt.kind === 'local'), null, { timeout: 60, polling: 5 })
  // A segunda mudança espera a primeira ser confirmada.
  await s.getByRole('radio', { name: /OpenAI/ }).check()
  await p.waitForTimeout(30)
  assert.equal((await p.evaluate(() => window.calls.filter(([c]) => c === 'set_config').length)), 1)
  await p.waitForTimeout(300)
  assert.deepEqual((await calls('set_config')).map((a) => a.config.stt.kind), ['local', 'open_ai'])
})
await flow('ponte do Tauri: cancelar no fim do download não troca o modelo', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = () => ({
      local_status: {
        models: [{ id: 'small-q8_0', name: 'Equilibrado', recommended: true, installed: false, partial: 0, size: 264464607 }],
        devices: [], ready: false, opening: false, pending: false, free: null,
        instant: { installed: false, size: 34138702, partial: 0 },
      },
    })
  })
  const calls = await tauri(p, '?pagina=modelos')
  await p.evaluate(() => window.hold = { local_download: true })
  await button(p, 'Baixar').click()
  await p.waitForFunction(() => !!window.release?.local_download)
  await button(p, 'Cancelar').click()
  await p.waitForFunction(() => window.calls.some(([cmd]) => cmd === 'local_download_cancel'))
  await p.evaluate(() => window.release.local_download())
  await button(p, 'Baixar').waitFor()
  assert.equal((await calls('local_download')).length, 1)
  assert.deepEqual(await calls('set_config'), [])
})
await flow('ponte do Tauri: download concluído não oferece cancelar enquanto salva o modelo', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = () => ({
      local_status: {
        models: [{ id: 'small-q8_0', name: 'Equilibrado', recommended: true, installed: false, partial: 0, size: 264464607 }],
        devices: [], ready: false, opening: false, pending: false, free: null,
        instant: { installed: false, size: 34138702, partial: 0 },
      },
    })
  })
  const calls = await tauri(p, '?pagina=modelos')
  await p.evaluate(() => window.hold = { local_download: true, set_config: true })
  await button(p, 'Baixar').click()
  await p.waitForFunction(() => !!window.release?.local_download)
  await p.evaluate(() => window.release.local_download())
  await p.waitForFunction(() => !!window.release?.set_config)
  assert.equal(await button(p, 'Cancelar').count(), 0)
  assert.equal(await button(p, 'Baixar').isEnabled(), false)
  await p.evaluate(() => window.release.set_config())
  assert.equal((await calls('set_config')).at(-1).config.stt.model, 'small-q8_0')
  assert.deepEqual(await calls('local_download_cancel'), [])
})
await flow('ponte do Tauri: a prévia não some a cada segundo', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = ({ get_config }) => ({ get_config: { ...get_config, live_text: true } })
  })
  await tauri(p, 'faixa.html')
  const state = (mode, elapsed_ms) => p.evaluate(([mode, elapsed_ms]) =>
    window.fire('state', { phase: 'recording', mode, elapsed_ms, remaining_ms: 9e5, where: 'local', text_where: '' }), [mode, elapsed_ms])
  await state('dictate', 0)
  await p.waitForTimeout(100)
  await p.evaluate(() => window.fire('partial', { text: 'Esta é a prévia' }))
  await p.getByText('Esta é a prévia').waitFor()
  await state('dictate', 1000)
  await p.waitForTimeout(50)
  assert.equal(await p.getByText('Esta é a prévia').count(), 1)
  await state('ask', 0)
  await gone(p.getByText('Esta é a prévia'))
})
await flow('modelo local: um download pela metade continua depois de reabrir o app', '?pagina=modelos&local=metade', async (p) => {
  const row = p.locator('li').filter({ hasText: 'O melhor texto' })
  await button(row, 'Retomar').click()
  await row.getByText('Selecionado').waitFor()
})
await flow('boas-vindas: o modelo fora da memória não impede a prática', '?pagina=boas-vindas&passo=6&local=dormindo', async (p) => {
  await button(p, 'Gravar sem o atalho').first().waitFor()
  await button(p, 'Transcrição').click()
  await button(p, 'Preparar agora').click()
  await p.getByText('Rodando em Apple M2').waitFor()
})
await flow('boas-vindas: exercício que falhou não fica como feito', '?pagina=boas-vindas&passo=6&local=pronto&ditado=falha', async (p) => {
  await button(p, 'Gravar sem o atalho').first().click()
  await button(p, 'Encerrar').first().click()
  await p.getByRole('alert').or(p.getByText('Anthropic')).first().waitFor()
  assert.equal(await p.getByText('Feito').count(), 0)
})
await flow('boas-vindas: dá para ditar sem nenhuma IA', '?pagina=boas-vindas&passo=3', async (p) => {
  const ai = p.getByRole('switch', { name: 'Revisar os meus ditados com IA' })
  assert.equal(await ai.isChecked(), true)
  await ai.uncheck()
  await p.getByText('Com regra própria').waitFor()
  await reread(p)
  assert.equal(await ai.isChecked(), false)
})
await flow('literal: mostra os apps que ainda passam pela IA e deixa mudar', '?pagina=estilo', async (p) => {
  assert.equal(await p.getByText('Com regra própria').count(), 0)
  await p.getByRole('radio', { name: /Literal/ }).check()
  await p.getByText('Com regra própria').getByText('slack').waitFor()
  await button(p, 'Deixar literais também').click()
  await gone(p.getByText('Com regra própria'))
})
await flow('faixa: só chama a pessoa para falar quando o microfone abre', 'faixa.html?indicador=bar&cena=abrindo', async (p) => {
  await p.getByText('Abrindo o microfone. Espere para falar').waitFor()
  await p.goto(url(base + 'faixa.html?indicador=bar&cena=gravando'))
  await p.waitForTimeout(300)
  assert.equal(await p.getByText('Abrindo o microfone').count(), 0)
})
await flow('cápsula: aparece enquanto o microfone abre', 'faixa.html?cena=abrindo', async (p) => {
  await p.locator('.capsula canvas').waitFor()
  await p.getByText('Abrindo o microfone', { exact: true }).waitFor({ state: 'attached' })
  await p.getByText('Espere para falar', { exact: true }).waitFor()
  await p.goto(url(base + 'faixa.html?cena=gravando'))
  await p.locator('.capsula canvas').waitFor()
  await gone(p.getByText('Abrindo o microfone', { exact: true }))
})
await flow('cápsula: pequena, sobre fundo transparente, e a faixa larga só quando escolhida', 'faixa.html?cena=traduzindo', async (p) => {
  const box = () => p.locator('div.faixa').evaluate((e) => e.getBoundingClientRect().width)
  const back = () => p.evaluate(() => getComputedStyle(document.documentElement).backgroundColor)
  // No macOS os botões ficam sempre à vista.
  await p.addInitScript(() => Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (X11; Linux x86_64)' }))
  await p.reload()
  await p.setViewportSize({ width: 960, height: 48 })
  assert.ok((await box()) < 160, `largura ${await box()}`)
  assert.equal(await button(p, 'Encerrar').count(), 0)
  await p.locator('div.faixa').hover()
  await button(p, 'Encerrar').waitFor()
  assert.ok((await box()) < 340, `largura ${await box()}`)
  assert.equal(await back(), 'rgba(0, 0, 0, 0)')
  assert.equal(await p.getByText('Áudio:').count(), 0)
  await p.goto(url(base + 'faixa.html?indicador=bar&cena=traduzindo'))
  await p.getByText('Áudio:').waitFor()
  assert.equal(await box(), 960)
  assert.notEqual(await back(), 'rgba(0, 0, 0, 0)')
})
await flow('ajustes: o brilho só é oferecido onde existe, e sem ele vale a cápsula', '?pagina=ajustes&indicador=glow', async (p) => {
  const glow = p.getByRole('radio', { name: 'Brilho nas bordas' })
  assert.equal(await glow.count(), 0)
  assert.ok(await p.getByRole('radio', { name: 'Cápsula' }).isChecked())
  await p.addInitScript(() => (window.__PROSA_TEMA__ = { theme: 'light', system: null, glow: true }))
  await p.reload()
  assert.ok(await glow.isChecked())
  await p.getByText('As bordas da tela se acendem').waitFor()
})
await flow('cápsula livre: arrasta fora dos botões e fica onde foi solta', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = ({ get_config }) => ({ get_config: { ...get_config, indicator: 'pill', pill_free: true }, strip_ready: false })
  })
  await p.setViewportSize({ width: 960, height: 48 })
  const calls = await tauri(p, 'faixa.html')
  const pill = p.locator('div.faixa')
  const drags = () => calls('strip_drag')
  await p.evaluate(() => window.fire('state', { phase: 'recording', mode: 'dictate', elapsed_ms: 0, remaining_ms: 9e5, where: 'local', text_where: '' }))
  await pill.hover()
  await button(p, 'Encerrar').hover()
  await p.mouse.down({ button: 'right' })
  await p.mouse.up({ button: 'right' })
  assert.equal((await drags()).length, 0)
  const from = await pill.boundingBox()
  const at = [Math.round(from.x) + 8, Math.round(from.y) + 18]
  await p.mouse.move(...at)
  await p.mouse.down()
  const [{ origin, pill: area }] = await drags()
  assert.deepEqual(origin, at)
  assert.deepEqual(area, [from.x, from.y, from.width, from.height])
  // O mouse sai da página enquanto o sistema move a janela: os botões não podem sumir no meio.
  await p.mouse.move(5, 5)
  await button(p, 'Encerrar').waitFor()
  await p.mouse.up()
  for (const [x, y] of [[0, 0], [1, 1], [0.25, 0.5]]) {
    await p.evaluate((spot) => window.fire('spot', spot), [x, y])
    const at = await pill.boundingBox()
    assert.ok(Math.abs(at.x - x * (960 - at.width)) < 1 && Math.abs(at.y - y * (48 - at.height)) < 1, JSON.stringify(at))
    // A área que recebe o mouse acompanha.
    await p.waitForFunction((x) => Math.abs(window.calls.filter(([c]) => c === 'strip_controls').at(-1)[1].controls[0][0] - x) < 1, at.x)
  }
  await p.evaluate(() => window.fire('spot', null))
  const back = await pill.boundingBox()
  assert.ok(Math.abs(back.x + back.width / 2 - 480) < 1)
})
await flow('ajustes: a cápsula pode ficar livre e voltar para a borda', '?pagina=ajustes', async (p) => {
  const hint = p.getByText('Arraste a cápsula enquanto grava.')
  assert.equal(await hint.count(), 0)
  await p.getByText('Livre', { exact: true }).click()
  await hint.waitFor()
  await p.getByRole('radiogroup', { name: 'Lugar da cápsula' }).getByText('No alto da tela').click()
  await gone(hint)
})
await flow('cápsula: some em repouso, e clicar duas vezes em Encerrar não cancela', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = ({ get_config }) => ({ get_config: { ...get_config, indicator: 'pill' }, strip_ready: false })
  })
  await p.setViewportSize({ width: 960, height: 48 })
  const calls = await tauri(p, 'faixa.html')
  const state = (phase) => p.evaluate((phase) => window.fire('state', { phase, mode: 'dictate', elapsed_ms: 0, remaining_ms: 9e5, where: 'local', text_where: '' }), phase)
  assert.equal(await p.locator('div.faixa').isVisible(), false)
  assert.equal(await p.locator('canvas').count(), 0)
  await state('recording')
  await p.locator('div.faixa').hover()
  const at = await button(p, 'Encerrar').boundingBox()
  await p.mouse.click(at.x + at.width - 3, at.y + at.height / 2)
  await state('processing')
  await p.waitForTimeout(50)
  await p.mouse.click(at.x + at.width - 3, at.y + at.height / 2)
  assert.equal((await calls('toggle')).length, 1)
  assert.equal((await calls('cancel')).length, 0)
  await state('searching')
  await p.locator('.capsula').getByText('Pesquisando na web').last().waitFor()
  await state('idle')
  assert.equal(await p.locator('div.faixa').isVisible(), false)
})
await flow('ponte do Tauri: o item cancelado deixa de estar em andamento', '', async (p) => {
  const entry = { id: 7, created_at: Date.now(), mode: 'dictate', app: 'slack', title: '', raw: '', text: '', status: 'failed', error: 'Em andamento', audio: '7.wav', duration_ms: 900 }
  await p.addInitScript((entry) => {
    window.instead = () => ({ history_list: [entry] })
  }, entry)
  const calls = await tauri(p, '?pagina=historico')
  await p.getByText('Em andamento').first().waitFor()
  const before = (await calls('history_list')).length
  await p.evaluate(() => window.fire('history', null))
  await p.waitForTimeout(100)
  assert.equal((await calls('history_list')).length, before + 1)
})
await flow('ponte do Tauri: o teste do microfone termina quando ele não responde', '?pagina=ajustes', async (p) => {
  const calls = await tauri(p, '?pagina=ajustes')
  await button(p, 'Testar').first().click()
  await button(p, 'Parar teste').waitFor()
  assert.equal((await calls('mic_test')).length, 1)
  await p.evaluate(() => window.fire('error', { kind: 'microphone', detail: 'ele não respondeu', entry: null }))
  await gone(button(p, 'Parar teste'))
  await p.getByText(/Microfone indisponível: ele não respondeu/).waitFor()
})
await flow('ponte do Tauri: fechar a janela não perde a última mudança', '', async (p) => {
  const calls = await tauri(p, '?pagina=modelos')
  await p.evaluate(() => (window.slow = 600))
  const s = p.getByRole('region', { name: 'Transcrição' })
  await s.getByRole('radio', { name: /Neste computador/ }).check()
  await s.getByRole('radio', { name: /OpenAI/ }).check()
  await p.evaluate(() => window.dispatchEvent(new Event('pagehide')))
  assert.equal((await calls('set_config')).at(-1).config.stt.kind, 'open_ai')
})
await flow('ponte do Tauri: a prática avisa quando o atalho foi o de outro modo', '', async (p) => {
  await p.addInitScript(() => {
    window.instead = ({ get_config }) => ({ get_config: { ...get_config, onboarded: false, stt: { ...get_config.stt, kind: 'groq' } }, has_key: true })
  })
  await tauri(p, '?pagina=boas-vindas&passo=6')
  const field = p.locator('#treino-translate')
  if (!(await field.count())) await p.getByRole('button', { name: /Prática/ }).click()
  await field.click()
  await p.evaluate(() => window.fire('finished', { mode: 'dictate' }))
  await p.getByText('O atalho usado foi o de ditar. Para traduzir, use').waitFor()
  await p.evaluate(() => window.fire('finished', { mode: 'translate' }))
  await gone(p.getByText('O atalho usado foi'))
})

await flow('trocar o idioma recarrega na mesma página', '', async (p) => {
  await button(p, 'Ajustes', false).first().click()
  const group = p.getByRole('radiogroup', { name: 'Idioma do Prosa' })
  await Promise.all([p.waitForEvent('load'), group.getByText('English').click()])
  await p.getByRole('heading', { name: 'Settings', exact: true }).waitFor()
  assert.equal(await p.locator('html').getAttribute('lang'), 'en-US')
  assert.equal(await p.getByRole('radio', { name: 'English' }).isChecked(), true)
})

/** A página não recarregou enquanto a marca estiver nela. */
const mark = (p) => p.evaluate(() => { window.mark = true })
const marked = async (p) => (await p.waitForTimeout(300), p.evaluate(() => !!window.mark))

await flow('trocar o idioma espera o download do modelo', '?local=vazio', async (p) => {
  await button(p, 'Modelos', false).first().click()
  await button(p, 'Baixar').first().click()
  await button(p, 'Ajustes', false).first().click()
  await mark(p)
  await p.getByRole('radiogroup', { name: 'Idioma do Prosa' }).getByText('English').click()
  await p.getByText('Esta janela muda de idioma quando o download terminar.').waitFor()
  assert.ok(await marked(p))
  await p.getByRole('heading', { name: 'Settings', exact: true }).waitFor()
})
await flow('trocar o idioma encerra o teste do microfone', '', async (p) => {
  const calls = await tauri(p, '?pagina=ajustes')
  await p.evaluate(() => { window.slow = 500; window.fire('language') })
  await p.waitForFunction(() => window.calls.some(([cmd]) => cmd === 'mic_test'))
  assert.deepEqual(await calls('mic_test'), [{ on: false }])
  await p.waitForEvent('load')
})
await flow('trocar o idioma no meio da gravação ou de um aviso não mexe na faixa', '', async (p) => {
  const calls = await tauri(p, 'faixa.html')
  const state = (phase) => p.evaluate((phase) => window.fire('state', { phase, mode: 'translate', elapsed_ms: 0, remaining_ms: 9e5, where: 'local', text_where: 'local' }), phase)
  await state('recording')
  await p.evaluate(() => window.fire('language'))
  await state('idle')
  await p.evaluate(() => window.fire('notice', { text: 'Um aviso', undo: null }))
  await p.waitForTimeout(1200)
  assert.deepEqual(await calls('strip_reload'), [])
  await button(p, 'Fechar').click()
  assert.equal((await calls('strip_reload')).length, 1)
})
await flow('trocar o idioma não apaga a resposta, e fechar o cartão a esquece', '', async (p) => {
  const calls = await tauri(p, 'cartao.html')
  await mark(p)
  await p.evaluate(() => window.fire('language'))
  assert.ok(await marked(p))
  await button(p, 'Fechar', false).click()
  assert.equal((await calls('card_close')).length, 1)
  await Promise.all([p.waitForEvent('load'), p.evaluate(() => window.fire('card', null))])
})
await flow('a prática não pede uma seleção que o sistema não informa', '?pagina=boas-vindas&estado=x11&local=pronto', async (p) => {
  await button(p, 'Prática').click()
  await p.getByText('A resposta aparece num cartão.').waitFor()
  assert.equal(await p.locator('#treino-ask').count(), 0)
})

await browser.close()
await server.close()
process.exitCode = failed ? 1 : 0
