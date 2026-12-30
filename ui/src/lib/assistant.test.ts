import { expect, it, vi } from 'vitest'
import { recallOptions, rememberOptions, type Options, autoOutput, outputLabel, localOllama, sessionAI, markdown, latestSystem, type Content } from './assistant'

it('exporta só as notas até a pessoa pedir a transcrição', () => {
  const data: Content = {
    summary: 'Decisão', warning: '', writing: false,
    notes: [{ at: 4000, kind: 'note', text: 'Revisar' }],
    lines: [{ at: 125000, kind: 'system', text: 'Conversa' }],
  }
  expect(markdown(data, false)).not.toContain('Conversa')
  expect(markdown(data, false)).toContain('Revisar')
  expect(markdown(data, true)).toContain('2:05 · Sistema** Conversa')
})

it('mantém o consentimento vinculado ao provedor e separa os trechos do projeto', () => {
  const config = {kind: 'open_ai' as const, model: 'modelo', base_url: '', web_search: true}
  expect(localOllama(config)).toBe(false)
  const modes = {translation:'local:gemma3:4b', summary:'configured', suggestions:'off'} as const
  expect(sessionAI(modes, config, false, true)).toBeNull()
  expect(sessionAI(modes, config, true, true)).toEqual({
    translation:{local:'gemma3:4b'}, summary:'configured', suggestions:'off', expected:config, share_project:false,
  })
  expect(sessionAI({...modes,summary:'off'}, config, false, true)?.expected).toBeNull()
  expect(sessionAI({...modes,suggestions:'configured'}, config, true, true)?.share_project).toBe(true)
  expect(sessionAI(modes, {...config, kind: 'antigravity_cli'}, true, true)).toBeNull()
})

it('só reconhece Ollama local em endereços do computador e sem modelo cloud', () => {
  const config = {kind: 'ollama' as const, model: '', base_url: 'http://localhost:11434', web_search: false}
  expect(localOllama(config)).toBe(true)
  expect(localOllama({...config, model: 'x:cloud'})).toBe(false)
  expect(localOllama({...config, base_url: 'http://localhost.example.org'})).toBe(false)
})

it('prioriza o Bluetooth em uso sobre o HDMI padrão e mantém nomes curtos', () => {
  const hdmi = { id: 'pulseaudio:alsa_output.hdmi.monitor', preferred: true, active: false,
    name: 'Monitor of 800 Series Chipset Family Audio Context Engine (ACE) HDMI / DisplayPort 1 Output [GF270J] (Stereo)' }
  const buds = { id: 'pulseaudio:bluez_output.AB.1.monitor', preferred: false, active: true,
    name: 'Monitor of soundcore P30i' }
  expect(autoOutput([hdmi, buds])).toBe(buds)
  expect(outputLabel(buds)).toBe('Soundcore P30i (Bluetooth)')
  expect(outputLabel(hdmi)).toBe('HDMI 1 · GF270J')
  expect(autoOutput([hdmi, {...buds, active: false}])).toBe(hdmi)
  expect(autoOutput([buds, {...hdmi, active: true}])?.id).toBe(hdmi.id)
  expect(autoOutput([{...hdmi, preferred: false}, {...buds, active: false}])).toBeUndefined()
  expect(autoOutput([])).toBeUndefined()
})

it('mantém traduções e falas juntas ao ordenar e só as exporta com a transcrição', () => {
  const data: Content = {
    summary: '', notes: [], warning: '', writing: false,
    lines: [{ at: 4000, kind: 'mic', text: 'Yes' }, { at: 1000, kind: 'system', text: 'Hi' }],
    translations: { 0: { at: 4000, lang: 'pt-BR', text: 'Sim' }, 1: { at: 1000, lang: 'pt-BR', text: 'Olá' } },
  }
  expect(markdown(data, false)).not.toContain('Olá')
  expect(markdown(data, true)).toMatch(/Hi.*Olá.*Yes.*Sim/s)
})

it('liga capítulos, vozes corrigidas e legendas aos índices originais', async () => {
  const {srt,fold,documentFile} = await import('./assistant-export')
  const data: Content = {
    summary:'Resumo', notes:[], warning:'', writing:false,
    lines:[{kind:'system',at:3601234,text:'Ação'}, {kind:'pause',at:200,text:'pausa'}],
    names:{2:'Lia'}, speakers:{0:2}, points:[{kind:'task',text:'Revisar',line:0}],
    translations:{0:{lang:'en',text:'Action',at:3601234}},
  }
  expect(fold('  AÇÃO ')).toBe('acao')
  expect(markdown(data,false)).toContain('1:00:01 · Revisar')
  expect(markdown(data,true)).toContain('Lia** Ação')
  expect(srt(data,3603400)).toBe('1\n01:00:01,234 --> 01:00:03,400\nLia · Ação\nAction\n')
  const file=await documentFile(data,'Aula',3603400,false,'txt')
  expect(await file.text()).toContain('Aula')
  expect(await file.text()).not.toContain('Lia')
})

