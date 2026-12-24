import type { ParsedProxy } from '@/api/proxyTypes'

export interface ParseResult {
  items: ParsedProxy[]
  invalidCount: number
}

function parsePort(raw: string): number | null {
  if (!/^\d{1,5}$/.test(raw))
    return null
  const value = Number(raw)
  return value >= 1 && value <= 65535
    ? value
    : null
}

function isValidHost(host: string): boolean {
  if (!host || host.length > 253)
    return false
  return !/[\s/@?#]/.test(host)
}

function parseUrlLine(line: string): Omit<ParsedProxy, 'id'> | null {
  let url: URL
  try {
    url = new URL(line)
  }
  catch {
    return null
  }
  const protocol = url.protocol.toLowerCase()
  let explicitScheme: 'socks5h' | 'http'
  if (protocol === 'socks5h:' || protocol === 'socks5:')
    explicitScheme = 'socks5h'
  else if (protocol === 'http:' || protocol === 'https:')
    explicitScheme = 'http'
  else
    return null

  const host = url.hostname.replace(/^\[|\]$/g, '')
  const port = parsePort(url.port)
  if (!isValidHost(host) || port === null)
    return null

  const username = url.username
    ? decodeURIComponent(url.username)
    : undefined
  const password = url.password
    ? decodeURIComponent(url.password)
    : undefined
  return {
    host,
    port,
    username,
    password,
    explicitScheme,
  }
}

function parseColonLine(line: string): Omit<ParsedProxy, 'id'> | null {
  if (line.startsWith('[')) {
    const closeIdx = line.indexOf(']')
    if (closeIdx < 2 || line[closeIdx + 1] !== ':')
      return null
    const host = line.slice(1, closeIdx).trim()
    const rest = line.slice(closeIdx + 2)
    return parsePortAndAuth(host, rest)
  }
  const firstColon = line.indexOf(':')
  if (firstColon < 1)
    return null
  const host = line.slice(0, firstColon).trim()
  const rest = line.slice(firstColon + 1)
  return parsePortAndAuth(host, rest)
}

function parsePortAndAuth(host: string, rest: string): Omit<ParsedProxy, 'id'> | null {
  if (!isValidHost(host))
    return null
  const secondColon = rest.indexOf(':')
  if (secondColon === -1) {
    const port = parsePort(rest.trim())
    return port === null
      ? null
      : { host, port }
  }
  const port = parsePort(rest.slice(0, secondColon).trim())
  if (port === null)
    return null
  const authPart = rest.slice(secondColon + 1)
  const thirdColon = authPart.indexOf(':')
  if (thirdColon === -1)
    return null
  const username = authPart.slice(0, thirdColon).trim()
  const password = authPart.slice(thirdColon + 1).trim()
  if (!username)
    return null
  return {
    host,
    port,
    username,
    password: password || undefined,
  }
}

export function parseProxyLines(raw: string): ParseResult {
  const items: ParsedProxy[] = []
  const seen = new Set<string>()
  let invalidCount = 0

  for (const rawLine of raw.split(/\r?\n/)) {
    const line = rawLine.trim()
    if (!line || line.startsWith('#'))
      continue
    const parsed = line.includes('://')
      ? parseUrlLine(line)
      : parseColonLine(line)
    if (!parsed) {
      invalidCount += 1
      continue
    }
    const key = `${parsed.explicitScheme ?? ''}|${parsed.host}|${parsed.port}|${parsed.username ?? ''}|${parsed.password ?? ''}`
    if (seen.has(key))
      continue
    seen.add(key)
    items.push({ id: `${parsed.host}:${parsed.port}#${items.length}`, ...parsed })
  }

  return { items, invalidCount }
}

export function formatProxyUrl(proxy: ParsedProxy, scheme: 'socks5h' | 'http'): string {
  const host = proxy.host.includes(':')
    ? `[${proxy.host}]`
    : proxy.host
  const auth = proxy.username
    ? `${encodeURIComponent(proxy.username)}:${encodeURIComponent(proxy.password ?? '')}@`
    : ''
  return `${scheme}://${auth}${host}:${proxy.port}`
}

export function formatOriginalLine(proxy: ParsedProxy): string {
  const host = proxy.host.includes(':')
    ? `[${proxy.host}]`
    : proxy.host
  if (proxy.username)
    return `${host}:${proxy.port}:${proxy.username}:${proxy.password ?? ''}`
  return `${host}:${proxy.port}`
}
