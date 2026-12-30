import type {
  CacheReport,
  FingerprintInput,
  FingerprintReply,
  HealthReport,
  ProbeInput,
  ProbeOptions,
  ProbeReply,
} from './accountTypes'
import { request } from './host'

export function getOptions(): Promise<ProbeOptions> {
  return request('GET', 'api/options')
}

export async function listModels(clientKeyId: string): Promise<string[]> {
  const reply = await request<{ models: string[] }>('POST', 'api/models', { clientKeyId })
  return reply.models
}

export function getHealth(): Promise<HealthReport> {
  return request('GET', 'api/health')
}

export function getCache(accountIds: string[], days: number): Promise<CacheReport> {
  return request('POST', 'api/cache', { accountIds, days })
}

export function runProbe(input: ProbeInput): Promise<ProbeReply> {
  return request('POST', 'api/probe', input)
}

export function runFingerprint(input: FingerprintInput): Promise<FingerprintReply> {
  return request('POST', 'api/fingerprint', input)
}
