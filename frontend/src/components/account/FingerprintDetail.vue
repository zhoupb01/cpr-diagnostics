<script setup lang="ts">
import type { FingerprintCandidate, FingerprintReply, FingerprintSample } from '@/api/accountTypes'
import { ZButton, ZTag } from '@codex-proxy/ui'
import { Check, ChevronDown, Copy } from '@lucide/vue'
import { onBeforeUnmount, ref } from 'vue'
import { extractProbeMeta } from '@/composables/useProbe'

const props = defineProps<{
  reply: FingerprintReply
}>()

const expandedRounds = ref(new Set<number>())
const copiedRound = ref<number | null>(null)
let copiedTimer: number | undefined

onBeforeUnmount(() => window.clearTimeout(copiedTimer))

function toggleRound(round: number) {
  const next = new Set(expandedRounds.value)
  if (!next.delete(round))
    next.add(round)
  expandedRounds.value = next
}

function barWidth(candidate: FingerprintCandidate) {
  if (candidate.probability !== null)
    return `${Math.max(2, candidate.probability * 100).toFixed(1)}%`
  const max = props.reply.candidates[0]?.score ?? 1
  const min = props.reply.candidates.at(-1)?.score ?? 0
  if (max === min)
    return '100%'
  return `${Math.max(12, ((candidate.score - min) / (max - min)) * 100).toFixed(1)}%`
}

function candidateLabel(candidate: FingerprintCandidate) {
  if (candidate.probability !== null)
    return `${(candidate.probability * 100).toFixed(1)}%`
  return candidate.score.toFixed(2)
}

function seconds(ms: number) {
  return `${(ms / 1000).toFixed(1)} 秒`
}

function sampleSummary(sample: FingerprintSample) {
  const parts = [
    `${sample.parsedCount}/${sample.expectedCount} 个数字`,
    sample.firstTokenMs !== null && `首字 ${seconds(sample.firstTokenMs)}`,
    `共 ${seconds(sample.totalMs)}`,
  ].filter(Boolean)
  return parts.join(' · ')
}

function formatRaw(raw: Record<string, unknown>) {
  return JSON.stringify(raw, null, 2)
}

async function copyRaw(round: number, raw: Record<string, unknown>) {
  await navigator.clipboard.writeText(formatRaw(raw))
  copiedRound.value = round
  window.clearTimeout(copiedTimer)
  copiedTimer = window.setTimeout(() => {
    copiedRound.value = null
  }, 1500)
}
</script>

<template>
  <div class="grid min-w-0 gap-3 text-z-xs">
    <p v-if="reply.error" class="m-0 whitespace-pre-wrap text-z-error-text">
      {{ reply.error }}
    </p>

    <div v-if="reply.candidates.length" class="grid gap-1.5">
      <div class="font-emphasis text-z-text-secondary">
        候选模型
      </div>
      <ul class="m-0 grid list-none gap-1.5 p-0">
        <li
          v-for="candidate in reply.candidates"
          :key="candidate.model"
          class="grid grid-cols-[minmax(0,7.5rem)_minmax(0,1fr)_3.25rem] items-center gap-2"
        >
          <span
            class="truncate"
            :class="candidate.model === 'gpt-5.6-luna' ? 'font-emphasis text-z-error-text' : 'text-z-text'"
          >
            {{ candidate.model }}
          </span>
          <span class="h-1.5 overflow-hidden rounded-full bg-z-fill-secondary" aria-hidden="true">
            <span
              class="block h-full rounded-full"
              :class="candidate.model === 'gpt-5.6-luna' ? 'bg-z-error' : 'bg-z-primary'"
              :style="{ width: barWidth(candidate) }"
            />
          </span>
          <span class="text-right text-z-text tabular-nums">{{ candidateLabel(candidate) }}</span>
        </li>
      </ul>
    </div>

    <div v-if="reply.samples.length" class="grid gap-2">
      <div class="font-emphasis text-z-text-secondary">
        采样明细
      </div>
      <div
        v-for="sample in reply.samples"
        :key="sample.round"
        class="grid gap-1.5 rounded-z border border-z-border-secondary bg-z-fill-quaternary p-2.5"
      >
        <div class="flex items-center justify-between gap-2">
          <span class="font-emphasis text-z-text">第 {{ sample.round }} 轮</span>
          <ZTag :type="sample.accepted ? 'success' : 'danger'" size="small">
            {{ sample.accepted ? '有效' : '无效' }}
          </ZTag>
        </div>
        <div class="text-z-text-secondary">
          {{ sampleSummary(sample) }}
        </div>
        <div
          v-if="sample.rawResponse"
          class="flex flex-wrap items-center gap-1"
        >
          <ZTag v-if="extractProbeMeta(sample.rawResponse).outputTokens !== null" size="small">
            输出 {{ extractProbeMeta(sample.rawResponse).outputTokens?.toLocaleString('en-US') }}
          </ZTag>
          <ZTag v-if="extractProbeMeta(sample.rawResponse).reasoningTokens !== null" size="small">
            思考 {{ extractProbeMeta(sample.rawResponse).reasoningTokens?.toLocaleString('en-US') }}
          </ZTag>
          <ZTag v-if="extractProbeMeta(sample.rawResponse).errorCode" type="danger" size="small">
            错误码 {{ extractProbeMeta(sample.rawResponse).errorCode }}
          </ZTag>
          <ZTag v-if="extractProbeMeta(sample.rawResponse).retryAfter" type="warning" size="small">
            retry-after {{ extractProbeMeta(sample.rawResponse).retryAfter }}s
          </ZTag>
        </div>
        <p v-if="sample.error" class="m-0 whitespace-pre-wrap text-z-error-text">
          {{ sample.error }}
        </p>
        <div v-if="sample.rawResponse" class="flex items-center justify-between gap-2 pt-0.5">
          <button
            type="button"
            class="flex cursor-pointer items-center gap-1 border-0 bg-transparent p-0 text-z-xs font-emphasis text-z-text-secondary hover:text-z-text"
            :aria-expanded="expandedRounds.has(sample.round)"
            @click="toggleRound(sample.round)"
          >
            <ChevronDown
              class="size-3.5 transition-transform"
              :class="expandedRounds.has(sample.round) ? '' : '-rotate-90'"
              aria-hidden="true"
            />
            原始响应 JSON
          </button>
          <ZButton
            variant="link"
            size="small"
            @click="copyRaw(sample.round, sample.rawResponse)"
          >
            <span class="inline-flex items-center gap-1">
              <Check v-if="copiedRound === sample.round" class="size-3.5" aria-hidden="true" />
              <Copy v-else class="size-3.5" aria-hidden="true" />
              {{ copiedRound === sample.round ? '已复制' : '复制' }}
            </span>
          </ZButton>
        </div>
        <pre
          v-if="sample.rawResponse && expandedRounds.has(sample.round)"
          class="m-0 max-h-64 overflow-auto border-t border-z-border-secondary pt-2 font-mono text-z-xs leading-5 whitespace-pre text-z-text"
        >{{ formatRaw(sample.rawResponse) }}</pre>
      </div>
    </div>
  </div>
</template>
