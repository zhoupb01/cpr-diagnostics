<script setup lang="ts">
import type { AccountGroup, ClientKey, ProbeMode } from '@/api/accountTypes'
import { ZButton, ZInputNumber, ZSegmented, ZSelect, ZTextarea } from '@codex-proxy/ui'
import { CircleAlert } from '@lucide/vue'
import { computed } from 'vue'
import {
  FINGERPRINT_ROUND_OPTIONS,
  MAX_CONCURRENCY,
  MAX_REPEAT,
  PROBE_MODES,
  REASONING_EFFORTS,
} from '@/constants'

const props = defineProps<{
  keys: ClientKey[]
  groups: AccountGroup[]
  usableIds: string[]
  uncoveredCount: number
  models: string[]
  loading: boolean
  modelsLoading: boolean
  running: boolean
  stopping: boolean
  canRun: boolean
  finished: number
  total: number
  error: string
}>()

const emit = defineEmits<{
  run: []
  stop: []
}>()

const mode = defineModel<ProbeMode>('mode', { required: true })
const clientKeyId = defineModel<string>('clientKeyId', { required: true })
const model = defineModel<string>('model', { required: true })
const accountIds = defineModel<string[]>('accountIds', { required: true })
const reasoningEffort = defineModel<string>('reasoningEffort', { required: true })
const prompt = defineModel<string>('prompt', { required: true })
const fingerprintRounds = defineModel<number>('fingerprintRounds', { required: true })
const repeat = defineModel<number>('repeat', { required: true })
const concurrency = defineModel<number>('concurrency', { required: true })

const groupMap = computed(() => new Map(props.groups.map(group => [group.id, group])))

function keyGroupSummary(key: ClientKey) {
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

const keyOptions = computed(() => props.keys.map(key => ({
  label: key.name,
  value: key.id,
  description: keyGroupSummary(key),
  disabled: !key.enabled,
})))
const effortOptions = REASONING_EFFORTS.map(effort => ({ label: effort, value: effort }))
const modelOptions = computed(() => props.models.map(id => ({ label: id, value: id })))
const editingDisabled = computed(() => props.loading || props.running)

const allSelected = computed(() =>
  props.usableIds.length > 0 && props.usableIds.every(id => accountIds.value.includes(id)),
)

const runLabel = computed(() => {
  if (!accountIds.value.length)
    return '先勾账号'
  return mode.value === 'fingerprint'
    ? '开始测降智'
    : '开始测试'
})

function selectAll() {
  accountIds.value = [...props.usableIds]
}

function clearSelection() {
  accountIds.value = []
}
</script>

<template>
  <div class="grid gap-3">
    <div class="flex items-center justify-between gap-2">
      <h2 class="m-0 text-z-lg font-emphasis text-z-text-heading">
        测试台
      </h2>
      <div class="flex items-center gap-2 text-z-sm text-z-text-secondary">
        已选 {{ accountIds.length }} 个号
        <ZButton
          v-if="!allSelected"
          variant="link"
          size="small"
          class="px-0!"
          :disabled="editingDisabled || usableIds.length === 0"
          @click="selectAll"
        >
          全选
        </ZButton>
        <ZButton
          v-if="accountIds.length > 0"
          variant="link"
          size="small"
          class="px-0!"
          :disabled="editingDisabled"
          @click="clearSelection"
        >
          清空
        </ZButton>
      </div>
    </div>

    <ZSegmented
      v-model="mode"
      :options="PROBE_MODES"
      :disabled="editingDisabled"
      class="w-full"
      aria-label="测试方式"
    />

    <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <span>客户端 Key</span>
      <ZSelect
        v-model="clientKeyId"
        :options="keyOptions"
        :disabled="editingDisabled || keyOptions.length === 0"
        placeholder="暂无可用 Key"
        empty-text="暂无可用 Key"
        aria-label="客户端 Key"
      />
    </div>

    <div
      class="grid gap-3"
      :class="mode === 'custom' ? 'grid-cols-[minmax(0,1fr)_7rem]' : 'grid-cols-1'"
    >
      <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>模型</span>
        <ZSelect
          v-model="model"
          :options="modelOptions"
          :disabled="editingDisabled || modelsLoading || modelOptions.length === 0"
          :placeholder="modelsLoading ? '正在读取模型' : '暂无可用模型'"
          empty-text="暂无可用模型"
          filterable
          aria-label="模型"
        />
      </div>
      <div v-if="mode === 'custom'" class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>思考等级</span>
        <ZSelect
          v-model="reasoningEffort"
          :options="effortOptions"
          :disabled="editingDisabled"
          aria-label="思考等级"
        />
      </div>
    </div>

    <div class="grid grid-cols-2 gap-3">
      <div v-if="mode === 'fingerprint'" class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>采样轮数</span>
        <ZSelect
          v-model="fingerprintRounds"
          :options="FINGERPRINT_ROUND_OPTIONS"
          :disabled="editingDisabled"
          aria-label="采样轮数"
        />
      </div>
      <div v-else class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>每个账号测几次</span>
        <ZInputNumber
          v-model="repeat"
          :min="1"
          :max="MAX_REPEAT"
          :precision="0"
          :disabled="editingDisabled"
          class="w-full"
          aria-label="每个账号测几次"
        />
      </div>
      <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
        <span>同时测几个</span>
        <ZInputNumber
          v-model="concurrency"
          :min="1"
          :max="MAX_CONCURRENCY"
          :precision="0"
          :disabled="editingDisabled"
          class="w-full"
          aria-label="同时测几个"
        />
      </div>
    </div>

    <div v-if="mode === 'custom'" class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
      <span>题目</span>
      <ZTextarea
        v-model="prompt"
        :rows="6"
        :disabled="editingDisabled"
        aria-label="题目"
      />
    </div>

    <p
      v-if="uncoveredCount > 0 && clientKeyId"
      class="m-0 flex items-start gap-2 text-z-xs text-z-warning-text"
      role="status"
    >
      <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      当前 Key 绑了分组，已选账号里有 {{ uncoveredCount }} 个不在它的可用分组内
    </p>

    <ZButton
      v-if="!running"
      type="primary"
      class="w-full"
      :disabled="loading || !canRun"
      @click="emit('run')"
    >
      {{ runLabel }}
    </ZButton>
    <ZButton v-else class="w-full" :loading="stopping" :disabled="stopping" @click="emit('stop')">
      {{ stopping ? '等进行中的请求结束' : `停止（${finished} / ${total} 测完）` }}
    </ZButton>
    <p v-if="error" class="m-0 flex items-start gap-2 text-z-sm text-z-error-text" role="alert">
      <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      {{ error }}
    </p>
  </div>
</template>
