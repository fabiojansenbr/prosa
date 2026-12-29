// A leitura ao vivo com palco fixo: a frase atual troca no lugar, uma vez por fala, e o que está sendo dito corre em uma linha.
// A regra é a mesma de `Session::status` no Rust.
import type { Translation } from './assistant'
import { t } from './texto'

export type Reading = {
  caption: string; partial: string; waiting: string; target: string; translation: Translation | null; translation_error: string
}
export type Primary = 'translation' | 'original'
type Spoken = { at: number; kind: string; text: string; translation?: Translation }

const joined = (parts: string[]) => parts.filter(Boolean).join(' ')

/** O que o indicador mostra: a frase atual e, embaixo, o que ainda espera tradução e o que está sendo dito. */
export function rolo(s: Reading) {
  const failed = !!s.translation_error
  const translated = !failed && !!s.target && !!s.translation
  const main = translated ? s.translation!.text : s.caption
  const under = failed ? t('Tradução indisponível') : joined([s.waiting, s.partial])
  return { main, under, translated, failed, long: main.length > 160 }
}

/** O que a janela mostra: o histórico, a fala atual e o que corre em "Ouvindo". `lines` vem em qualquer ordem. */
export function palco<L extends Spoken>(lines: L[], partial: string, target: string, primary: Primary) {
  // A ordenação é estável: falas do mesmo instante ficam na ordem recebida.
  const ordered = [...lines].sort((a, b) => a.at - b.at)
  const lang = primary === 'translation' ? target : ''
  // As atrasadas: no fim, até 3 falas sem tradução no idioma de destino, parando na pausa.
  let first = ordered.length
  while (lang && first > 0 && ordered.length - first < 3 && ordered[first - 1].kind !== 'pause' && ordered[first - 1].translation?.lang !== lang) first--
  const late = ordered.slice(first)
  const now = first > 0 && ordered[first - 1].kind !== 'pause' ? ordered[first - 1] : undefined
  return {
    history: ordered.slice(0, now ? first - 1 : first),
    now,
    heard: joined([...late.map((line) => line.text), partial]),
    pending: late.length > 0,
  }
}
