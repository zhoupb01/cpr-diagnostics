// @env browser
import type { AccountHealth } from '@/api/accountTypes'
import type { PluginHost } from '@/api/host'
import { json } from './reply'

const groups = [
  {
    id: 'grp-main',
    name: '主力号池',
    color: '#2563EBFF',
    enabled: true,
  },
  {
    id: 'grp-new',
    name: '新号观察',
    color: '#16A34AFF',
    enabled: true,
  },
  {
    id: 'grp-backup',
    name: '备用池',
    color: '#D97706FF',
    enabled: false,
  },
]

const accounts = [
  {
    id: 'acc-1',
    name: 'openai-plus-01',
    email: 'plus01@example.com',
    provider: 'openai',
    enabled: true,
    groupIds: ['grp-main', 'grp-new'],
  },
  {
    id: 'acc-2',
    name: 'openai-pro-02',
    email: null,
    provider: 'openai',
    enabled: true,
    groupIds: ['grp-main'],
  },
  {
    id: 'acc-3',
    name: 'xai-03',
    email: 'xai03@example.com',
    provider: 'xai',
    enabled: true,
    groupIds: [],
  },
  {
    id: 'acc-4',
    name: 'openai-paused',
    email: null,
    provider: 'openai',
    enabled: false,
    groupIds: ['grp-main'],
  },
  {
    id: 'acc-5',
    name: 'openai-pro-05',
    email: 'pro05@example.com',
    provider: 'openai',
    enabled: true,
    groupIds: ['grp-new', 'grp-backup'],
  },
  {
    id: 'acc-6',
    name: 'openai-new-06',
    email: 'new06@example.com',
    provider: 'openai',
    enabled: true,
    groupIds: ['grp-new'],
  },
]

const minute = 60_000
const now = Date.now()

const healthRecords: Record<string, AccountHealth> = {
  'acc-1': {
    accountId: 'acc-1',
    status: 'ok',
    abnormalStreak: 0,
    lastNormalMs: now - minute,
    lastAbnormalMs: null,
    abnormalSinceMs: null,
    lastTopP: 1,
    lastModel: 'gpt-6.3-astra',
    lastCheckedMs: now - minute,
    fingerprintModel: 'gpt-6.3-astra',
    fingerprintDegraded: false,
    fingerprintAtMs: now - 15 * minute,
  },
  'acc-2': {
    accountId: 'acc-2',
    status: 'degraded',
    abnormalStreak: 4,
    lastNormalMs: now - 42 * minute,
    lastAbnormalMs: now - minute,
    abnormalSinceMs: now - 40 * minute,
    lastTopP: 0.98,
    lastModel: 'gpt-6.3-astra',
    lastCheckedMs: now - minute,
    fingerprintModel: 'gpt-5.6-luna',
    fingerprintDegraded: true,
    fingerprintAtMs: now - 2 * minute,
  },
  'acc-4': {
    accountId: 'acc-4',
    status: 'abnormal',
    abnormalStreak: 5,
    lastNormalMs: now - 26 * 60 * minute,
    lastAbnormalMs: now - 25 * 60 * minute,
    abnormalSinceMs: now - 27 * 60 * minute,
    lastTopP: 0.98,
    lastModel: 'gpt-6.3-astra',
    lastCheckedMs: now - 25 * 60 * minute,
    fingerprintModel: null,
    fingerprintDegraded: null,
    fingerprintAtMs: null,
  },
  'acc-5': {
    accountId: 'acc-5',
    status: 'suspect',
    abnormalStreak: 1,
    lastNormalMs: now - 10 * minute,
    lastAbnormalMs: now - 4 * minute,
    abnormalSinceMs: now - 4 * minute,
    lastTopP: 0.98,
    lastModel: 'gpt-6.3-astra',
    lastCheckedMs: now - 4 * minute,
    fingerprintModel: null,
    fingerprintDegraded: null,
    fingerprintAtMs: null,
  },
}

const lastUsedMs: Record<string, number> = {
  'acc-1': now - minute,
  'acc-2': now - minute,
  'acc-4': now - 25 * 60 * minute,
  'acc-5': now - minute,
}

