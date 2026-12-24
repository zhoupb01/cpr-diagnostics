// @env browser
export interface ManagementReply {
  status: number
  contentType: string
  body: ArrayBuffer
}

// 只声明本插件用到的宿主桥方法
export interface PluginHost {
  readonly version: 2
  readonly page?: Readonly<{ id: string, title: string }>
  readonly theme: 'light' | 'dark'
  request: (input: {
    method: 'GET' | 'POST'
    path: string
    contentType?: string
    body?: string
  }) => Promise<ManagementReply>
}

export function getHost(): PluginHost {
  const host = window.codexProxyPlugin
  if (!host || host.version !== 2)
    throw new Error('请从网关的插件管理页面打开')
  return host
}

// 路径是插件注册的相对路由，实例定位由宿主负责
export async function request<T>(method: 'GET' | 'POST', path: string, data?: unknown): Promise<T> {
  const reply = await getHost().request({
    method,
    path,
    ...(data === undefined
      ? {}
      : {
          contentType: 'application/json',
          body: JSON.stringify(data),
        }),
  })
  const value = JSON.parse(new TextDecoder().decode(reply.body)) as T & { error?: string }
  if (reply.status < 200 || reply.status >= 300)
    throw new Error(value.error ?? `插件请求失败（HTTP ${reply.status}）`)
  return value
}
