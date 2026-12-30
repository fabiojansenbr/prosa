import { withTranslations, markdown, type Content } from './assistant'

export function fold(text: string) {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()
}

function stamp(ms: number) {
  const pad = (v: number, n = 2) => Math.floor(v).toString().padStart(n, '0')
  return pad(ms/3600000) + ':' + pad(ms/60000 % 60) + ':' + pad(ms/1000 % 60) + ',' + pad(ms%1000,3)
}

export function srt(data: Content, elapsed: number) {
  const lines = withTranslations(data).filter(l => l.kind === 'system' || l.kind === 'mic').sort((a,b) => a.at-b.at)
  // Falas simultâneas compartilham uma legenda até o próximo horário distinto.
  const cues: { at: number; text: string[] }[] = []
  for (const line of lines) {
    if (cues.at(-1)?.at !== line.at) cues.push({ at: line.at, text: [] })
    const body = cues[cues.length - 1].text
    body.push(line.speaker ? line.speaker + ' · ' + line.text : line.text)
    if (line.translation?.text) body.push(line.translation.text)
  }
  return cues.map(({ at, text }, i) => {
    const next = cues[i+1]?.at ?? (elapsed > at ? elapsed : at + 2000)
    const end = Math.min(next, at + 8000)
    return [i+1, stamp(at) + ' --> ' + stamp(end), text.join('\n').replace(/\n{2,}/g, '\n')].join('\n')
  }).join('\n\n') + '\n'
}

// Renderiza com as fontes do sistema, inclusive quando a reunião tem vários alfabetos.
// Cada página A4 vira um XObject JPEG, sem enviar o documento para outro serviço.
async function pdf(text: string) {
  await document.fonts.ready
  const canvas = document.createElement('canvas')
  canvas.width = 1190
  canvas.height = 1684
  const ctx = canvas.getContext('2d')!
  const pages: Blob[] = []
  let y = 0
  function begin() {
    ctx.fillStyle = '#fff'
    ctx.fillRect(0,0,1190,1684)
    ctx.fillStyle = '#815100'
    ctx.font = 'bold 21px sans-serif'
    ctx.fillText('PROSA    /    ' + (pages.length + 1), 80, 70)
    ctx.fillRect(80, 90, 1030, 2)
    y = 152
  }
  async function finish() {
    pages.push(await new Promise<Blob>((resolve,reject) => canvas.toBlob(b => b ? resolve(b) : reject(), 'image/jpeg', .91)))
  }
  begin()
  for (const row of text.split('\n')) {
    const header = row.startsWith('#')
    const font = header ? 'bold 32px sans-serif' : '24px sans-serif'
    ctx.font = font
    let line = ''
    for (const word of row.replace(/^#+ /,'').split(/(\s+)/)) {
      for (const part of ctx.measureText(word).width > 1025 ? [...word] : [word]) {
        if (ctx.measureText(line + part).width > 1025) await writeLine()
        line += part
      }
    }
    await writeLine()
    async function writeLine() {
      if (y > 1590) { await finish(); begin() }
      ctx.font = font
      ctx.fillStyle = '#182036'
      ctx.fillText(line.trim(),80,y)
      y += header ? 54 : line ? 36 : 16
      line = ''
    }
  }
  await finish()
  const chunks: Blob[] = []
  const offsets: number[] = []
  let size = 0
  function push(...parts: BlobPart[]) {
    const chunk = new Blob(parts)
    chunks.push(chunk)
    size += chunk.size
  }
  function object(...body: BlobPart[]) {
    offsets.push(size)
    push(offsets.length + ' 0 obj\n',...body,'\nendobj\n')
  }
  push('%PDF-1.4\n')
  object('<< /Type /Catalog /Pages 2 0 R >>')
  object('<< /Type /Pages /Count '+pages.length+' /Kids [' + pages.map((_,i) => (3+i*3)+' 0 R').join(' ') + '] >>')
  pages.forEach((image,i) => {
    const id = 3 + i*3
    const ops = 'q 595 0 0 842 0 0 cm /PageImage Do Q'
    object('<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /PageImage '+(id+1)+' 0 R >> >> /Contents '+(id+2)+' 0 R >>')
    object('<< /Type /XObject /Subtype /Image /Width 1190 /Height 1684 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length '+image.size+' >>\nstream\n',image,'\nendstream')
    object('<< /Length '+ops.length+' >>\nstream\n'+ops+'\nendstream')
  })
  const index = size
  push('xref\n0 '+(offsets.length+1)+'\n0000000000 65535 f \n', ...offsets.map(n=>String(n).padStart(10,'0')+' 00000 n \n'),
    'trailer\n<< /Size '+(offsets.length+1)+' /Root 1 0 R >>\nstartxref\n'+ index +'\n%%EOF\n')
  return new Blob(chunks, {type:'application/pdf'})
}

export async function documentFile(data: Content, title: string, elapsed: number, include: boolean, format: string) {
  if (format === 'srt') return new Blob([srt(data,elapsed)],{type:'application/x-subrip'})
  const text = markdown(data,include).replace(/^# Prosa/, () => '# ' + (title || 'Prosa'))
  if (format === 'md') return new Blob([text],{type:'text/markdown'})
  const plain = text.replace(/\*\*/g,'')
  if (format === 'pdf') return pdf(plain)
  return new Blob([plain.replace(/^#+ /gm,'')], {type:'text/plain'})
}
