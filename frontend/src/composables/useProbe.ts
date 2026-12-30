import type { Account, AccountGroup, ClientKey, FingerprintReply, ProbeMode, ProbeReply } from '@/api/accountTypes'
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { getOptions, listModels, runFingerprint, runProbe } from '@/api/account'
import {
  DEFAULT_CONCURRENCY,
  DEFAULT_FINGERPRINT_ROUNDS,
  DEFAULT_PROMPT,
  DEFAULT_REASONING_EFFORT,
  PREFERRED_KEY_PATTERN,
  PREFERRED_MODELS,
} from '@/constants'

export interface ProbeRow {
  id: string
  mode: ProbeMode
  accountId: string
  accountName: string
  requestNumber: number
  started: boolean
  reply: ProbeReply | null
  fingerprint: FingerprintReply | null
}

export interface ProbeMeta {
  inputTokens: number | null
  outputTokens: number | null
  reasoningTokens: number | null
  serviceTier: string | null
  errorCode: string | null
  retryAfter: string | null
}

function record(value: unknown) {
  return value !== null && typeof value === 'object'
    ? value as Record<string, unknown>
    : undefined
}

function numberValue(value: unknown) {
  return typeof value === 'number'
    ? value
    : null
}

function stringValue(value: unknown) {
  return typeof value === 'string'
    ? value
    : null
}

export function extractProbeMeta(raw: Record<string, unknown> | null): ProbeMeta {
  const response = record(raw?.response)
  const usage = record(response?.usage)
  const error = record(raw?.error)
  return {
    inputTokens: numberValue(usage?.input_tokens),
    outputTokens: numberValue(usage?.output_tokens),
    reasoningTokens: numberValue(record(usage?.output_tokens_details)?.reasoning_tokens),
    serviceTier: stringValue(response?.service_tier),
    errorCode: stringValue(error?.code) ?? stringValue(record(response?.error)?.code),
    retryAfter: stringValue(record(error?.headers)?.['retry-after']),
  }
}

function errorText(error: unknown) {
  return error instanceof Error
    ? error.message
    : String(error)
}

function keyCoversAccount(key: ClientKey, account: Account, enabledGroupIds: Set<string>) {
  if (!key.enabled)
    return false
  if (key.groupIds.length === 0)
    return true
  return account.groupIds.some(groupId => key.groupIds.includes(groupId) && enabledGroupIds.has(groupId))
}

function keyCoversAccounts(key: ClientKey, selectedAccounts: Account[], enabledGroupIds: Set<string>) {
  return selectedAccounts.every(account => keyCoversAccount(key, account, enabledGroupIds))
}

