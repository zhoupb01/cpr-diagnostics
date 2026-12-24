import type {
  BatchIpApiResponse,
  CheckProxyRequest,
  CheckProxyResponse,
} from './proxyTypes'
import { request } from './host'

export function batchIpApi(ips: string[]): Promise<BatchIpApiResponse> {
  return request('POST', 'api/batch-ip-api', { ips })
}

export function checkProxy(payload: CheckProxyRequest): Promise<CheckProxyResponse> {
  return request('POST', 'api/check-proxy', payload)
}
