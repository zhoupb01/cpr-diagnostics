import type { SelectOption } from '@codex-proxy/ui'
import type { Account, AccountGroup, ClientKey, FingerprintReply, ProbeReply } from '@/api/accountTypes'
import { ZNotification } from '@codex-proxy/ui'
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { getOptions, listModels, runFingerprint, runProbe } from '@/api/account'
import {
  AUTO_CLIENT_KEY,
  DEFAULT_CONCURRENCY,
  DEFAULT_FINGERPRINT_ROUNDS,
  DEFAULT_PROMPT,
  DEFAULT_REASONING_EFFORT,
  PREFERRED_KEY_PATTERN,
  PREFERRED_MODELS,
} from '@/constants'

export interface FingerprintTask {
  status: 'queued' | 'running' | 'done'
  rounds: number
  reply: FingerprintReply | null
  updatedAtMs: number
}

export interface CustomProbeRow {
  id: string
  accountId: string
  accountName: string
  requestNumber: number
  started: boolean
  reply: ProbeReply | null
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

function failedFingerprintReply(accountId: string, requestedRounds: number, error: string): FingerprintReply {
  return {
    accountId,
    verdict: 'failed',
    prediction: null,
    probability: null,
    validRounds: 0,
    requestedRounds,
    totalMs: 0,
    topP: null,
    topPSignal: null,
    candidates: [],
    samples: [],
    error,
  }
}

function failedProbeReply(accountId: string, error: string): ProbeReply {
  return {
    accountId,
    firstTokenMs: null,
    totalMs: 0,
    output: '',
    error,
    rawResponse: null,
    topP: null,
    topPSignal: null,
  }
}

async function runPool<T>(
  items: T[],
  limit: number,
  shouldStop: () => boolean,
  task: (item: T) => Promise<void>,
) {
  let nextIndex = 0
  async function worker() {
    while (!shouldStop() && nextIndex < items.length)
      await task(items[nextIndex++]!)
  }
  const count = Math.min(limit, items.length)
  await Promise.all(Array.from({ length: count }, worker))
}

function notifyFingerprintSummary(
  results: { accountName: string, reply: FingerprintReply }[],
  requestedModel: string,
) {
  if (results.length === 0)
    return
  if (results.length === 1) {
    const { accountName, reply } = results[0]!
    if (reply.verdict === 'degraded')
      ZNotification.warning({ message: `${accountName}：已降智（${reply.prediction ?? 'gpt-5.6-luna'}）` })
    else if (reply.verdict === 'normal')
      ZNotification.success({ message: `${accountName}：未降智（${reply.prediction ?? requestedModel}）` })
    else if (reply.verdict === 'inconclusive')
      ZNotification.warning({ message: `${accountName}：样本不足，建议改用 3 轮复核` })
    else
      ZNotification.error({ message: `${accountName}：${reply.error ?? '请求失败'}` })
    return
  }

  let degraded = 0
  let normal = 0
  let inconclusive = 0
  let failed = 0
  for (const { reply } of results) {
    if (reply.verdict === 'degraded')
      degraded += 1
    else if (reply.verdict === 'normal')
      normal += 1
    else if (reply.verdict === 'inconclusive')
      inconclusive += 1
    else
      failed += 1
  }
  const parts = [
    degraded > 0 && `${degraded} 个已降智`,
    normal > 0 && `${normal} 个未降智`,
    inconclusive > 0 && `${inconclusive} 个样本不足`,
    failed > 0 && `${failed} 个失败`,
  ].filter(Boolean)
  const message = `测完 ${results.length} 个账号：${parts.join('，')}`
  if (degraded > 0 || failed > 0 || inconclusive > 0)
    ZNotification.warning({ message })
  else
    ZNotification.success({ message })
}

export function useProbe() {
  const keys = shallowRef<ClientKey[]>([])
  const accounts = shallowRef<Account[]>([])
  const groups = shallowRef<AccountGroup[]>([])
  const models = shallowRef<string[]>([])
  const loading = ref(true)
  const modelsLoading = ref(false)
  const loadError = ref('')

  const clientKeyId = ref<string>(AUTO_CLIENT_KEY)
  const model = ref('')
  const fingerprintRounds = ref(DEFAULT_FINGERPRINT_ROUNDS)
  const concurrency = ref(DEFAULT_CONCURRENCY)

  const customAccountIds = ref<string[]>([])
  const reasoningEffort = ref(DEFAULT_REASONING_EFFORT)
  const prompt = ref(DEFAULT_PROMPT)
  const repeat = ref(1)
  const customRows = ref<CustomProbeRow[]>([])

  const fingerprintTasks = ref<Record<string, FingerprintTask>>({})
  const running = ref(false)
  const stopping = ref(false)
  const finishedCount = ref(0)
  const totalCount = ref(0)

  const enabledGroupIds = computed(() => new Set(
    groups.value.filter(group => group.enabled).map(group => group.id),
  ))
  const groupMap = computed(() => new Map(groups.value.map(group => [group.id, group])))
  const accountMap = computed(() => new Map(accounts.value.map(account => [account.id, account])))
  const hasUsableKey = computed(() => keys.value.some(key => key.enabled))

  const keyOptions = computed<SelectOption<string>[]>(() => {
    const summarizeGroups = (key: ClientKey) => {
      if (key.groupIds.length === 0)
        return '全部账号'
      return key.groupIds.map((id) => {
        const group = groupMap.value.get(id)
        if (!group)
          return id
        return group.enabled
          ? group.name
          : `${group.name}（已禁用）`
      }).join('、')
    }
    return [
      {
        value: AUTO_CLIENT_KEY,
        label: '自动匹配可用 Key',
        disabled: !hasUsableKey.value,
      },
      ...keys.value.map(key => ({
        label: key.name,
        value: key.id,
        description: summarizeGroups(key),
        disabled: !key.enabled,
      })),
    ]
  })

  const primaryModelKeyId = computed(() => {
    if (clientKeyId.value !== AUTO_CLIENT_KEY)
      return clientKeyId.value
    return keys.value.find(key => key.enabled)?.id ?? ''
  })

  const canRunFingerprint = computed(() =>
    !loading.value && !running.value && hasUsableKey.value && Boolean(model.value),
  )

  const canRunCustom = computed(() => Boolean(
    !loading.value
    && !running.value
    && hasUsableKey.value
    && model.value
    && customAccountIds.value.length > 0
    && prompt.value.trim(),
  ))

  function resolveKeyForAccount(accountId: string): string | null {
    if (clientKeyId.value !== AUTO_CLIENT_KEY)
      return keys.value.find(key => key.id === clientKeyId.value && key.enabled)?.id ?? null
    const account = accountMap.value.get(accountId)
    if (!account)
      return keys.value.find(key => key.enabled)?.id ?? null
    return keys.value.find(key => keyCoversAccount(key, account, enabledGroupIds.value))?.id ?? null
  }

  function uncoveredCountFor(targetIds: string[]): number {
    if (targetIds.length === 0 || !hasUsableKey.value)
      return 0
    if (clientKeyId.value === AUTO_CLIENT_KEY) {
      return targetIds.filter((id) => {
        const account = accountMap.value.get(id)
        return account !== undefined && resolveKeyForAccount(id) === null
      }).length
    }
    const currentKey = keys.value.find(key => key.id === clientKeyId.value)
    if (!currentKey)
      return 0
    return targetIds.filter((id) => {
      const account = accountMap.value.get(id)
      return account !== undefined && !keyCoversAccount(currentKey, account, enabledGroupIds.value)
    }).length
  }

  function uncoveredWarningFor(targetIds: string[]): string {
    const count = uncoveredCountFor(targetIds)
    if (count === 0)
      return ''
    if (clientKeyId.value === AUTO_CLIENT_KEY)
      return `有 ${count} 个目标账号缺少覆盖其分组的可用 Key`
    return `当前 Key 绑了分组，目标账号里有 ${count} 个不在它的可用分组内`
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
      if (
        clientKeyId.value !== AUTO_CLIENT_KEY
        && !keys.value.some(key => key.id === clientKeyId.value && key.enabled)
      ) {
        clientKeyId.value = AUTO_CLIENT_KEY
      }
      const enabledIds = new Set(options.accounts.filter(account => account.enabled).map(account => account.id))
      customAccountIds.value = customAccountIds.value.filter(id => enabledIds.has(id))
    }
    catch (error) {
      loadError.value = errorText(error)
    }
    finally {
      loading.value = false
    }
  }

