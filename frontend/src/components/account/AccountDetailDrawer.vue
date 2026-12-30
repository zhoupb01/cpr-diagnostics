<script setup lang="ts">
import type { AccountRow } from '@/composables/useAccounts'
import type { FingerprintTask } from '@/composables/useProbe'
import { ZButton, ZTag } from '@codex-proxy/ui'
import { computed } from 'vue'
import { LOW_CACHE_HIT_RATE } from '@/constants'
import { formatClock, formatCompactCount, formatPercent, formatSeconds } from '@/utils/accountFormat'
import FingerprintDetail from './FingerprintDetail.vue'
import SideDrawer from './SideDrawer.vue'

const props = defineProps<{
  account: AccountRow | null
  task: FingerprintTask | null
  period: string
  cacheError: string
  running: boolean
  canRunFingerprint: boolean
}>()

const emit = defineEmits<{
  testFingerprint: [accountId: string]
  openCustomProbe: [accountId: string]
}>()

const open = defineModel<boolean>({ required: true })

const periodLabel = computed(() => props.period === '7'
  ? '最近 7 天'
  : '最近 24 小时')

const sampling = computed(() => props.task?.status === 'running')
const queued = computed(() => props.task?.status === 'queued')

const statusTag = computed<{ label: string, type: 'default' | 'info' | 'success' | 'warning' | 'danger' } | null>(() => {
  if (!props.account)
    return null
  if (sampling.value)
    return { label: '采样中', type: 'info' }
  if (queued.value)
    return { label: '排队中', type: 'default' }
  if (!props.account.monitored)
    return null
  switch (props.account.statusKind) {
    case 'degraded':
      return { label: '已降智', type: 'danger' }
    case 'abnormal':
      return { label: 'top_p 异常', type: 'danger' }
    case 'suspect':
      return { label: '疑似降智', type: 'warning' }
    case 'ok':
      return { label: '正常', type: 'success' }
    default:
      return { label: '待测', type: 'default' }
  }
})

const verdictTags = {
  degraded: { label: '已降智', type: 'danger' },
  normal: { label: '未降智', type: 'success' },
  inconclusive: { label: '样本不足', type: 'warning' },
  failed: { label: '请求失败', type: 'danger' },
} as const

const topPWarning = computed(() =>
  props.account?.statusKind === 'abnormal' || props.account?.statusKind === 'suspect',
)

const fingerprintSummary = computed(() => {
  const reply = props.task?.reply
  if (reply) {
    return {
      model: reply.prediction ?? (reply.verdict === 'failed'
        ? '测试失败'
        : '无法归因'),
      degraded: reply.verdict === 'degraded' || reply.verdict === 'failed',
      meta: [
        reply.probability !== null
          ? `置信度 ${formatPercent(reply.probability)}`
          : `${reply.validRounds}/${reply.requestedRounds} 轮有效`,
        `共 ${formatSeconds(reply.totalMs)}`,
        reply.topP !== null && `top_p ${reply.topP}`,
      ].filter(Boolean).join(' · '),
      verdict: verdictTags[reply.verdict],
    }
  }
  const health = props.account?.health
  if (health?.fingerprintModel) {
    return {
      model: health.fingerprintModel,
      degraded: Boolean(health.fingerprintDegraded),
      meta: `识别于 ${formatClock(health.fingerprintAtMs)}`,
      verdict: health.fingerprintDegraded
        ? verdictTags.degraded
        : verdictTags.normal,
    }
  }
  return null
})
</script>

