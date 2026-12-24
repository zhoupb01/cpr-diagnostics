<script setup lang="ts">
import type { ProxyScheme } from '@/api/proxyTypes'
import type { useProxyChecker } from '@/composables/useProxyChecker'
import { ZButton, ZSegmented, ZTextarea } from '@codex-proxy/ui'
import { computed } from 'vue'

export type ProxyStats = ReturnType<typeof useProxyChecker>['stats']['value']

const props = defineProps<{
  validCount: number
  invalidCount: number
  running: boolean
  stats: ProxyStats
}>()

const emit = defineEmits<{
  start: []
  stop: []
  clear: []
  copyBatch: [mode: 'recommended' | 'usable' | 'original']
}>()

const rawInput = defineModel<string>({ required: true })
const scheme = defineModel<ProxyScheme>('scheme', { required: true })
const usableCount = computed(() => props.stats.recommended + props.stats.usable)

const schemeOptions = [
  { label: '自动', value: 'auto' },
  { label: 'SOCKS5', value: 'socks5h' },
  { label: 'HTTP', value: 'http' },
]

const placeholder = [
  '82.22.89.109:7815:user:password',
  '92.112.94.18:7492:user:password',
].join('\n')
</script>

<template>
  <div class="grid gap-3">
    <div class="flex items-center justify-between gap-2">
      <h2 class="m-0 text-z-lg font-emphasis text-z-text-heading">
        代理列表
      </h2>
      <div class="flex items-center gap-2 text-z-sm text-z-text-secondary">
        <span v-if="validCount > 0">已识别 {{ validCount }} 条</span>
        <ZButton
          variant="link"
          size="small"
          :disabled="rawInput.length === 0 && stats.total === 0"
          @click="emit('clear')"
        >
          清空
        </ZButton>
      </div>
    </div>
    <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <span>每行一条</span>
      <ZTextarea
        v-model="rawInput"
        class="font-mono"
        :rows="7"
        :disabled="running"
        :placeholder="placeholder"
        aria-label="代理列表输入框"
      />
      <span v-if="invalidCount > 0" class="font-normal text-z-warning-text">忽略 {{ invalidCount }} 行格式有误</span>
    </div>
    <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <span>协议</span>
      <ZSegmented v-model="scheme" :options="schemeOptions" :disabled="running" aria-label="代理协议选择" />
    </div>
    <ZButton v-if="!running" type="primary" class="w-full" :disabled="validCount === 0" @click="emit('start')">
      {{ validCount ? '开始检测' : '先粘贴代理' }}
    </ZButton>
    <ZButton v-else class="w-full" @click="emit('stop')">
      停止（{{ stats.done }} / {{ stats.total }} 已测）
    </ZButton>
    <div v-if="usableCount > 0" class="grid gap-2 border-t border-z-border-secondary pt-3">
      <ZButton size="small" :disabled="stats.recommended === 0" @click="emit('copyBatch', 'recommended')">
        复制推荐（{{ stats.recommended }}）
      </ZButton>
      <ZButton size="small" @click="emit('copyBatch', 'usable')">
        复制全部可用（{{ usableCount }}）
      </ZButton>
      <ZButton variant="link" size="small" class="self-start px-0!" @click="emit('copyBatch', 'original')">
        复制原格式
      </ZButton>
    </div>
  </div>
</template>