  watch(primaryModelKeyId, async (id) => {
    models.value = []
    if (!id)
      return
    modelsLoading.value = true
    try {
      const list = await listModels(id)
      if (id !== primaryModelKeyId.value)
        return
      models.value = list
      if (!list.includes(model.value))
        model.value = PREFERRED_MODELS.find(preferred => list.includes(preferred)) ?? list[0] ?? ''
    }
    catch (error) {
      if (id === primaryModelKeyId.value)
        loadError.value = errorText(error)
    }
    finally {
      if (id === primaryModelKeyId.value)
        modelsLoading.value = false
    }
  })

  async function runFingerprints(targetAccountIds: string[]) {
    if (!canRunFingerprint.value)
      return
    const uniqueIds = Array.from(new Set(targetAccountIds)).filter((id) => {
      const account = accountMap.value.get(id)
      return account !== undefined && account.enabled && account.provider === 'openai'
    })
    if (uniqueIds.length === 0)
      return

    const selectedModel = model.value
    const selectedRounds = fingerprintRounds.value
    const now = Date.now()
    const previousStates = new Map<string, FingerprintTask | undefined>()
    for (const id of uniqueIds) {
      previousStates.set(id, fingerprintTasks.value[id])
      fingerprintTasks.value[id] = {
        status: 'queued',
        rounds: selectedRounds,
        reply: fingerprintTasks.value[id]?.reply ?? null,
        updatedAtMs: now,
      }
    }

    running.value = true
    stopping.value = false
    finishedCount.value = 0
    totalCount.value = uniqueIds.length

    const completed: { accountName: string, reply: FingerprintReply }[] = []
    try {
      await runPool(uniqueIds, concurrency.value, () => stopping.value, async (accountId) => {
        const accountName = accountMap.value.get(accountId)?.name ?? accountId
        const task = fingerprintTasks.value[accountId]
        if (task)
          task.status = 'running'

        const keyId = resolveKeyForAccount(accountId)
        let reply: FingerprintReply
        if (!keyId) {
          reply = failedFingerprintReply(accountId, selectedRounds, '没有覆盖该账号分组的可用 Key')
        }
        else {
          try {
            reply = await runFingerprint({
              clientKeyId: keyId,
              accountId,
              model: selectedModel,
              rounds: selectedRounds,
            })
          }
          catch (error) {
            reply = failedFingerprintReply(accountId, selectedRounds, errorText(error))
          }
        }

        fingerprintTasks.value[accountId] = {
          status: 'done',
          rounds: selectedRounds,
          reply,
          updatedAtMs: Date.now(),
        }
        completed.push({ accountName, reply })
        finishedCount.value += 1
      })
    }
    finally {
      // 被停止而未开始的账号恢复之前状态，避免停留在「排队中」
      for (const id of uniqueIds) {
        if (fingerprintTasks.value[id]?.status === 'queued') {
          const prev = previousStates.get(id)
          if (prev)
            fingerprintTasks.value[id] = prev
          else
            delete fingerprintTasks.value[id]
        }
      }
      running.value = false
      stopping.value = false
      notifyFingerprintSummary(completed, selectedModel)
    }
  }

