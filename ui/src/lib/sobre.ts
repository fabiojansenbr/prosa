export interface About { version: string; os: string; desktop: string }
export const repo = 'https://github.com/fabiojansenbr/prosa'

// O histórico guarda texto livre. Só rótulos fixos podem sair do app.
const categories = [
  ['Microfone indisponível', 'Microfone'], ['Não ouvi nenhuma fala', 'Sem fala'],
  ['Falta configurar', 'Configuração'], ['Chave ou login recusado', 'Autenticação'],
  ['Limite de uso atingido', 'Limite de uso'], ['Sem conexão', 'Conexão'],
  ['Não foi possível inserir', 'Inserção'], ['Falha ao gravar dados', 'Armazenamento'],
  ['O Prosa teve um erro interno', 'Interno'], ['Cancelado', 'Cancelamento'],
  ['O Prosa fechou', 'Interrupção'],
]

export function issue({ version, os, desktop }: About, failure?: string | null) {
  const lines = ['O que aconteceu?', '', '', `Prosa: ${version}`, `Sistema: ${os}`, `Ambiente: ${desktop}`]
  if (failure !== undefined) {
    const category = categories.find(([prefix]) => failure?.startsWith(prefix))?.[1]
    lines.push(`Erro: ${category ?? (failure?.includes(' respondeu com erro:') ? 'Provedor' : 'Outro')}`)
  }
  return `${repo}/issues/new?body=${encodeURIComponent(lines.join('\n'))}`
}
