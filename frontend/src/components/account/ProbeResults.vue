<script setup lang="ts">
import type { FingerprintReply, ProbeReply } from '@/api/accountTypes'
import type { ProbeRow } from '@/composables/useProbe'
import { ZTag } from '@codex-proxy/ui'
import { ChevronDown } from '@lucide/vue'
import { ref } from 'vue'
import FingerprintDetail from './FingerprintDetail.vue'
import ProbeDetail from './ProbeDetail.vue'

const props = defineProps<{
  rows: ProbeRow[]
  running: boolean
}>()

const expanded = ref(new Set<string>())

const verdictTags = {
  degraded: { label: '已降智', type: 'danger' },
  normal: { label: '未降智', type: 'success' },
  inconclusive: { label: '样本不足', type: 'warning' },
  failed: { label: '请求失败', type: 'danger' },
} as const

function toggle(id: string) {
  const next = new Set(expanded.value)
  if (!next.delete(id))
    next.add(id)
  expanded.value = next
}

function seconds(ms: number) {
  return `${(ms / 1000).toFixed(1)} 秒`
}

function probeTiming(reply: ProbeReply) {
  return [
    reply.firstTokenMs !== null && `首字 ${seconds(reply.firstTokenMs)}`,
    `共 ${seconds(reply.totalMs)}`,
    reply.topP !== null && `top_p ${reply.topP}`,
  ].filter(Boolean).join(' · ')
}

function fingerprintTiming(reply: FingerprintReply) {
  return [
    `${reply.validRounds}/${reply.requestedRounds} 轮有效`,
    `共 ${seconds(reply.totalMs)}`,
    reply.topP !== null && `top_p ${reply.topP}`,
  ].filter(Boolean).join(' · ')
}

function waiting(row: ProbeRow) {
  if (row.started) {
    return row.mode === 'fingerprint'
      ? '正在采样…'
      : '正在答…'
  }
  return props.running
    ? '等待'
    : '没测'
}

// 答案多半在最后一行
function probePreview(reply: ProbeReply) {
  if (reply.error !== null)
    return `失败：${reply.error}`
  return reply.output.trim().split('\n').at(-1)!.replaceAll('*', '') || '没有回答'
}

function fingerprintPreview(reply: FingerprintReply) {
  if (reply.verdict === 'failed')
    return `失败：${reply.error ?? '请求失败'}`
  if (!reply.prediction)
    return '有效数字不足，无法归因'
  if (reply.probability !== null)
    return `识别为 ${reply.prediction}（${(reply.probability * 100).toFixed(1)}%）`
  return `识别为 ${reply.prediction}（${reply.validRounds}/${reply.requestedRounds} 轮排第 1）`
}

function fingerprintHighlight(reply: FingerprintReply) {
  if (reply.verdict === 'degraded' || reply.verdict === 'failed')
    return 'text-z-error-text'
  return 'text-z-link hover:text-z-link-hover'
}
</script>

<template>
  <section v-if="rows.length" class="grid min-w-0 gap-1 border-t border-z-border-secondary pt-3">
    <h3 class="m-0 text-z font-emphasis text-z-text-heading">
      结果
    </h3>
    <ul class="m-0 min-w-0 list-none divide-y divide-z-border-secondary p-0 text-z-sm">
      <li v-for="row in rows" :key="row.id" class="grid min-w-0 gap-2 py-2.5">
        <div class="flex items-center justify-between gap-2">
          <span class="min-w-0 truncate font-emphasis text-z-text">
            {{ row.accountName }}<span v-if="row.mode === 'custom' && (row.requestNumber > 1 || rows.some(other => other.accountId === row.accountId && other.requestNumber > 1))" class="ml-1.5 font-normal text-z-text-secondary">第 {{ row.requestNumber }} 次</span>
          </span>
          <ZTag
            v-if="row.fingerprint"
            :type="verdictTags[row.fingerprint.verdict].type"
            size="small"
            class="shrink-0"
          >
            {{ verdictTags[row.fingerprint.verdict].label }}
          </ZTag>
          <ZTag
            v-else-if="row.reply?.topPSignal"
            :type="row.reply.topPSignal === 'abnormal' ? 'danger' : 'success'"
            size="small"
            class="shrink-0"
          >
            top_p {{ row.reply.topP }}
          </ZTag>
        </div>

        <template v-if="row.fingerprint">
          <button
            type="button"
            class="flex min-w-0 cursor-pointer items-center gap-1 border-0 bg-transparent p-0 text-left text-z-sm"
            :class="fingerprintHighlight(row.fingerprint)"
            :aria-expanded="expanded.has(row.id)"
            @click="toggle(row.id)"
          >
            <ChevronDown class="size-3.5 shrink-0 transition-transform" :class="expanded.has(row.id) ? '' : '-rotate-90'" aria-hidden="true" />
            <span class="truncate">{{ fingerprintPreview(row.fingerprint) }}</span>
          </button>
          <span class="text-z-xs text-z-text-secondary">{{ fingerprintTiming(row.fingerprint) }}</span>
          <FingerprintDetail v-if="expanded.has(row.id)" :reply="row.fingerprint" />
        </template>

        <template v-else-if="row.reply">
          <button
            type="button"
            class="flex min-w-0 cursor-pointer items-center gap-1 border-0 bg-transparent p-0 text-left text-z-sm"
            :class="row.reply.error === null ? 'text-z-link hover:text-z-link-hover' : 'text-z-error-text'"
            :aria-expanded="expanded.has(row.id)"
            @click="toggle(row.id)"
          >
            <ChevronDown class="size-3.5 shrink-0 transition-transform" :class="expanded.has(row.id) ? '' : '-rotate-90'" aria-hidden="true" />
            <span class="truncate">{{ probePreview(row.reply) }}</span>
          </button>
          <span class="text-z-xs text-z-text-secondary">{{ probeTiming(row.reply) }}</span>
          <ProbeDetail v-if="expanded.has(row.id)" :reply="row.reply" />
        </template>

        <span v-else class="text-z-xs text-z-text-secondary">{{ waiting(row) }}</span>
      </li>
    </ul>
  </section>
</template>
