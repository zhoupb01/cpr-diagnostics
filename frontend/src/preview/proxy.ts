// @env browser
import type { PluginHost } from '@/api/host'
import type { CheckProxyRequest, CheckProxyResponse, IpApiRecord } from '@/api/proxyTypes'
import { json } from './reply'

function mockIpApi(ip: string): IpApiRecord {
  if (ip.startsWith('82.22.')) {
    return {
      ok: true,
      countryCode: 'GB',
      city: 'London',
      isp: 'Packethub S.A.',
      org: 'Packethub',
      asn: 'AS147049 Packethub S.A.',
      reverse: null,
      mobile: false,
      proxy: false,
      hosting: false,
      error: null,
    }
  }
  if (ip.startsWith('92.112.')) {
    return {
      ok: true,
      countryCode: 'US',
      city: 'Dallas',
      isp: 'Cogent Communications',
      org: 'Static ISP Transit',
      asn: 'AS174 Cogent',
      reverse: null,
      mobile: false,
      proxy: true,
      hosting: false,
      error: null,
    }
  }
  return {
    ok: true,
    countryCode: 'US',
    city: 'Ashburn',
    isp: 'Cloud Hosting LLC',
    org: 'Cloud Hosting',
    asn: 'AS64512 Cloud Hosting',
    reverse: null,
    mobile: false,
    proxy: false,
    hosting: true,
    error: null,
  }
}

function mockCheck(req: CheckProxyRequest): CheckProxyResponse {
  if (req.host.startsWith('9.')) {
    return {
      host: req.host,
      port: req.port,
      usedScheme: null,
      exitIp: null,
      cloudflare: {
        ok: false,
        usedScheme: null,
        latencyMs: null,
        exitIp: null,
        loc: null,
        colo: null,
        warp: null,
        error: '连接超时（疑似腾讯云 9.x 内网黑洞）',
      },
      ipApi: req.prefetchedIpApi ?? null,
      ipinfo: null,
      proxycheck: null,
      verdict: {
        grade: 'failed',
        label: '不可用',
        tags: ['腾讯云 9.x 黑洞'],
        summary: '连接超时（疑似腾讯云 9.x 内网黑洞）',
      },
    }
  }

  if (req.host.startsWith('82.22.')) {
    return {
      host: req.host,
      port: req.port,
      usedScheme: 'socks5h',
      exitIp: req.host,
      cloudflare: {
        ok: true,
        usedScheme: 'socks5h',
        latencyMs: 412,
        exitIp: req.host,
        loc: 'GB',
        colo: 'LHR',
        warp: 'off',
        error: null,
      },
      ipApi: req.prefetchedIpApi ?? mockIpApi(req.host),
      ipinfo: {
        ok: true,
        rateLimited: false,
        country: 'GB',
        city: 'London',
        org: 'AS147049 Packethub S.A.',
        companyName: 'Packethub S.A.',
        companyType: 'isp',
        asn: 'AS147049',
        asnName: 'Packethub S.A.',
        asnType: 'isp',
        privacy: {
          vpn: false,
          proxy: false,
          tor: false,
          relay: false,
          hosting: false,
          service: null,
        },
        error: null,
      },
      proxycheck: {
        ok: true,
        proxy: false,
        risk: 0,
        kind: 'Residential',
        provider: 'Packethub S.A.',
        country: 'United Kingdom',
        isoCode: 'GB',
        error: null,
      },
      verdict: {
        grade: 'recommended',
        label: '推荐',
        tags: ['双 ISP'],
        summary: '多源纯净、延迟稳定',
      },
    }
  }

  if (req.host.startsWith('92.112.')) {
    return {
      host: req.host,
      port: req.port,
      usedScheme: 'socks5h',
      exitIp: req.host,
      cloudflare: {
        ok: true,
        usedScheme: 'socks5h',
        latencyMs: 685,
        exitIp: req.host,
        loc: 'US',
        colo: 'DFW',
        warp: 'off',
        error: null,
      },
      ipApi: req.prefetchedIpApi ?? mockIpApi(req.host),
      ipinfo: {
        ok: true,
        rateLimited: false,
        country: 'US',
        city: 'Dallas',
        org: 'AS174 Cogent',
        companyName: 'Cogent',
        companyType: 'isp',
        asn: 'AS174',
        asnName: 'Cogent',
        asnType: 'isp',
        privacy: {
          vpn: false,
          proxy: false,
          tor: false,
          relay: false,
          hosting: false,
          service: null,
        },
        error: null,
      },
      proxycheck: {
        ok: true,
        proxy: false,
        risk: 0,
        kind: 'Residential',
        provider: 'Cogent',
        country: 'United States',
        isoCode: 'US',
        error: null,
      },
      verdict: {
        grade: 'usable',
        label: '可用',
        tags: ['双 ISP'],
        summary: 'ip-api 标记商用代理',
      },
    }
  }

  return {
    host: req.host,
    port: req.port,
    usedScheme: 'http',
    exitIp: req.host,
    cloudflare: {
      ok: true,
      usedScheme: 'http',
      latencyMs: 890,
      exitIp: req.host,
      loc: 'US',
      colo: 'IAD',
      warp: 'off',
      error: null,
    },
    ipApi: req.prefetchedIpApi ?? mockIpApi(req.host),
    ipinfo: {
      ok: false,
      rateLimited: true,
      country: null,
      city: null,
      org: null,
      companyName: null,
      companyType: null,
      asn: null,
      asnName: null,
      asnType: null,
      privacy: null,
      error: 'IPinfo 免费接口限速（HTTP 429）',
    },
    proxycheck: {
      ok: true,
      proxy: true,
      risk: 66,
      kind: 'VPN',
      provider: 'Cloud Hosting',
      country: 'United States',
      isoCode: 'US',
      error: null,
    },
    verdict: {
      grade: 'caution',
      label: '慎用',
      tags: ['IPinfo 限速'],
      summary: 'ip-api 判定机房；ProxyCheck 66 分（VPN）',
    },
  }
}

export const request: PluginHost['request'] = async (input) => {
  await new Promise(resolve => window.setTimeout(resolve, 260))
  if (input.method === 'POST' && input.path === 'api/batch-ip-api' && input.body) {
    const { ips } = JSON.parse(input.body) as { ips: string[] }
    const results: Record<string, IpApiRecord> = {}
    for (const ip of ips)
      results[ip] = mockIpApi(ip)
    return json({ results })
  }
  if (input.method === 'POST' && input.path === 'api/check-proxy' && input.body)
    return json(mockCheck(JSON.parse(input.body) as CheckProxyRequest))
  return json({ error: '未找到插件管理接口' }, 404)
}
