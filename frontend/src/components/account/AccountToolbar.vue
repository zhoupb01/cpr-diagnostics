<script setup lang="ts">
import type { SelectOption } from '@codex-proxy/ui'
import type { StatusFilter } from '@/composables/useAccounts'
import { ZButton, ZIconButton, ZInput, ZInputNumber, ZSelect } from '@codex-proxy/ui'
import { CircleAlert, RefreshCw, Search, SlidersHorizontal } from '@lucide/vue'
import { computed, ref } from 'vue'
import { CACHE_PERIOD_OPTIONS, FINGERPRINT_ROUND_OPTIONS, MAX_CONCURRENCY } from '@/constants'
import SideDrawer from './SideDrawer.vue'

const props = defineProps<{
  statusOptions: SelectOption<StatusFilter>[]
  groupOptions: SelectOption<string>[]
  keyOptions: SelectOption<string>[]
  models: string[]
  modelsLoading: boolean
  selectedCount: number
  selectedOpenAiCount: number
  attentionCount: number
  running: boolean
  stopping: boolean
  finished: number
  total: number
  canRunFingerprint: boolean
  refreshing: boolean
  uncoveredWarning: string
}>()

const emit = defineEmits<{
  clearSelection: []
  testSelected: []
  probeSelected: []
  testAttention: []
  openCustomProbe: []
  stop: []
  refresh: []
}>()

const search = defineModel<string>('search', { required: true })
const statusFilter = defineModel<StatusFilter>('statusFilter', { required: true })
const groupFilter = defineModel<string>('groupFilter', { required: true })
const period = defineModel<string>('period', { required: true })
const clientKeyId = defineModel<string>('clientKeyId', { required: true })
const model = defineModel<string>('model', { required: true })
const fingerprintRounds = defineModel<number>('fingerprintRounds', { required: true })
const concurrency = defineModel<number>('concurrency', { required: true })

const settingsOpen = ref(false)

const modelOptions = computed(() => props.models.map(id => ({ label: id, value: id })))
const configLabel = computed(() => `${model.value || '模型'} · ${fingerprintRounds.value}轮`)
</script>

<template>
  <div class="flex flex-wrap items-center gap-2.5">
    <div class="flex min-w-0 flex-wrap items-center gap-2">
      <ZInput
        v-model="search"
        clearable
        placeholder="搜索账号或邮箱"
        aria-label="搜索账号或邮箱"
        class="w-48 sm:w-56"
      >
        <template #prefix>
          <Search class="size-4 text-z-text-tertiary" aria-hidden="true" />
        </template>
      </ZInput>

      <ZSelect
        v-model="statusFilter"
        :options="statusOptions"
        aria-label="按状态筛选"
        class="w-36"
      />

      <ZSelect
        v-model="groupFilter"
        :options="groupOptions"
        aria-label="按分组筛选"
        class="w-40"
      />

      <ZSelect
        v-model="period"
        :options="CACHE_PERIOD_OPTIONS"
        aria-label="缓存统计周期"
        class="w-34"
      />
    </div>

    <div class="ml-auto flex flex-wrap items-center gap-2">
      <template v-if="running">
        <ZButton
          type="danger"
          variant="plain"
          :loading="stopping"
          :disabled="stopping"
          @click="emit('stop')"
        >
          {{ stopping ? '等待在途结束…' : `停止测试（${finished}/${total}）` }}
        </ZButton>
      </template>

      <template v-else-if="selectedCount > 0">
        <span class="text-z-xs text-z-text-secondary tabular-nums">已选 {{ selectedCount }} 个</span>
        <ZButton variant="text" size="small" @click="emit('clearSelection')">
          清空
        </ZButton>
        <ZButton
          type="primary"
          :disabled="!canRunFingerprint || selectedOpenAiCount === 0"
          @click="emit('testSelected')"
        >
          测指纹 ({{ selectedOpenAiCount }})
        </ZButton>
        <ZButton @click="emit('probeSelected')">
          批量发题 ({{ selectedCount }})
        </ZButton>
      </template>

      <template v-else>
        <ZButton
          v-if="attentionCount > 0"
          type="primary"
          :disabled="!canRunFingerprint"
          @click="emit('testAttention')"
        >
          一键测异常 ({{ attentionCount }})
        </ZButton>
        <ZButton @click="emit('openCustomProbe')">
          自定义发题
        </ZButton>
      </template>

      <ZButton
        :disabled="running"
        aria-label="测试参数设置"
        @click="settingsOpen = true"
      >
        <template #icon>
          <SlidersHorizontal class="size-3.5" aria-hidden="true" />
        </template>
        {{ configLabel }}
      </ZButton>

      <ZIconButton
        aria-label="刷新数据"
        :loading="refreshing"
        @click="emit('refresh')"
      >
        <template #loading>
          <RefreshCw class="size-4 animate-spin motion-reduce:animate-none" aria-hidden="true" />
        </template>
        <RefreshCw class="size-4" aria-hidden="true" />
      </ZIconButton>
    </div>

    <SideDrawer v-model="settingsOpen" title="测试参数" width="26rem">
      <div class="grid gap-4">
        <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
          <span>客户端 Key</span>
          <ZSelect
            v-model="clientKeyId"
            :options="keyOptions"
            :disabled="running || keyOptions.length === 0"
            placeholder="暂无可用 Key"
            empty-text="暂无可用 Key"
            aria-label="客户端 Key"
          />
        </div>

        <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
          <span>测试模型</span>
          <ZSelect
            v-model="model"
            :options="modelOptions"
            :disabled="running || modelsLoading || modelOptions.length === 0"
            :placeholder="modelsLoading ? '正在读取模型' : '暂无可用模型'"
            empty-text="暂无可用模型"
            filterable
            aria-label="测试模型"
          />
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
            <span>指纹采样轮数</span>
            <ZSelect
              v-model="fingerprintRounds"
              :options="FINGERPRINT_ROUND_OPTIONS"
              :disabled="running"
              aria-label="指纹采样轮数"
            />
          </div>

          <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
            <span>并发数</span>
            <ZInputNumber
              v-model="concurrency"
              :min="1"
              :max="MAX_CONCURRENCY"
              :precision="0"
              :disabled="running"
              class="w-full"
              aria-label="并发数"
            />
          </div>
        </div>

        <p
          v-if="uncoveredWarning"
          class="m-0 flex items-start gap-2 text-z-xs text-z-warning-text"
          role="status"
        >
          <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          {{ uncoveredWarning }}
        </p>
      </div>
    </SideDrawer>
  </div>
</template>
