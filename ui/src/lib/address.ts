/** Lê o endereço como o Rust lê: comparar texto deixaria `http://localhost:x@evil.com` passar por local. */
export function parseServer(address: string): URL | null {
  try {
    const url = new URL(address.trim())
    return ['http:', 'https:'].includes(url.protocol) && url.hostname ? url : null
  } catch {
    return null
  }
}

/** O servidor é este computador. */
export function isLoopback(address: string) {
  const host = parseServer(address)?.hostname
  return !!host && (host === 'localhost' || host === '[::1]' || /^127\.\d+\.\d+\.\d+$/.test(host))
}

/** Usuário ou senha no endereço: serve para disfarçar o servidor e iria parar no arquivo de preferências. */
export function hasCredentials(address: string) {
  const url = parseServer(address)
  return url ? !!(url.username || url.password) : /^\s*https?:[\\/]*[^\\/?#]*@/i.test(address)
}

/** Sai deste computador sem criptografia. */
export const isExposed = (address: string) => parseServer(address)?.protocol === 'http:' && !isLoopback(address)