export function useProbe() {
  const keys = shallowRef<ClientKey[]>([])
  const accounts = shallowRef<Account[]>([])
  const groups = shallowRef<AccountGroup[]>([])
  const models = shallowRef<string[]>([])
  const loading = ref(true)
  const modelsLoading = ref(false)
  const loadError = ref('')

  const mode = ref<ProbeMode>('fingerprint')
  const clientKeyId = ref('')
  const model = ref('')
  const accountIds = ref<string[]>([])
  const reasoningEffort = ref(DEFAULT_REASONING_EFFORT)
  const prompt = ref(DEFAULT_PROMPT)
  const fingerprintRounds = ref(DEFAULT_FINGERPRINT_ROUNDS)
  const repeat = ref(1)
  const concurrency = ref(DEFAULT_CONCURRENCY)

  const rows = ref<ProbeRow[]>([])
  const running = ref(false)
  const stopping = ref(false)

  const enabledGroupIds = computed(() => new Set(
    groups.value.filter(group => group.enabled).map(group => group.id),
  ))

  const uncoveredCount = computed(() => {
    if (accountIds.value.length === 0 || !clientKeyId.value)
      return 0
    const currentKey = keys.value.find(key => key.id === clientKeyId.value)
    if (!currentKey)
      return 0
    const accountMap = new Map(accounts.value.map(account => [account.id, account]))
    return accountIds.value.filter((id) => {
      const account = accountMap.get(id)
      return account !== undefined && !keyCoversAccount(currentKey, account, enabledGroupIds.value)
    }).length
  })

  const canRun = computed(() => Boolean(
    clientKeyId.value
    && model.value
    && accountIds.value.length
    && (mode.value === 'fingerprint' || prompt.value.trim()),
  ))

  function syncKeyToSelection(selectedIds: string[]) {
    if (selectedIds.length === 0)
      return
    const accountMap = new Map(accounts.value.map(account => [account.id, account]))
    const selectedAccounts = selectedIds
      .map(id => accountMap.get(id))
      .filter((account): account is Account => account !== undefined)
    if (selectedAccounts.length === 0)
      return
    const currentKey = keys.value.find(key => key.id === clientKeyId.value)
    if (currentKey && keyCoversAccounts(currentKey, selectedAccounts, enabledGroupIds.value))
      return
    const candidate = keys.value.find(key => keyCoversAccounts(key, selectedAccounts, enabledGroupIds.value))
    if (candidate)
      clientKeyId.value = candidate.id
  }

  async function loadOptions() {
    loading.value = true
    loadError.value = ''
    try {
      const options = await getOptions()
      keys.value = [...options.keys].sort((a, b) =>
        Number(PREFERRED_KEY_PATTERN.test(b.name)) - Number(PREFERRED_KEY_PATTERN.test(a.name)),
      )
      accounts.value = options.accounts
      groups.value = options.groups
      if (!keys.value.some(key => key.id === clientKeyId.value && key.enabled))
        clientKeyId.value = keys.value.find(key => key.enabled)?.id ?? ''
      syncKeyToSelection(accountIds.value)
    }
    catch (error) {
      loadError.value = errorText(error)
    }
    finally {
      loading.value = false
    }
  }

  watch(accountIds, syncKeyToSelection)

  watch(clientKeyId, async (id) => {
    models.value = []
    if (!id)
      return
    modelsLoading.value = true
    try {
      const list = await listModels(id)
      // 切换 Key 后旧请求的结果作废
      if (id !== clientKeyId.value)
        return
      models.value = list
      if (!list.includes(model.value))
        model.value = PREFERRED_MODELS.find(preferred => list.includes(preferred)) ?? list[0] ?? ''
    }
    catch (error) {
      if (id === clientKeyId.value)
        loadError.value = errorText(error)
    }
    finally {
      if (id === clientKeyId.value)
        modelsLoading.value = false
    }
  })

  // 一次请求只测一个账号，最多 concurrency 个同时在途；停止只拦下还没发出的请求
  async function run() {
    if (!canRun.value || running.value)
      return
    const names = new Map(accounts.value.map(account => [account.id, account.name]))
    const uniqueAccountIds = Array.from(new Set(accountIds.value))
    const activeMode = mode.value
    const selectedRounds = fingerprintRounds.value
    const probeInput = {
      clientKeyId: clientKeyId.value,
      model: model.value,
      reasoningEffort: reasoningEffort.value,
      prompt: prompt.value,
    }
    rows.value = activeMode === 'fingerprint'
      ? uniqueAccountIds.map(accountId => ({
          id: `fp:${accountId}`,
          mode: 'fingerprint',
          accountId,
          accountName: names.get(accountId) ?? accountId,
          requestNumber: 1,
          started: false,
          reply: null,
          fingerprint: null,
        }))
      : uniqueAccountIds.flatMap(accountId => Array.from({ length: repeat.value }, (_, index) => ({
          id: `${accountId}#${index + 1}`,
          mode: 'custom' as const,
          accountId,
          accountName: names.get(accountId) ?? accountId,
          requestNumber: index + 1,
          started: false,
          reply: null,
          fingerprint: null,
        })))
    running.value = true
    stopping.value = false
    let nextIndex = 0
    async function worker() {
      while (!stopping.value && nextIndex < rows.value.length) {
        const row = rows.value[nextIndex++]!
        row.started = true
        if (activeMode === 'fingerprint') {
          try {
            row.fingerprint = await runFingerprint({
              clientKeyId: probeInput.clientKeyId,
              accountId: row.accountId,
              model: probeInput.model,
              rounds: selectedRounds,
            })
          }
          catch (error) {
            row.fingerprint = {
              accountId: row.accountId,
              verdict: 'failed',
              prediction: null,
              probability: null,
              validRounds: 0,
              requestedRounds: selectedRounds,
              totalMs: 0,
              topP: null,
              topPSignal: null,
              candidates: [],
              samples: [],
              error: errorText(error),
            }
          }
        }
        else {
          try {
            row.reply = await runProbe({ ...probeInput, accountId: row.accountId })
          }
          catch (error) {
            row.reply = {
              accountId: row.accountId,
              firstTokenMs: null,
              totalMs: 0,
              output: '',
              error: errorText(error),
              rawResponse: null,
              topP: null,
              topPSignal: null,
            }
          }
        }
      }
    }
    try {
      const count = Math.min(concurrency.value, rows.value.length)
      await Promise.all(Array.from({ length: count }, worker))
    }
    finally {
      running.value = false
      stopping.value = false
    }
  }

  function stop() {
    stopping.value = true
  }

  onMounted(loadOptions)

  return {
    keys,
    accounts,
    groups,
    models,
    loading,
    modelsLoading,
    loadError,
    mode,
    clientKeyId,
    model,
    accountIds,
    reasoningEffort,
    prompt,
    fingerprintRounds,
    repeat,
    concurrency,
    rows,
    running,
    stopping,
    uncoveredCount,
    canRun,
    loadOptions,
    run,
    stop,
  }
}
