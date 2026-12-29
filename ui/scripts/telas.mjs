// Fotografa todas as telas nos dois temas e acusa erro de console, rolagem lateral e
// violações WCAG A/AA. Uso: npm run build && npm run telas -- <pasta> [filtro]
// Use ESCALA=2 para capturas em alta resolução.
import { mkdirSync, readdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import * as playwright from 'playwright-core'
import { preview } from 'vite'
import { locale, url, t } from './idioma.mjs'

const [out = 'telas', only = ''] = process.argv.slice(2)
mkdirSync(out, { recursive: true })
const axe = readFileSync(new URL('../node_modules/axe-core/axe.min.js', import.meta.url), 'utf8')

const wide = [1040, 760]
const narrow = [480, 760]
const shots = [
  ...['inicio', 'historico', 'dicionario', 'estilo', 'modelos', 'ajustes'].flatMap((p) => [
    [p, `/?pagina=${p}`, wide],
    [`${p}-estreita`, `/?pagina=${p}`, narrow],
    [`${p}-vazio`, `/?pagina=${p}&estado=vazio`, wide],
    [`${p}-erro`, `/?pagina=${p}&estado=erro`, wide],
  ]),
  ['historico-carregando', '/?pagina=historico&estado=carregando', wide],
  ['historico-longo', '/?pagina=historico&estado=longo', wide],
  ['dicionario-longo', '/?pagina=dicionario&estado=longo', narrow],
  ['historico-aberto', '/?pagina=historico', wide, (p) => p.locator('article .cabeca').first().click().then(() => p.getByText(t('O que mudou')).click())],
  ...[wide, narrow].map(size => [`historico-incertas-${size[0]}`, '/?pagina=historico&estado=incertas', size, async (p) => {
    await p.locator('article .cabeca').first().click()
    await p.getByRole('button', { name: t('Revisar palavra incerta “{palavra}”', { palavra: 'Hiprland' }) }).click()
    await p.getByRole('button', { name: 'Hyprland', exact: true }).waitFor()
  }]),
  ['historico-longo-aberto', '/?pagina=historico&estado=longo', wide, (p) => p.locator('article .cabeca').first().click()],
  ['inicio-cartao', '/?pagina=inicio', wide, (p) => p.getByRole('button', { name: t('Fazer cartão') }).click().then(() => p.waitForTimeout(400))],
  ...[wide, narrow].map(size => [`inicio-diagnostico-${size[0]}`, '/?pagina=inicio&local=pronto', size, async (p) => {
    await p.getByRole('button', { name: t('Ver medições') }).click()
    await p.getByRole('table', { name: t('Tempos do ditado') }).waitFor()
    await p.getByRole('button', { name: t('Apagar medições') }).scrollIntoViewIfNeeded()
  }]),
  ...[wide, narrow].map(size => [`dicionario-projeto-${size[0]}`, '/?pagina=dicionario', size, async (p) => {
    await p.getByRole('button', { name: t('Escolher pasta') }).click()
    const dialog = p.getByRole('dialog')
    await dialog.getByRole('checkbox', { name: /PedidoCliente/ }).check()
    await dialog.getByRole('combobox').selectOption('library')
  }]),
  ['dicionario-desfazer', '/?pagina=dicionario', wide, async (p) => {
    await p.locator('li input[type=checkbox]').nth(1).check()
    await p.locator('li input[type=checkbox]').nth(4).check()
    await p.getByRole('button', { name: t('Apagar'), exact: true }).click()
  }],
  ['ajustes-sobre', '/?pagina=ajustes&estado=mac', narrow, (p) => p.getByText(t('Sobre'), { exact: true }).scrollIntoViewIfNeeded()],
  ['inicio-versao-nova', '/?pagina=inicio&nova=0.3.0', wide],
  ['inicio-versao-nova-estreita', '/?pagina=inicio&nova=0.3.0', narrow],
  ['ajustes-versao-nova', '/?pagina=ajustes&nova=0.3.0&via=app&estado=mac', wide, (p) => p.getByText(t('Sobre'), { exact: true }).scrollIntoViewIfNeeded()],
  ['ajustes-versao-em-dia', '/?pagina=ajustes', wide, async (p) => {
    await p.getByRole('button', { name: t('Procurar agora') }).click()
    await p.getByText(t('Sobre'), { exact: true }).scrollIntoViewIfNeeded()
    await p.waitForTimeout(900)
  }],
  ['inicio-atualizando', '/?pagina=inicio&nova=0.3.0', wide, async (p) => {
    await p.getByRole('button', { name: t('Atualizar'), exact: true }).click()
    await p.waitForTimeout(700)
  }],
  ['inicio-senha-recusada', '/?pagina=inicio&nova=0.3.0', wide, async (p) => {
    await p.getByRole('button', { name: t('Atualizar'), exact: true }).click()
    await p.getByText('sudo /usr/lib/prosa/instalar-pacote').waitFor()
  }],
  ...[wide, narrow].map(size => [`estilo-edicao-${size[0]}`, '/?pagina=estilo', size, async (p) => {
    const toggle = p.getByText(t('Ver comandos de edição'), { exact: true })
    await toggle.focus()
    await p.keyboard.press('Enter')
    await p.getByText(t('Editar texto, desfazer'), { exact: false }).first().waitFor()
  }]),
  ['estilo-perfil', '/?pagina=estilo', narrow, (p) => p.getByText(t('Faltam {n} ditados revisados.', { n: 3 })).scrollIntoViewIfNeeded()],
  ...[wide, narrow].map(size => [`estilo-desenvolvedor-${size[0]}`, '/?pagina=estilo', size, async (p) => {
    await p.getByRole('switch', { name: t('Modo desenvolvedor') }).check()
    await p.getByRole('table', { name: t('Exemplos de ditado de código') }).scrollIntoViewIfNeeded()
  }]),
  ['ajustes-captura', '/?pagina=ajustes', wide, async (p) => {
    await p.getByRole('button', { name: t('Adicionar atalho para {nome}', { nome: t('Ditar') }) }).click()
    await p.keyboard.press('Shift+KeyA')
  }],
  ['ajustes-idioma', '/?pagina=ajustes', wide, (p) => p.getByRole('combobox', { name: t('Adicionar em {nome}', { nome: t('Idiomas que você fala') }) }).click()],
  ['ajustes-microfone', '/?pagina=ajustes', wide, (p) => p.getByRole('button', { name: t('Testar') }).click().then(() => p.waitForTimeout(3500)).then(() => p.getByText(t('Reforçar fala baixa')).scrollIntoViewIfNeeded())],
  ['modelos-sem-chave', '/?pagina=modelos', wide, (p) => p.getByRole('radio', { name: /Deepgram/ }).click()],
  ['modelos-local', '/?pagina=modelos&local=pronto', wide],
  ['modelos-local-estreita', '/?pagina=modelos&local=pronto', narrow],
  ...[wide, narrow].map(size => [`ajuste-local-calibracao-${size[0]}`, '/?pagina=modelos&local=pronto', size, async (p) => {
    await p.getByRole('button', { name: t('Calibrar') }).click()
    await p.getByRole('button', { name: t('Aplicar configuração') }).scrollIntoViewIfNeeded()
  }]),
  ['ajuste-local-voz', '/?pagina=ajustes', narrow, async (p) => {
    await p.getByRole('switch', { name: t('Adaptar à minha voz') }).check()
    await p.getByRole('button', { name: t('Redefinir perfil de voz') }).click()
    await p.getByText(t('Perfil de voz redefinido.')).waitFor()
  }],
  ['ajuste-local-estilo', '/?pagina=estilo', narrow, async (p) => {
    await p.getByRole('radiogroup', { name: t('Nível de revisão') }).getByRole('radio').nth(1).check()
    await p.getByRole('switch', { name: t('Pular a IA em frases prontas') }).check()
  }],
  ...['placa', 'lento', 'espaco', 'erro'].map((state) => ['modelos-local-' + state, '/?pagina=modelos&local=' + state, wide]),
  ['modelos-baixando', '/?pagina=modelos&local=novo', wide, async (p) => {
    await p.getByRole('button', { name: t('Baixar'), exact: true }).first().click()
    await p.waitForTimeout(500)
  }],
  ['pratica-preparando', '/?pagina=boas-vindas&passo=6&local=abrindo', wide],
  ['pratica-pronta', '/?pagina=boas-vindas&passo=6&local=pronto', wide],
  ...[1, 2, 3, 4, 5, 6].map((n) => [`boas-vindas-${n}`, `/?pagina=boas-vindas&passo=${n}`, wide]),
  ['transcricao-estreita', '/?pagina=boas-vindas&passo=2', narrow],
  ['boas-vindas-estreita', '/?pagina=boas-vindas', narrow],
  ...['gravando', 'local', 'parcial', 'traduzindo', 'final', 'processando', 'processando-local', 'processando-literal', 'pesquisando', 'erro', 'aviso'].flatMap((c) => [
    [`faixa-${c}`, `/faixa.html?cena=${c}`, [960, 48], (p) => p.waitForTimeout(3500)],
    [`faixa-${c}-estreita`, `/faixa.html?cena=${c}`, [560, 48], (p) => p.waitForTimeout(1500)],
  ]),
  ['cartao', '/cartao.html', [520, 620]],
  ...['gravando', 'traduzindo', 'final', 'processando'].map((c) => [`faixa-larga-${c}`, `/faixa.html?indicador=bar&cena=${c}`, [960, 48], (p) => p.waitForTimeout(1500)]),
  ...['gravando', 'traduzindo', 'final', 'processando'].map((c) => [`faixa-larga-estreita-${c}`, `/faixa.html?indicador=bar&cena=${c}`, [560, 48], (p) => p.waitForTimeout(1500)]),
  ['faixa-embaixo', '/faixa.html?cena=gravando&borda=bottom', [960, 48], (p) => p.waitForTimeout(1500)],
  ['faixa-sem-audio', '/faixa.html?cena=sem-audio', [960, 48], (p) => p.waitForTimeout(300)],
  ['cartao-terminal', '/cartao.html?cartao=terminal', [520, 420]],
  ['modelos-antigravity', '/?pagina=modelos', wide, (p) => p.getByRole('radio', { name: /Antigravity/ }).click()],
  ['modelos-sem-criptografia', '/?pagina=modelos', wide, async (p) => {
    await p.getByRole('radio', { name: t('Servidor próprio') }).first().click()
    await p.getByLabel(t('Endereço')).first().fill('http://192.168.0.7:9000/v1')
    await p.waitForTimeout(700)
    await p.getByLabel(t('Chave de {nome}', { nome: t('Servidor próprio') })).first().scrollIntoViewIfNeeded()
  }],
  ['modelos-confirma-chave', '/?pagina=modelos', wide, async (p) => {
    await p.getByRole('radio', { name: t('Servidor próprio') }).first().click()
    await p.getByLabel(t('Endereço')).first().fill('http://192.168.0.7:9000/v1')
    await p.getByLabel(t('Chave de {nome}', { nome: t('Servidor próprio') })).fill('x')
    await p.getByRole('button', { name: t('Guardar'), exact: true }).click()
  }],
  ['modelos-servidor', '/?pagina=modelos', wide, (p) => p.getByRole('radio', { name: t('Servidor próprio') }).first().click()],
  ['cartao-longo', '/cartao.html?estado=longo', [420, 520]],
]
// OMARCHY_THEMES=<pasta themes do Omarchy> fotografa as telas principais em cada tema dele.
const themes = process.env.OMARCHY_THEMES
  ? readdirSync(process.env.OMARCHY_THEMES).flatMap((name) => {
      const toml = readFileSync(join(process.env.OMARCHY_THEMES, name, 'colors.toml'), 'utf8')
      const { mode, ...colors } = Object.fromEntries([...toml.matchAll(/^(\w+)\s*=\s*"([^"]*)"/gm)].map((m) => [m[1], m[2]]))
      const query = `omarchy=${encodeURIComponent(JSON.stringify({ mode, colors }))}`
      return [
        [`omarchy-${name}-inicio`, `/?pagina=inicio&${query}`, wide, (p) => p.getByRole('slider').focus()],
        [`omarchy-${name}-ajustes`, `/?pagina=ajustes&${query}`, wide],
        [`omarchy-${name}-compartilhar`, `/?pagina=inicio&${query}`, wide, (p) => p.getByRole('button', { name: t('Fazer cartão') }).click().then(() => p.waitForTimeout(400))],
        [`omarchy-${name}-faixa`, `/faixa.html?cena=traduzindo&${query}`, [960, 48], (p) => p.waitForTimeout(1200)],
        [`omarchy-${name}-cartao`, `/cartao.html?${query}`, [520, 620]],
      ]
    })
  : []
const jobs = [...['light', 'dark'].flatMap((t) => shots.map((s) => [t, ...s])), ...themes.map((s) => ['system', ...s])].filter(([, name]) => name.includes(only))

const server = await preview({ root: resolve(import.meta.dirname, '..'), preview: { port: 4317, strictPort: false }, logLevel: 'error' })
const base = server.resolvedUrls.local[0].replace(/\/$/, '')
const browser = await playwright[process.env.MOTOR ?? 'chromium'].launch({ args: !process.env.MOTOR || process.env.MOTOR === 'chromium' ? ['--disable-gpu'] : [], executablePath: process.env.EXECUTAVEL })
let problems = 0
for (const [theme, name, path, [width, height], act] of jobs) {
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: Number(process.env.ESCALA ?? 1), locale, bypassCSP: true })
  const page = await context.newPage()
  const complain = (what) => {
    problems++
    console.log(`${name} (${theme}): ${what}`)
  }
  page.on('pageerror', (e) => complain(`exceção: ${e.message}`))
  // O Chrome completo pede um ícone que as páginas do app não têm.
  page.on('console', (m) => m.type() === 'error' && !m.location().url.endsWith('/favicon.ico') && complain(`console: ${m.text()} ${m.location().url}`))
  page.on('request', (r) => !/^(data|blob):/.test(r.url()) && !r.url().startsWith(base) && complain(`rede externa: ${r.url()}`))
  await page.goto(url(`${base}${path}${path.includes('?') ? '&' : '?'}tema=${theme}`))
  await page.waitForTimeout(350)
  try {
    await act?.(page)
  } catch (e) {
    complain(`ação: ${e.message.split('\n')[0]}`)
  }
  const spill = await page.evaluate(() => {
    const root = document.querySelector('main') ?? document.documentElement
    return [root, document.documentElement].some((r) => r.scrollWidth > r.clientWidth + 1)
  })
  if (spill) complain('rolagem lateral')
  if (name.startsWith('faixa-')) {
    const clipped = await page.locator('.recado, .fazendo, .faixa button, .faixa').evaluateAll((items) =>
      items.filter((el) => el.scrollWidth > el.clientWidth + 1).map((el) => el.textContent.trim()))
    if (clipped.length) complain('texto cortado: ' + clipped.join(' | '))
  }
  await page.evaluate(axe)
  const { violations } = await page.evaluate(() => globalThis.axe.run(document, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] }))
  for (const v of violations) complain(`${v.id}: ${v.nodes.slice(0, 3).map((n) => `${n.target} ${n.any[0]?.message ?? ''}`).join(' | ')}`)
  // A página rola dentro de <main>; cresce a janela para o retrato pegar tudo.
  const full = await page.evaluate(() => {
    const m = document.querySelector('main')
    return m ? m.scrollHeight + m.getBoundingClientRect().top : 0
  })
  if (full > height && !act) await page.setViewportSize({ width, height: Math.min(4000, Math.ceil(full)) })
  await page.screenshot({ path: join(out, `${name}-${theme}.png`) })
  await context.close()
}
await browser.close()
await server.close()
console.log(`${jobs.length} telas em ${out}, ${problems} problemas`)
process.exitCode = problems ? 1 : 0
