export type ProxyScheme = 'auto' | 'socks5h' | 'http'

export type VerdictGrade = 'recommended' | 'usable' | 'caution' | 'failed'

export interface IpApiRecord {
  ok: boolean
  countryCode: string | null
  city: string | null
  isp: string | null
  org: string | null
  asn: string | null
  reverse: string | null
  mobile: boolean | null
  proxy: boolean | null
  hosting: boolean | null
  error: string | null
}

export interface CloudflareTrace {
  ok: boolean
  usedScheme: string | null
  latencyMs: number | null
  exitIp: string | null
  loc: string | null
  colo: string | null
  warp: string | null
  error: string | null
}

export interface IpInfoPrivacy {
  vpn: boolean
  proxy: boolean
  tor: boolean
  relay: boolean
  hosting: boolean
  service: string | null
}

export interface IpInfoRecord {
  ok: boolean
  rateLimited: boolean
  country: string | null
  city: string | null
  org: string | null
  companyName: string | null
  companyType: string | null
  asn: string | null
  asnName: string | null
  asnType: string | null
  privacy: IpInfoPrivacy | null
  error: string | null
}

export interface ProxyCheckRecord {
  ok: boolean
  proxy: boolean | null
  risk: number | null
  kind: string | null
  provider: string | null
  country: string | null
  isoCode: string | null
  error: string | null
}

export interface Verdict {
  grade: VerdictGrade
  label: string
  tags: string[]
  summary: string
}

export interface CheckProxyRequest {
  host: string
  port: number
  username?: string
  password?: string
  scheme: ProxyScheme
  prefetchedIpApi?: IpApiRecord
}

export interface CheckProxyResponse {
  host: string
  port: number
  usedScheme: string | null
  exitIp: string | null
  cloudflare: CloudflareTrace
  ipApi: IpApiRecord | null
  ipinfo: IpInfoRecord | null
  proxycheck: ProxyCheckRecord | null
  verdict: Verdict
}

export interface BatchIpApiResponse {
  results: Record<string, IpApiRecord>
}

export interface ParsedProxy {
  id: string
  host: string
  port: number
  username?: string
  password?: string
  explicitScheme?: 'socks5h' | 'http'
}

export type RowStatus = 'pending' | 'checking' | 'done' | 'error'

export interface ProxyRow {
  proxy: ParsedProxy
  status: RowStatus
  result: CheckProxyResponse | null
  requestError: string | null
}