// [模型, 请求数, 输入 Token, 命中率]，acc-3 没有记录，acc-6 请求太少
const usage: Record<string, [string, number, number, number][]> = {
  'acc-1': [
    [
      'gpt-6.3-astra',
      3000,
      300_000_000,
      0.97,
    ],
    [
      'codex-auto-review',
      400,
      40_000_000,
      0.91,
    ],
    ['gpt-6.2-sol', 200, 20_000_000, 0.9],
    ['gpt-6-luna', 150, 15_000_000, 0.05],
    ['gpt-6.1-terra', 100, 5_000_000, 0.88],
  ],
  'acc-2': [
    [
      'gpt-6.3-astra',
      1000,
      100_000_000,
      0.98,
    ],
  ],
  'acc-5': [
    ['gpt-6.3-astra', 600, 30_000_000, 0.8],
    ['gpt-6-luna', 200, 9_000_000, 0.6],
  ],
  'acc-6': [
    ['gpt-6.3-astra', 3, 600, 0],
  ],
}

function delay(ms: number) {
  return new Promise(resolve => window.setTimeout(resolve, ms))
}

export const request: PluginHost['request'] = async (input) => {
  await delay(120)
  const body = input.body
    ? JSON.parse(input.body) as Record<string, unknown>
    : {}
  if (input.method === 'GET' && input.path === 'api/options') {
    return json({
      keys: [
        {
          id: 'key-main',
          name: '主力 Key',
          enabled: true,
          groupIds: ['grp-main'],
        },
        {
          id: 'key-new',
          name: '新号 Key',
          enabled: true,
          groupIds: ['grp-new'],
        },
        {
          id: 'key-off',
          name: '已停用 Key',
          enabled: false,
          groupIds: ['grp-backup'],
        },
        {
          id: 'key-probe',
          name: 'Test 专用',
          enabled: true,
          groupIds: [],
        },
      ],
      accounts,
      groups,
    })
  }
  if (input.method === 'GET' && input.path === 'api/health') {
    return json({
      accounts: Object.values(healthRecords),
      lastUsedMs,
    })
  }
  if (input.method === 'POST' && input.path === 'api/cache') {
    const { accountIds, days } = body as { accountIds: string[], days: number }
    return json({
      accounts: Object.fromEntries(accountIds.map(id => [
        id,
        (usage[id] ?? []).map(([model, requests, inputTokens, rate]) => ({
          model,
          requests: requests * days,
          inputTokens: inputTokens * days,
          cachedInputTokens: Math.round(inputTokens * days * rate),
        })),
      ])),
    })
  }
  if (input.method === 'POST' && input.path === 'api/models') {
    return json({
      models: ['gpt-6.3-astra', 'gpt-6.2-sol', 'gpt-6.1-sol'],
    })
  }
  if (input.method === 'POST' && input.path === 'api/fingerprint') {
    const started = Date.now()
    const accountId = String(body.accountId ?? '')
    const rounds = Number(body.rounds ?? 3)
    const model = String(body.model ?? 'gpt-6.3-astra')
    await delay(900 + Math.random() * 600)
    if (accountId === 'acc-3') {
      const error = {
        message: 'Our servers are currently overloaded. Please try again later.',
        type: 'service_unavailable_error',
        code: 'server_is_overloaded',
        headers: { 'retry-after': '307' },
      }
      return json({
        accountId,
        verdict: 'failed',
        prediction: null,
        probability: null,
        validRounds: 0,
        requestedRounds: rounds,
        totalMs: Date.now() - started,
        topP: null,
        topPSignal: null,
        candidates: [],
        samples: [
          {
            round: 1,
            expectedCount: 308,
            parsedCount: 0,
            minimumCount: 170,
            accepted: false,
            firstTokenMs: null,
            totalMs: Date.now() - started,
            output: '',
            rawResponse: { type: 'error', error },
            error: error.message,
          },
        ],
        error: error.message,
      })
    }
    const degraded = accountId === 'acc-2' || accountId === 'acc-5'
    const prediction = degraded ? 'gpt-5.6-luna' : 'gpt-6.3-astra'
    const probability = rounds === 3
      ? (degraded ? 0.992 : 0.946)
      : null
    const topP = model.includes('astra')
      ? (degraded ? 0.98 : 1)
      : null
    const topPSignal = topP === null
      ? null
      : (degraded ? 'abnormal' : 'normal')
    const checkedAt = Date.now()
    lastUsedMs[accountId] = checkedAt
    healthRecords[accountId] = {
      accountId,
      status: degraded ? 'degraded' : 'ok',
      abnormalStreak: degraded ? 3 : 0,
      lastNormalMs: degraded ? null : checkedAt,
      lastAbnormalMs: degraded ? checkedAt : null,
      abnormalSinceMs: degraded ? checkedAt : null,
      lastTopP: topP,
      lastModel: model,
      lastCheckedMs: checkedAt,
      fingerprintModel: prediction,
      fingerprintDegraded: degraded,
      fingerprintAtMs: checkedAt,
    }
    return json({
      accountId,
      verdict: degraded ? 'degraded' : 'normal',
      prediction,
      probability,
      validRounds: rounds,
      requestedRounds: rounds,
      totalMs: Date.now() - started,
      topP,
      topPSignal,
      candidates: degraded
        ? [
            {
              model: 'gpt-5.6-luna',
              family: 'gpt',
              probability: rounds === 3
                ? 0.992
                : null,
              score: 15.4,
            },
            {
              model: 'gpt-6-luna',
              family: 'gpt',
              probability: rounds === 3
                ? 0.006
                : null,
              score: 8.2,
            },
            {
              model: 'gpt-6.3-astra',
              family: 'gpt',
              probability: rounds === 3
                ? 0.001
                : null,
              score: 3.1,
            },
          ]
        : [
            {
              model: 'gpt-6.3-astra',
              family: 'gpt',
              probability: rounds === 3
                ? 0.946
                : null,
              score: 14.8,
            },
            {
              model: 'gpt-6.2-astra',
              family: 'gpt',
              probability: rounds === 3
                ? 0.048
                : null,
              score: 12.1,
            },
            {
              model: 'gpt-5.6-luna',
              family: 'gpt',
              probability: rounds === 3
                ? 0.001
                : null,
              score: 2.3,
            },
          ],
      samples: Array.from({ length: rounds }, (_, index) => ({
        round: index + 1,
        expectedCount: 300 + index * 4,
        parsedCount: 300 + index * 4,
        minimumCount: 165 + index * 2,
        accepted: true,
        firstTokenMs: 320 + index * 40,
        totalMs: 2100 + index * 180,
        output: '42, 117, 289, 14, 305...',
        rawResponse: {
          type: 'response.completed',
          response: {
            model,
            top_p: topP ?? 1,
            usage: {
              input_tokens: 96,
              output_tokens: 520,
              output_tokens_details: { reasoning_tokens: 64 },
            },
          },
        },
        error: null,
      })),
      error: null,
    })
  }
  if (input.method === 'POST' && input.path === 'api/probe') {
    const started = Date.now()
    const accountId = String(body.accountId ?? '')
    const model = String(body.model ?? 'gpt-6.3-astra')
    await delay(900 + Math.random() * 900)
    if (accountId === 'acc-3') {
      const error = {
        message: 'Our servers are currently overloaded. Please try again later.',
        type: 'service_unavailable_error',
        param: null,
        code: 'server_is_overloaded',
        headers: { 'retry-after': '307', 'retry-after-ms': '307000' },
      }
      return json({
        accountId,
        firstTokenMs: null,
        totalMs: Date.now() - started,
        output: '',
        error: error.message,
        rawResponse: { type: 'error', sequence_number: 3, error },
        topP: null,
        topPSignal: null,
      })
    }
    lastUsedMs[accountId] = Date.now()
    const degraded = accountId === 'acc-2'
    const topP = model.includes('astra')
      ? (degraded ? 0.98 : 1)
      : null
    const topPSignal = topP === null
      ? null
      : (degraded ? 'abnormal' : 'normal')
    const sampleUsage = accountId === 'acc-1'
      ? {
          input_tokens: 202,
          output_tokens: 769,
          output_tokens_details: { reasoning_tokens: 516 },
          total_tokens: 971,
        }
      : {
          input_tokens: 250,
          output_tokens: 813,
          output_tokens_details: { reasoning_tokens: 486 },
          total_tokens: 1063,
        }
    return json({
      accountId,
      firstTokenMs: 420 + Math.round(Math.random() * 300),
      totalMs: Date.now() - started,
      output: '最坏情况下先摸出所有西瓜味（12 个）\n再摸出同一形状的全部苹果味和桃子味……\n\n答案：**21 个**',
      error: null,
      rawResponse: {
        type: 'response.completed',
        response: {
          model,
          top_p: topP ?? 1,
          service_tier: 'default',
          usage: sampleUsage,
        },
      },
      topP,
      topPSignal,
    })
  }
  return json({ error: '未找到插件管理接口' }, 404)
}
