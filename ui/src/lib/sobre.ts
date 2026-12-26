import { t } from './texto'

export interface About { version: string; os: string; desktop: string }
export const repo = 'https://github.com/fabiojansenbr/prosa'

const CANCELLED = ['Cancelado', 'Canceled', 'Cancelled']
export const cancelled = (error?: string | null) => CANCELLED.includes(error ?? '')

// O histórico guarda texto livre, inclusive de antes da troca de idioma.
// Só rótulos fixos podem sair do app.
const categories = [
  [t('Microfone'), 'Microfone indisponível', 'Microphone unavailable', 'Micrófono no disponible'],
  [t('Sem fala'), 'Não ouvi nenhuma fala', "I didn't hear any speech", 'No escuché ninguna voz'],
  [t('Configuração'), 'Falta configurar', 'Not set up yet', 'Falta configurar'],
  [t('Autenticação'), 'Chave ou login recusado', 'Key or sign-in rejected', 'Clave o inicio de sesión rechazado'],
  [t('Limite de uso'), 'Limite de uso atingido', 'Usage limit reached', 'Límite de uso alcanzado'],
  [t('Conexão'), 'Sem conexão', 'No connection', 'Sin conexión'],
  [t('Inserção'), 'Não foi possível inserir', 'Could not insert the text', 'No se pudo insertar el texto'],
  [t('Armazenamento'), 'Falha ao gravar dados', 'Could not save data', 'No se pudieron guardar los datos'],
  [t('Interno'), 'O Prosa teve um erro interno', 'Prosa had an internal error', 'Prosa tuvo un error interno'],
  [t('Cancelamento'), ...CANCELLED],
  [t('Interrupção'), 'O Prosa fechou', 'Prosa closed', 'Prosa se cerró'],
]

export function issue({ version, os, desktop }: About, failure?: string | null) {
  const lines = [t('O que aconteceu?'), '', '', `Prosa: ${version}`, t('Sistema: {os}', { os }), t('Ambiente: {desktop}', { desktop })]
  if (failure !== undefined) {
    const category = categories.find(([, ...prefixes]) => prefixes.some((prefix) => failure?.startsWith(prefix)))?.[0]
    const provider = / (respondeu com erro|replied with an error|respondió con un error):/.test(failure ?? '')
    lines.push(t('Erro: {tipo}', { tipo: category ?? (provider ? t('Provedor') : t('Outro')) }))
  }
  return `${repo}/issues/new?body=${encodeURIComponent(lines.join('\n'))}`
}
