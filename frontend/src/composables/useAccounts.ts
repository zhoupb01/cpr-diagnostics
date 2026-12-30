import type { SelectOption, TableSort } from '@codex-proxy/ui'
import type { Ref } from 'vue'
import type { Account, AccountGroup, AccountHealth, CacheReport, HealthReport, ModelUsage } from '@/api/accountTypes'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { getCache, getHealth } from '@/api/account'
import { CACHE_PERIOD_OPTIONS, LOW_CACHE_HIT_RATE, MIN_CACHE_REQUESTS, REFRESH_MS } from '@/constants'

const ALL_GROUPS_FILTER = 'all'
const UNASSIGNED_GROUP_FILTER = 'unassigned'

export type AccountStatusKind = 'degraded' | 'abnormal' | 'suspect' | 'ok' | 'untested' | 'unmonitored'
export type StatusFilter = 'enabled' | 'attention' | 'risk' | 'ok' | 'untested' | 'disabled'

export interface AccountGroupBadge {
  id: string
  name: string
  color: string
  enabled: boolean
}

export interface ModelCacheStat {
  model: string
  requests: number
  inputTokens: number
  hitRate: number
}

export interface CacheUsage {
  requests: number
  inputTokens: number
  // 请求太少时为 null
  hitRate: number | null
  models: ModelCacheStat[]
}

export interface AccountRow extends Account {
  // 降智预警与指纹识别针对 OpenAI 账号
  monitored: boolean
  groups: AccountGroupBadge[]
  statusKind: AccountStatusKind
  lowCache: boolean
  attention: boolean
  health: AccountHealth | null
  lastUsedMs: number | null
  // 还没读到时为 null
  cache: CacheUsage | null
}

const STATUS_PRIORITY: Record<AccountStatusKind, number> = {
  degraded: 0,
  abnormal: 1,
  suspect: 2,
  untested: 4,
  ok: 5,
  unmonitored: 6,
}

function sum(models: ModelUsage[], key: 'requests' | 'inputTokens' | 'cachedInputTokens') {
  return models.reduce((total, model) => total + model[key], 0)
}

function summarize(models: ModelUsage[]): CacheUsage {
  const requests = sum(models, 'requests')
  const inputTokens = sum(models, 'inputTokens')
  return {
    requests,
    inputTokens,
    hitRate: requests < MIN_CACHE_REQUESTS || inputTokens === 0
      ? null
      : sum(models, 'cachedInputTokens') / inputTokens,
    models: models
      .filter(model => model.inputTokens > 0)
      .map(model => ({
        model: model.model,
        requests: model.requests,
        inputTokens: model.inputTokens,
        hitRate: model.cachedInputTokens / model.inputTokens,
      })),
  }
}

function resolveStatusKind(monitored: boolean, record: AccountHealth | null): AccountStatusKind {
  if (!monitored)
    return 'unmonitored'
  if (!record || (record.lastCheckedMs === 0 && record.fingerprintAtMs === null))
    return 'untested'
  return record.status
}

function patrolRank(row: AccountRow) {
  if (row.statusKind === 'degraded' || row.statusKind === 'abnormal' || row.statusKind === 'suspect')
    return STATUS_PRIORITY[row.statusKind]
  if (row.lowCache)
    return 3
  return STATUS_PRIORITY[row.statusKind]
}

function matchesGroupFilter(row: AccountRow, filter: string) {
  if (filter === ALL_GROUPS_FILTER)
    return true
  if (filter === UNASSIGNED_GROUP_FILTER)
    return row.groups.length === 0
  if (filter.startsWith('group:')) {
    const groupId = filter.slice('group:'.length)
    return row.groups.some(group => group.id === groupId)
  }
  return true
}

function matchesStatusFilter(row: AccountRow, filter: StatusFilter) {
  switch (filter) {
    case 'enabled':
      return row.enabled
    case 'attention':
      return row.enabled && row.attention
    case 'risk':
      return row.enabled && (row.statusKind === 'degraded' || row.statusKind === 'abnormal' || row.statusKind === 'suspect')
    case 'ok':
      return row.enabled && row.statusKind === 'ok' && !row.lowCache
    case 'untested':
      return row.enabled && row.statusKind === 'untested'
    case 'disabled':
      return !row.enabled
  }
}

