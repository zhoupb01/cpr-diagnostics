<script setup lang="ts">
import type { ProxyStats } from './ProxyForm.vue'
import type { ProxyRow } from '@/api/proxyTypes'
import type { GradeFilter } from '@/composables/useProxyChecker'
import { ZSegmented } from '@codex-proxy/ui'
import { computed } from 'vue'
import ProxyCard from './ProxyCard.vue'

const props = defineProps<{
  rows: ProxyRow[]
  stats: ProxyStats
  running: boolean
}>()

const emit = defineEmits<{
  recheck: [id: string]
  copySingle: [row: ProxyRow]
}>()

const filter = defineModel<GradeFilter>('filter', { required: true })

const filterOptions = computed(() => [
  { value: 'all', label: `全部 ${props.stats.total}` },
  { value: 'recommended', label: `推荐 ${props.stats.recommended}` },
  { value: 'usable', label: `可用 ${props.stats.usable}` },
  { value: 'caution', label: `慎用 ${props.stats.caution}` },
  { value: 'failed', label: `不可用 ${props.stats.failed}` },
])
</script>

<template>
  <div class="flex min-w-0 flex-col gap-5">
    <p v-if="stats.total === 0" class="m-0 text-z-sm text-z-text-secondary">
      在右侧粘贴代理列表后开始检测
    </p>
    <template v-else>
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h2 class="m-0 text-z-lg font-emphasis text-z-text-heading">
          {{ running ? `检测中 ${stats.done} / ${stats.total}` : `共 ${stats.total} 条` }}
        </h2>
        <ZSegmented
          v-model="filter"
          :options="filterOptions"
          class="max-sm:grid-cols-5! max-sm:[&_button]:px-1 max-sm:[&_button_span]:whitespace-normal"
          aria-label="按评级筛选"
        />
      </div>
      <p v-if="rows.length === 0" class="m-0 text-z-sm text-z-text-secondary">
        该分类下没有代理
      </p>
      <div v-else class="grid grid-cols-[repeat(auto-fill,minmax(15.5rem,1fr))] gap-3">
        <ProxyCard
          v-for="row in rows"
          :key="row.proxy.id"
          :row="row"
          :running="running"
          @recheck="emit('recheck', $event)"
          @copy-single="emit('copySingle', $event)"
        />
      </div>
    </template>
  </div>
</template>