  async function runCustomProbes(targetAccountIds?: string[]) {
    const sourceIds = targetAccountIds ?? customAccountIds.value
    const uniqueIds = Array.from(new Set(sourceIds)).filter(id => accountMap.value.get(id)?.enabled)
    if (running.value || loading.value || !hasUsableKey.value || !model.value || uniqueIds.length === 0 || !prompt.value.trim())
      return

    const selectedModel = model.value
    const selectedEffort = reasoningEffort.value
    const selectedPrompt = prompt.value
    const selectedRepeat = repeat.value

    customRows.value = uniqueIds.flatMap(accountId => Array.from({ length: selectedRepeat }, (_, index) => ({
      id: `${accountId}#${index + 1}`,
      accountId,
      accountName: accountMap.value.get(accountId)?.name ?? accountId,
      requestNumber: index + 1,
      started: false,
      reply: null,
    })))

    running.value = true
    stopping.value = false
    finishedCount.value = 0
    totalCount.value = customRows.value.length

    let okCount = 0
    let failCount = 0
    try {
      await runPool(customRows.value, concurrency.value, () => stopping.value, async (row) => {
        row.started = true
        const keyId = resolveKeyForAccount(row.accountId)
        if (!keyId) {
          row.reply = failedProbeReply(row.accountId, '没有覆盖该账号分组的可用 Key')
          failCount += 1
        }
        else {
          try {
            row.reply = await runProbe({
              clientKeyId: keyId,
              accountId: row.accountId,
              model: selectedModel,
              reasoningEffort: selectedEffort,
              prompt: selectedPrompt,
            })
            if (row.reply.error === null)
              okCount += 1
            else
              failCount += 1
          }
          catch (error) {
            row.reply = failedProbeReply(row.accountId, errorText(error))
            failCount += 1
          }
        }
        finishedCount.value += 1
      })
    }
    finally {
      running.value = false
      stopping.value = false
      if (okCount + failCount > 0) {
        if (failCount === 0)
          ZNotification.success({ message: `发题完成：成功 ${okCount} 次` })
        else if (okCount === 0)
          ZNotification.error({ message: `发题失败：共 ${failCount} 次` })
        else
          ZNotification.warning({ message: `发题完成：成功 ${okCount} 次，失败 ${failCount} 次` })
      }
    }
  }

  function stop() {
    stopping.value = true
  }

  onMounted(loadOptions)

  return {
    keyOptions,
    accounts,
    groups,
    models,
    loading,
    modelsLoading,
    loadError,
    clientKeyId,
    model,
    fingerprintRounds,
    concurrency,
    customAccountIds,
    reasoningEffort,
    prompt,
    repeat,
    customRows,
    fingerprintTasks,
    running,
    stopping,
    finishedCount,
    totalCount,
    canRunFingerprint,
    canRunCustom,
    uncoveredWarningFor,
    runFingerprints,
    runCustomProbes,
    stop,
  }
}
