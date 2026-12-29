// O que o indicador mostra em cada faixa: a fala anterior, a atual e, embaixo, o original ou um aviso.
import type { Translation } from './assistant'
import { t } from './texto'

export type Reading = {
  caption: string; partial: string; target: string; translation: Translation | null; translating: boolean
  translation_error: string; earlier: string; earlier_translation: Translation | null
}

export function rolo(s: Reading) {
  if (s.target && s.translation && !s.translation_error) {
    return { before: s.earlier_translation?.text ?? '', main: s.translation.text, under: s.partial || s.caption, translated: true, failed: false }
  }
  const failed = !!s.translation_error
  const under = failed ? t('Tradução indisponível') : s.target && s.translating ? t('Traduzindo…') : ''
  const [before, main] = s.partial ? [s.caption, s.partial] : [s.earlier, s.caption]
  return { before, main, under, translated: false, failed }
}