<template>
  <SideDrawer v-model="open" width="34rem">
    <template #header="{ titleId }">
      <div v-if="account" class="grid gap-1.5">
        <div class="flex flex-wrap items-center gap-2">
          <h2 :id="titleId" class="m-0 truncate text-lg leading-6 font-heavy text-z-text">
            {{ account.name }}
          </h2>
          <ZTag v-if="statusTag" :type="statusTag.type" size="small">
            {{ statusTag.label }}
          </ZTag>
          <ZTag v-if="!account.enabled" size="small">
            已停用
          </ZTag>
          <ZTag v-if="!account.monitored" size="small">
            {{ account.provider }}
          </ZTag>
        </div>
        <div class="flex flex-wrap items-center gap-x-2.5 gap-y-1 text-z-xs text-z-text-secondary">
          <span
            v-for="group in account.groups"
            :key="group.id"
            class="inline-flex items-center gap-1"
          >
            <span
              class="size-2 shrink-0 rounded-full"
              :style="{ backgroundColor: group.color }"
              aria-hidden="true"
            />
            <span>{{ group.enabled ? group.name : `${group.name}（已禁用）` }}</span>
          </span>
          <span v-if="account.groups.length === 0">未分组</span>
          <span v-if="account.email" class="truncate">{{ account.email }}</span>
          <span class="tabular-nums">最后使用 {{ formatClock(account.lastUsedMs) }}</span>
        </div>
      </div>
    </template>

    <div v-if="account" class="grid gap-5">
      <div v-if="account.enabled" class="flex flex-wrap items-center gap-2">
        <ZButton
          v-if="account.monitored"
          type="primary"
          size="small"
          :loading="sampling"
          :disabled="!canRunFingerprint || queued"
          @click="emit('testFingerprint', account.id)"
        >
          {{ queued ? '排队中' : '测指纹' }}
        </ZButton>
        <ZButton
          size="small"
          :disabled="running"
          @click="emit('openCustomProbe', account.id)"
        >
          去发题
        </ZButton>
      </div>

      <section v-if="account.monitored" class="grid gap-3">
        <div class="flex items-center justify-between gap-2">
          <h3 class="m-0 text-z font-emphasis text-z-text-heading">
            指纹真身
          </h3>
          <ZTag v-if="fingerprintSummary" :type="fingerprintSummary.verdict.type" size="small">
            {{ fingerprintSummary.verdict.label }}
          </ZTag>
        </div>

        <div
          v-if="fingerprintSummary"
          class="grid gap-1 rounded-z border border-z-border-secondary bg-z-fill-quaternary px-3.5 py-3"
        >
          <div
            class="font-mono text-z-lg font-emphasis"
            :class="fingerprintSummary.degraded ? 'text-z-error-text' : 'text-z-text'"
          >
            {{ fingerprintSummary.model }}
          </div>
          <div class="text-z-xs text-z-text-secondary tabular-nums">
            {{ fingerprintSummary.meta }}
          </div>
        </div>
        <p v-else class="m-0 text-z-sm text-z-text-secondary">
          尚未进行指纹采样
        </p>

        <FingerprintDetail v-if="task?.reply" :reply="task.reply" />
      </section>

      <section v-if="account.monitored" class="grid gap-2.5 border-t border-z-border-secondary pt-4">
        <h3 class="m-0 text-z font-emphasis text-z-text-heading">
          被动 top_p 监听
        </h3>
        <dl
          v-if="account.health && account.health.lastCheckedMs > 0"
          class="m-0 grid grid-cols-2 gap-2.5 rounded-z border border-z-border-secondary bg-z-fill-quaternary p-3.5 text-z-xs [&_dd]:m-0 [&_dd]:font-mono [&_dd]:text-z-sm [&_dd]:tabular-nums [&_dt]:text-z-text-secondary"
        >
          <div class="grid gap-0.5">
            <dt>最近 top_p</dt>
            <dd :class="topPWarning ? 'font-emphasis text-z-error-text' : 'text-z-text'">
              {{ account.health.lastTopP ?? '—' }}
            </dd>
          </div>
          <div class="grid gap-0.5">
            <dt>连续异常</dt>
            <dd :class="account.health.abnormalStreak > 0 ? 'font-emphasis text-z-error-text' : 'text-z-text'">
              {{ account.health.abnormalStreak }} 次
            </dd>
          </div>
          <div class="grid gap-0.5">
            <dt>监听模型</dt>
            <dd class="truncate text-z-text">
              {{ account.health.lastModel || '—' }}
            </dd>
          </div>
          <div class="grid gap-0.5">
            <dt>最近检查</dt>
            <dd class="text-z-text">
              {{ formatClock(account.health.lastCheckedMs) }}
            </dd>
          </div>
          <div class="grid gap-0.5">
            <dt>上次正常</dt>
            <dd class="text-z-text">
              {{ formatClock(account.health.lastNormalMs) }}
            </dd>
          </div>
          <div class="grid gap-0.5">
            <dt>首次异常</dt>
            <dd class="text-z-text">
              {{ formatClock(account.health.abnormalSinceMs) }}
            </dd>
          </div>
        </dl>
        <p v-else class="m-0 text-z-sm text-z-text-secondary">
          暂无被动监听记录
        </p>
      </section>

      <section class="grid gap-3 border-t border-z-border-secondary pt-4">
        <div class="flex items-center justify-between gap-2">
          <h3 class="m-0 text-z font-emphasis text-z-text-heading">
            缓存命中率
          </h3>
          <span class="text-z-xs text-z-text-secondary">{{ periodLabel }}</span>
        </div>

        <template v-if="account.cache && account.cache.hitRate !== null">
          <div class="flex flex-wrap items-baseline gap-3 rounded-z border border-z-border-secondary bg-z-fill-quaternary px-3.5 py-3">
            <span
              class="font-mono text-2xl font-emphasis tabular-nums"
              :class="account.lowCache ? 'text-z-error-text' : 'text-z-text'"
            >
              {{ formatPercent(account.cache.hitRate) }}
            </span>
            <span class="text-z-xs text-z-text-secondary tabular-nums">
              {{ account.cache.requests.toLocaleString('en-US') }} 次请求 · 输入 {{ formatCompactCount(account.cache.inputTokens) }}
            </span>
          </div>

          <ul class="m-0 grid list-none gap-2 p-0 text-z-xs">
            <li
              v-for="item in account.cache.models"
              :key="item.model"
              class="grid gap-1"
            >
              <div class="flex items-center justify-between gap-2">
                <span class="min-w-0 truncate font-mono text-z-text">{{ item.model }}</span>
                <span class="shrink-0 text-z-text-secondary tabular-nums">
                  {{ item.requests.toLocaleString('en-US') }} 次 · {{ formatCompactCount(item.inputTokens) }} ·
                  <span class="font-emphasis text-z-text">{{ formatPercent(item.hitRate) }}</span>
                </span>
              </div>
              <span class="block h-1.5 overflow-hidden rounded-full bg-z-fill-secondary" aria-hidden="true">
                <span
                  class="block h-full rounded-full"
                  :class="item.hitRate < LOW_CACHE_HIT_RATE ? 'bg-z-error' : 'bg-z-primary'"
                  :style="{ width: formatPercent(item.hitRate) }"
                />
              </span>
            </li>
          </ul>
        </template>
        <p v-else-if="!account.cache" class="m-0 text-z-sm text-z-text-secondary">
          {{ cacheError ? '缓存命中率读取失败' : '正在读取缓存命中率…' }}
        </p>
        <p v-else class="m-0 text-z-sm text-z-text-secondary">
          {{ account.cache.requests === 0 ? '该周期内无请求记录' : `仅 ${account.cache.requests} 次请求（不足 20 次不计入命中率）` }}
        </p>
      </section>
    </div>
  </SideDrawer>
</template>
