<script setup lang="ts">
import type { ProxyScheme } from '@/api/proxyTypes'
import { ZButton, ZCard, ZSegmented, ZTag, ZTextarea } from '@codex-proxy/ui'
import { Play, Square, Trash2 } from '@lucide/vue'
import { computed } from 'vue'

const props = defineProps<{
  validCount: number
  invalidCount: number
  running: boolean
  doneCount: number
  totalCount: number
}>()

const emit = defineEmits<{
  start: []
  stop: []
  clear: []
}>()

const rawInput = defineModel<string>({ required: true })
const scheme = defineModel<ProxyScheme>('scheme', { required: true })

const schemeOptions = [
  { label: '自动', value: 'auto' },
  { label: 'SOCKS5', value: 'socks5h' },
  { label: 'HTTP', value: 'http' },
]

const placeholder = [
  '82.22.89.109:7815:user:password',
  '92.112.94.18:7492:user:password',
].join('\n')

const runLabel = computed(() =>
  props.running
    ? `检测中 ${props.doneCount}/${props.totalCount}`
    : '开始检测',
)
</script>

<template>
  <ZCard title="代理列表">
    <template #actions>
      <div class="flex flex-wrap items-center gap-2">
        <ZTag v-if="validCount > 0" type="primary" size="small">
          已识别 {{ validCount }} 条
        </ZTag>
        <ZTag v-if="invalidCount > 0" type="warning" size="small">
          忽略 {{ invalidCount }} 行
        </ZTag>
      </div>
    </template>

    <div class="flex flex-col gap-3">
      <ZTextarea
        v-model="rawInput"
        class="font-mono"
        :rows="5"
        :disabled="running"
        :placeholder="placeholder"
        aria-label="代理列表输入框"
      />

      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-2">
          <span class="text-z-sm text-z-text-secondary">协议</span>
          <ZSegmented
            v-model="scheme"
            :options="schemeOptions"
            :disabled="running"
            size="small"
            aria-label="代理协议选择"
          />
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <ZButton
            v-if="running"
            type="danger"
            variant="plain"
            size="small"
            @click="emit('stop')"
          >
            <Square class="size-3.5" aria-hidden="true" />
            停止
          </ZButton>

          <ZButton
            variant="plain"
            size="small"
            :disabled="rawInput.length === 0 && totalCount === 0"
            @click="emit('clear')"
          >
            <Trash2 class="size-3.5" aria-hidden="true" />
            清空
          </ZButton>

          <ZButton
            type="primary"
            size="small"
            :loading="running"
            :disabled="validCount === 0"
            @click="emit('start')"
          >
            <Play v-if="!running" class="size-3.5" aria-hidden="true" />
            {{ runLabel }}
          </ZButton>
        </div>
      </div>
    </div>
  </ZCard>
</template>