function matchesSearch(row: AccountRow, keyword: string) {
  if (!keyword)
    return true
  const fields = [
    row.name,
    row.email ?? '',
    row.provider,
    row.health?.fingerprintModel ?? '',
    ...row.groups.map(group => group.name),
  ]
  return fields.some(field => field.toLowerCase().includes(keyword))
}

function compareNullableNumber(a: number | null, b: number | null, direction: 'asc' | 'desc') {
  if (a === null && b === null)
    return 0
  if (a === null)
    return 1
  if (b === null)
    return -1
  return direction === 'asc'
    ? a - b
    : b - a
}

function compareDefault(a: AccountRow, b: AccountRow) {
  if (a.enabled !== b.enabled) {
    return a.enabled
      ? -1
      : 1
  }
  const rankDiff = patrolRank(a) - patrolRank(b)
  if (rankDiff !== 0)
    return rankDiff
  const usedDiff = (b.lastUsedMs ?? 0) - (a.lastUsedMs ?? 0)
  if (usedDiff !== 0)
    return usedDiff
  return a.name.localeCompare(b.name)
}

function errorText(cause: unknown) {
  return cause instanceof Error
    ? cause.message
    : String(cause)
}

export function useAccounts(
  accounts: Ref<Account[]>,
  accountGroups: Ref<AccountGroup[]>,
  pausePolling?: Ref<boolean>,
) {
  const health = shallowRef<HealthReport>({ accounts: [], lastUsedMs: {} })
  const cache = shallowRef<CacheReport | null>(null)
  const period = ref(CACHE_PERIOD_OPTIONS[0]!.value)
  const search = ref('')
  const statusFilter = ref<StatusFilter>('enabled')
  const groupFilter = ref(ALL_GROUPS_FILTER)
  const sort = ref<TableSort | undefined>(undefined)
  const loading = ref(false)
  const healthError = ref('')
  const cacheError = ref('')
  let timer: number | undefined

  const allRows = computed<AccountRow[]>(() => {
    const byId = new Map(health.value.accounts.map(record => [record.accountId, record]))
    const groupOrder = new Map(accountGroups.value.map((group, index) => [
      group.id,
      { group, index },
    ]))
    return accounts.value.map((account) => {
      const record = byId.get(account.id) ?? null
      const monitored = account.provider === 'openai'
      const statusKind = resolveStatusKind(monitored, record)
      const models = cache.value?.accounts[account.id]
      const cacheUsage = models
        ? summarize(models)
        : null
      const lowCache = cacheUsage?.hitRate != null && cacheUsage.hitRate < LOW_CACHE_HIT_RATE
      const attention = lowCache || statusKind === 'degraded' || statusKind === 'abnormal' || statusKind === 'suspect'
      const fallbackUsed = record && record.lastCheckedMs > 0
        ? record.lastCheckedMs
        : record?.fingerprintAtMs ?? null
      const groups = account.groupIds
        .map(id => groupOrder.get(id))
        .filter((entry): entry is { group: AccountGroup, index: number } => entry !== undefined)
        .sort((a, b) => a.index - b.index)
        .map(({ group }) => ({
          id: group.id,
          name: group.name,
          color: group.color,
          enabled: group.enabled,
        }))

      return {
        ...account,
        monitored,
        groups,
        statusKind,
        lowCache,
        attention,
        health: record,
        lastUsedMs: health.value.lastUsedMs[account.id] ?? fallbackUsed,
        cache: cacheUsage,
      }
    })
  })

  const rowById = computed(() => new Map(allRows.value.map(row => [row.id, row])))

  const groupOptions = computed<SelectOption<string>[]>(() => {
    const enabledTotal = allRows.value.filter(row => row.enabled).length
    const options: SelectOption<string>[] = [
      { value: ALL_GROUPS_FILTER, label: `全部分组 (${enabledTotal})` },
    ]
    for (const group of accountGroups.value) {
      const members = allRows.value.filter(row => row.groups.some(item => item.id === group.id))
      if (members.length === 0)
        continue
      const enabledCount = members.filter(row => row.enabled).length
      const name = group.enabled
        ? group.name
        : `${group.name}（已禁用）`
      options.push({
        value: `group:${group.id}`,
        label: `${name} (${enabledCount})`,
      })
    }
    const unassigned = allRows.value.filter(row => row.groups.length === 0)
    if (unassigned.length > 0) {
      const enabledCount = unassigned.filter(row => row.enabled).length
      options.push({
        value: UNASSIGNED_GROUP_FILTER,
        label: `未分组 (${enabledCount})`,
      })
    }
    return options
  })

  watch(groupOptions, (options) => {
    if (!options.some(option => option.value === groupFilter.value))
      groupFilter.value = ALL_GROUPS_FILTER
  })

  const rowsInGroup = computed(() =>
    allRows.value.filter(row => matchesGroupFilter(row, groupFilter.value)),
  )

  const statusOptions = computed<SelectOption<StatusFilter>[]>(() => {
    const pool = rowsInGroup.value
    const count = (filter: StatusFilter) => pool.filter(row => matchesStatusFilter(row, filter)).length
    return [
      { value: 'enabled', label: `全部启用 (${count('enabled')})` },
      { value: 'attention', label: `需关注 (${count('attention')})` },
      { value: 'risk', label: `降智 / 异常 (${count('risk')})` },
      { value: 'ok', label: `正常 (${count('ok')})` },
      { value: 'untested', label: `待测 (${count('untested')})` },
      { value: 'disabled', label: `已停用 (${count('disabled')})` },
    ]
  })

  const rows = computed<AccountRow[]>(() => {
    const keyword = search.value.trim().toLowerCase()
    const filtered = rowsInGroup.value.filter(row =>
      matchesStatusFilter(row, statusFilter.value) && matchesSearch(row, keyword),
    )
    const activeSort = sort.value
    if (!activeSort)
      return [...filtered].sort(compareDefault)

    return [...filtered].sort((a, b) => {
      let diff = 0
      if (activeSort.key === 'status') {
        diff = activeSort.direction === 'asc'
          ? patrolRank(a) - patrolRank(b)
          : patrolRank(b) - patrolRank(a)
      }
      else if (activeSort.key === 'cache') {
        diff = compareNullableNumber(a.cache?.hitRate ?? null, b.cache?.hitRate ?? null, activeSort.direction)
      }
      else if (activeSort.key === 'lastUsed') {
        diff = compareNullableNumber(a.lastUsedMs, b.lastUsedMs, activeSort.direction)
      }
      return diff !== 0
        ? diff
        : compareDefault(a, b)
    })
  })

  const attentionOpenAiIds = computed(() =>
    rowsInGroup.value
      .filter(row => row.enabled && row.monitored && row.attention)
      .map(row => row.id),
  )

  const noHealthData = computed(() => {
    const monitored = allRows.value.filter(row => row.enabled && row.monitored)
    return monitored.length > 0 && monitored.every(row => !row.health && row.lastUsedMs === null)
  })

  async function refreshHealth() {
    try {
      health.value = await getHealth()
      healthError.value = ''
    }
    catch (cause) {
      healthError.value = errorText(cause)
    }
  }

  async function refreshCache() {
    if (accounts.value.length === 0)
      return
    const days = period.value
    try {
      const report = await getCache(accounts.value.map(account => account.id), Number(days))
      // 切换时间段后旧请求的结果作废
      if (days !== period.value)
        return
      cache.value = report
      cacheError.value = ''
    }
    catch (cause) {
      if (days === period.value)
        cacheError.value = errorText(cause)
    }
  }

  // 依次读，宿主管理桥的在途请求留给测试
  async function refresh() {
    loading.value = true
    await refreshHealth()
    await refreshCache()
    loading.value = false
  }

  watch([period, accounts], () => {
    cache.value = null
    void refreshCache()
  })

  onMounted(() => {
    void refresh()
    timer = window.setInterval(() => {
      if (!pausePolling?.value)
        void refresh()
    }, REFRESH_MS)
  })
  onBeforeUnmount(() => window.clearInterval(timer))

  return {
    rows,
    allRows,
    rowById,
    attentionOpenAiIds,
    search,
    statusFilter,
    statusOptions,
    groupFilter,
    groupOptions,
    period,
    sort,
    noHealthData,
    loading,
    healthError,
    cacheError,
    refresh,
  }
}
