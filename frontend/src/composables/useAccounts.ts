import type { SelectOption } from '@codex-proxy/ui'
import type { Ref } from 'vue'
import type { Account, AccountGroup, AccountHealth, CacheReport, HealthReport, ModelUsage } from '@/api/accountTypes'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { getCache, getHealth } from '@/api/account'
import { CACHE_PERIODS, LOW_CACHE_HIT_RATE, MIN_CACHE_REQUESTS, REFRESH_MS } from '@/constants'

const ALL_GROUPS_FILTER = 'all'
const UNASSIGNED_GROUP_FILTER = 'unassigned'

export interface CacheUsage {
  requests: number
  // 请求太少时为 null
  hitRate: number | null
  models: { model: string, hitRate: number }[]
}

export interface AccountCard extends Account {
  // 降智预警与指纹识别针对 OpenAI 账号
  monitored: boolean
  health: AccountHealth | null
  lastUsedMs: number | null
  // 还没读到时为 null
  cache: CacheUsage | null
}

export interface AccountGroupSection {
  key: string
  title: string
  color: string | null
  groupEnabled: boolean
  cards: AccountCard[]
  allIds: string[]
  attentionIds: string[]
}

const STATUS_ORDER = {
  degraded: 0,
  abnormal: 1,
  suspect: 2,
  ok: 3,
}

function sum(models: ModelUsage[], key: 'requests' | 'inputTokens' | 'cachedInputTokens') {
  return models.reduce((total, model) => total + model[key], 0)
}

function summarize(models: ModelUsage[]): CacheUsage {
  const requests = sum(models, 'requests')
  return {
    requests,
    hitRate: requests < MIN_CACHE_REQUESTS
      ? null
      : sum(models, 'cachedInputTokens') / sum(models, 'inputTokens'),
    models: models
      .filter(model => model.inputTokens > 0)
      .map(model => ({ model: model.model, hitRate: model.cachedInputTokens / model.inputTokens })),
  }
}

export function lowCacheHitRate(card: AccountCard) {
  const rate = card.cache?.hitRate ?? null
  return rate !== null && rate < LOW_CACHE_HIT_RATE
}

function needsAttention(card: AccountCard) {
  return lowCacheHitRate(card) || (card.monitored && card.health !== null && card.health.status !== 'ok')
}

function statusRank(card: AccountCard) {
  return card.health
    ? STATUS_ORDER[card.health.status]
    : 4
}

function sortGroupCards(list: AccountCard[]) {
  const attention = list.filter(needsAttention).sort((a, b) => statusRank(a) - statusRank(b))
  const fine = list.filter(card => !needsAttention(card))
  return [
    ...attention,
    ...fine,
  ]
}

function knownAccountGroupIds(card: AccountCard, knownGroupIds: Set<string>) {
  return card.groupIds.filter(id => knownGroupIds.has(id))
}

function matchesGroupFilter(card: AccountCard, filter: string, knownGroupIds: Set<string>) {
  if (filter === ALL_GROUPS_FILTER)
    return true
  const groupIds = knownAccountGroupIds(card, knownGroupIds)
  if (filter === UNASSIGNED_GROUP_FILTER)
    return groupIds.length === 0
  if (filter.startsWith('group:'))
    return groupIds.includes(filter.slice('group:'.length))
  return true
}

function errorText(cause: unknown) {
  return cause instanceof Error
    ? cause.message
    : String(cause)
}