it('exporta a correção sem o texto substituído e sinaliza resumos antigos', () => {
  const data: Content = {
    summary: 'Resumo anterior', notes: [], writing: false, warning: '',
    lines: [{ kind: 'system', at: 4000, text: 'WebRTC' }],
    originals: { 0: 'Web artes' }, outdated: true,
  }
  const text = markdown(data, true)
  expect(text).toContain('WebRTC')
  expect(text).not.toContain('Web artes')
  expect(text).toContain('Refaça a análise')
  expect(markdown({ ...data, outdated: false }, true)).not.toContain('Refaça a análise')
})

it('mantém falas simultâneas juntas até o próximo horário distinto no SRT', async () => {
  const { srt } = await import('./assistant-export')
  const data: Content = {
    summary: '', warning: '', writing: false, notes: [],
    lines: [
      { kind:'mic', at:4500, text:'Depois' },
      { kind:'system', at:1000, text:'Primeira' },
      { kind:'pause', at:2100, text:'Pausa' },
      { kind:'mic', at:1000, text:'Segunda' },
    ],
    names:{2:'Equipe'}, speakers:{1:2},
    translations:{1:{at:1000,lang:'en',text:'First'},3:{at:1000,lang:'en',text:'Second'}},
  }
  expect(srt(data, 8000)).toBe(
    '1\n00:00:01,000 --> 00:00:04,500\nEquipe · Primeira\nFirst\nSegunda\nSecond\n\n' +
    '2\n00:00:04,500 --> 00:00:08,000\nDepois\n',
  )
  data.lines[0].kind = 'pause'
  expect(srt(data, 13000)).toContain('00:00:01,000 --> 00:00:09,000')
  expect(srt(data, 1000)).toContain('00:00:01,000 --> 00:00:03,000')
})

it('usa a última fala do sistema pelo horário, em qualquer ordem', () => {
  expect(latestSystem([{ at: 5, kind: 'system', text: 'x' }, { at: 9, kind: 'mic', text: 'y' }, { at: 7, kind: 'system', text: 'z' }])).toBe('z')
  expect(latestSystem([{ at: 7, kind: 'system', text: 'z' }, { at: 5, kind: 'system', text: 'x' }])).toBe('z')
  expect(latestSystem([{ at: 9, kind: 'mic', text: 'y' }, { at: 3, kind: 'pause', text: 'Pausa' }])).toBe('')
  expect(latestSystem([])).toBe('')
})

it('traz as opções da última escuta e descarta o que não existe mais', () => {
  const guardado = new Map<string, string>()
  vi.stubGlobal('localStorage', { getItem: (k: string) => guardado.get(k) ?? null, setItem: (k: string, v: string) => guardado.set(k, v) })
  try {
    const claude = {kind: 'claude_cli' as const, model: '', base_url: '', web_search: true}
    expect(recallOptions(claude)).toBeNull()
    const options: Options = {
      meeting: true, mic: true, automatic: true, discreet: true, voices: true, audio: true, days: 30,
      byApp: false, output: 'fone', language: 'pt', target: 'en', modes: {translation: 'local:gemma3:4b', summary: 'sonnet', suggestions: 'configured'},
    }
    rememberOptions(options)
    expect(recallOptions(claude)).toEqual(options)
    // Quem ouvia só um aplicativo não pode voltar ouvindo o sistema inteiro.
    rememberOptions({...options, byApp: true, output: 'app:77:123'})
    expect(recallOptions(claude)).toMatchObject({byApp: true, output: 'app:77:123'})
    rememberOptions(options)
    // Trocar de provedor desliga só os modelos que eram dele.
    expect(recallOptions({...claude, kind: 'open_ai'})?.modes).toEqual({...options.modes, summary: 'off'})
    expect(recallOptions({...claude, kind: 'ollama'})?.modes).toEqual({translation: 'local:gemma3:4b', summary: 'off', suggestions: 'off'})
    expect(recallOptions({...claude, kind: 'antigravity_cli'})?.modes.suggestions).toBe('off')
    guardado.set('assistant.options', '{"days":5,"language":"xx","mic":"sim"}')
    expect(recallOptions(claude)).toMatchObject({days: 0, language: '', mic: false, byApp: false, modes: {translation: 'off'}})
    guardado.set('assistant.options', '{')
    expect(recallOptions(claude)).toBeNull()
  } finally { vi.unstubAllGlobals() }
})
