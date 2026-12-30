export interface ClientKey {
  id: string
  name: string
  enabled: boolean
  groupIds: string[]
}

export interface Account {
  id: string
  name: string
  email: string | null
  provider: string
  enabled: boolean
  groupIds: string[]
}

export interface AccountGroup {
  id: string
  name: string
  color: string
  enabled: boolean
}

export interface ProbeOptions {
  keys: ClientKey[]
  accounts: Account[]
  groups: AccountGroup[]
}

export type ProbeMode = 'fingerprint' | 'custom'
export type TopPSignal = 'normal' | 'abnormal'
export type AccountHealthStatus = 'ok' | 'suspect' | 'abnormal' | 'degraded'
export type FingerprintVerdict = 'degraded' | 'normal' | 'inconclusive' | 'failed'

export interface ProbeInput {
  clientKeyId: string
  accountId: string
  model: string
  reasoningEffort: string
  prompt: string
}

export interface FingerprintInput {
  clientKeyId: string
  accountId: string
  model: string
  rounds: number
}

export interface AccountHealth {
  accountId: string
  status: AccountHealthStatus
  abnormalStreak: number
  lastNormalMs: number | null
  lastAbnormalMs: number | null
  abnormalSinceMs: number | null
  lastTopP: number | null
  lastModel: string
  lastCheckedMs: number
  fingerprintModel: string | null
  fingerprintDegraded: boolean | null
  fingerprintAtMs: number | null
}

export interface HealthReport {
  accounts: AccountHealth[]
  // 账号 ID 到最后使用时间，包含所有模型
  lastUsedMs: Record<string, number>
}

export interface ModelUsage {
  model: string
  requests: number
  inputTokens: number
  cachedInputTokens: number
}

export interface CacheReport {
  // 账号 ID 到各模型用量，输入最多的排最前
  accounts: Record<string, ModelUsage[]>
}

export interface ProbeReply {
  accountId: string
  firstTokenMs: number | null
  totalMs: number
  output: string
  error: string | null
  rawResponse: Record<string, unknown> | null
  topP: number | null
  topPSignal: TopPSignal | null
}

export interface FingerprintCandidate {
  model: string
  family: string
  probability: number | null
  score: number
}

export interface FingerprintSample {
  round: number
  expectedCount: number
  parsedCount: number
  minimumCount: number
  accepted: boolean
  firstTokenMs: number | null
  totalMs: number
  output: string
  rawResponse: Record<string, unknown> | null
  error: string | null
}

export interface FingerprintReply {
  accountId: string
  verdict: FingerprintVerdict
  prediction: string | null
  probability: number | null
  validRounds: number
  requestedRounds: number
  totalMs: number
  topP: number | null
  topPSignal: TopPSignal | null
  candidates: FingerprintCandidate[]
  samples: FingerprintSample[]
  error: string | null
}