export function useAccounts(accounts: Ref<Account[]>, accountGroups: Ref<AccountGroup[]>) {
  const health = shallowRef<HealthReport>({ accounts: [], lastUsedMs: {} })
  const cache = shallowRef<CacheReport | null>(null)
  const period = ref(CACHE_PERIODS[0]!.value)
  const groupFilter = ref(ALL_GROUPS_FILTER)
  const loading = ref(false)
  const healthError = ref('')
  const cacheError = ref('')
  let timer: number | undefined

  const cards = computed<AccountCard[]>(() => {
    const byId = new Map(health.value.accounts.map(record => [record.accountId, record]))
    return accounts.value.map((account) => {
      const record = byId.get(account.id) ?? null
      const models = cache.value?.accounts[account.id]
      const fallbackUsed = record && record.lastCheckedMs > 0
        ? record.lastCheckedMs
        : record?.fingerprintAtMs ?? null
      return {
        ...account,
        monitored: account.provider === 'openai',
        health: record,
        lastUsedMs: health.value.lastUsedMs[account.id] ?? fallbackUsed,
        cache: models
          ? summarize(models)
          : null,
      }
    })
  })

  const knownGroupIds = computed(() => new Set(accountGroups.value.map(group => group.id)))

  const groupOptions = computed<SelectOption<string>[]>(() => {
    const known = knownGroupIds.value
    const enabledTotal = cards.value.filter(card => card.enabled).length
    const options: SelectOption<string>[] = [
      { value: ALL_GROUPS_FILTER, label: '全部分组', description: `${enabledTotal} 个` },
    ]
    for (const group of accountGroups.value) {
      const members = cards.value.filter(card => card.groupIds.includes(group.id))
      if (members.length === 0)
        continue
      const enabledCount = members.filter(card => card.enabled).length
      options.push({
        value: `group:${group.id}`,
        label: group.enabled
          ? group.name
          : `${group.name}（已禁用）`,
        description: `${enabledCount} 个`,
      })
    }
    const unassigned = cards.value.filter(card => knownAccountGroupIds(card, known).length === 0)
    if (unassigned.length > 0) {
      const enabledCount = unassigned.filter(card => card.enabled).length
      options.push({
        value: UNASSIGNED_GROUP_FILTER,
        label: '未分组',
        description: `${enabledCount} 个`,
      })
    }
    return options
  })

  watch(groupOptions, (options) => {
    if (!options.some(option => option.value === groupFilter.value))
      groupFilter.value = ALL_GROUPS_FILTER
  })

  const sections = computed<AccountGroupSection[]>(() => {
    const known = knownGroupIds.value
    const enabledCards = cards.value.filter(card => card.enabled)
    const list: AccountGroupSection[] = []
    for (const group of accountGroups.value) {
      const filterValue = `group:${group.id}`
      if (groupFilter.value !== ALL_GROUPS_FILTER && groupFilter.value !== filterValue)
        continue
      const memberCards = sortGroupCards(enabledCards.filter(card => card.groupIds.includes(group.id)))
      if (memberCards.length === 0)
        continue
      list.push({
        key: filterValue,
        title: group.name,
        color: group.color,
        groupEnabled: group.enabled,
        cards: memberCards,
        allIds: memberCards.map(card => card.id),
        attentionIds: memberCards.filter(needsAttention).map(card => card.id),
      })
    }
    if (groupFilter.value === ALL_GROUPS_FILTER || groupFilter.value === UNASSIGNED_GROUP_FILTER) {
      const unassignedCards = sortGroupCards(
        enabledCards.filter(card => knownAccountGroupIds(card, known).length === 0),
      )
      if (unassignedCards.length > 0) {
        list.push({
          key: UNASSIGNED_GROUP_FILTER,
          title: '未分组',
          color: null,
          groupEnabled: true,
          cards: unassignedCards,
          allIds: unassignedCards.map(card => card.id),
          attentionIds: unassignedCards.filter(needsAttention).map(card => card.id),
        })
      }
    }
    return list
  })

  const disabledCards = computed(() =>
    cards.value.filter(card => !card.enabled && matchesGroupFilter(card, groupFilter.value, knownGroupIds.value)),
  )

  const filteredUsableIds = computed(() =>
    cards.value
      .filter(card => card.enabled && matchesGroupFilter(card, groupFilter.value, knownGroupIds.value))
      .map(card => card.id),
  )

  const noHealthData = computed(() => {
    const monitored = cards.value.filter(card => card.enabled && card.monitored)
    return monitored.length > 0 && monitored.every(card => !card.health && card.lastUsedMs === null)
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
    timer = window.setInterval(() => void refresh(), REFRESH_MS)
  })
  onBeforeUnmount(() => window.clearInterval(timer))

  return {
    sections,
    disabledCards,
    groupFilter,
    groupOptions,
    filteredUsableIds,
    noHealthData,
    period,
    loading,
    healthError,
    cacheError,
    refresh,
  }
}
