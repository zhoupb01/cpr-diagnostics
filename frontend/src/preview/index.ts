// @env browser
import type { PluginHost } from '@/api/host'
import { applyTheme, createTheme } from '@codex-proxy/ui/theme'
import { request as accountRequest } from './account'
import { request as proxyRequest } from './proxy'

export const previewPages = [
  { id: 'account-probe', title: '账号测试' },
  { id: 'proxy-checker', title: '代理 IP 体检' },
]

export function installPreviewHost(): boolean {
  if (!import.meta.env.DEV)
    return false
  const params = new URLSearchParams(window.location.search)
  const theme = params.get('theme') === 'dark'
    ? 'dark'
    : 'light'
  const page = previewPages.find(item => item.id === params.get('page')) ?? previewPages[0]
  applyTheme(document.documentElement, createTheme({ scheme: theme }))
  const host: PluginHost = {
    version: 2,
    theme,
    page,
    request: page.id === 'proxy-checker'
      ? proxyRequest
      : accountRequest,
  }
  Object.defineProperty(window, 'codexProxyPlugin', { configurable: true, value: host })
  return true
}
