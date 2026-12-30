<script setup lang="ts">
import type { SelectOption } from '@codex-proxy/ui'
import type { ProbeReply } from '@/api/accountTypes'
import type { AccountRow } from '@/composables/useAccounts'
import type { CustomProbeRow } from '@/composables/useProbe'
import { ZButton, ZInputNumber, ZSelect, ZTag, ZTextarea } from '@codex-proxy/ui'
import { ChevronDown, CircleAlert } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { DEFAULT_PROMPT, MAX_CONCURRENCY, MAX_REPEAT, REASONING_EFFORTS } from '@/constants'
import { formatSeconds } from '@/utils/accountFormat'
import ProbeDetail from './ProbeDetail.vue'
import SideDrawer from './SideDrawer.vue'

const props = defineProps<{
  accounts: AccountRow[]
  keyOptions: SelectOption<string>[]
  models: string[]
  modelsLoading: boolean
  running: boolean
  stopping: boolean
  canRun: boolean
  finished: number
  total: number
  uncoveredWarning: string
  rows: CustomProbeRow[]
}>()

const emit = defineEmits<{
  run: []
  stop: []
}>()

const open = defineModel<boolean>({ required: true })
const accountIds = defineModel<string[]>('accountIds', { required: true })
const clientKeyId = defineModel<string>('clientKeyId', { required: true })
const model = defineModel<string>('model', { required: true })
const reasoningEffort = defineModel<string>('reasoningEffort', { required: true })
const prompt = defineModel<string>('prompt', { required: true })
const repeat = defineModel<number>('repeat', { required: true })
const concurrency = defineModel<number>('concurrency', { required: true })

const expanded = ref(new Set<string>())

const enabledAccounts = computed(() => props.accounts.filter(account => account.enabled))
const accountOptions = computed<SelectOption<string>[]>(() =>
  enabledAccounts.value.map(account => ({
    value: account.id,
    label: account.name,
    description: account.groups.length > 0
      ? account.groups.map(group => group.name).join('、')
      : (account.email ?? '未分组'),
  })),
)

const modelOptions = computed(() => props.models.map(id => ({ label: id, value: id })))
const effortOptions = REASONING_EFFORTS.map(effort => ({ label: effort, value: effort }))
const allSelected = computed(() =>
  enabledAccounts.value.length > 0
  && enabledAccounts.value.every(account => accountIds.value.includes(account.id)),
)
const singleRow = computed(() => props.rows.length === 1)

watch(() => props.rows, (list) => {
  if (list.length === 1)
    expanded.value = new Set([list[0]!.id])
  else
    expanded.value = new Set()
})

function toggle(id: string) {
  const next = new Set(expanded.value)
  if (!next.delete(id))
    next.add(id)
  expanded.value = next
}

function selectAll() {
  accountIds.value = enabledAccounts.value.map(account => account.id)
}

function clearSelection() {
  accountIds.value = []
}

function resetPrompt() {
  prompt.value = DEFAULT_PROMPT
}

function timingText(reply: ProbeReply) {
  return [
    reply.firstTokenMs !== null && `首字 ${formatSeconds(reply.firstTokenMs)}`,
    `共 ${formatSeconds(reply.totalMs)}`,
    reply.topP !== null && `top_p ${reply.topP}`,
  ].filter(Boolean).join(' · ')
}

function previewText(reply: ProbeReply) {
  if (reply.error !== null)
    return `失败：${reply.error}`
  return reply.output.trim().split('\n').at(-1)!.replaceAll('*', '') || '没有回答'
}

function waitingText(row: CustomProbeRow) {
  if (row.started)
    return '正在生成…'
  return props.running ? '排队中' : '未执行'
}

function hasMultipleRepeats(accountId: string) {
  return props.rows.some(other => other.accountId === accountId && other.requestNumber > 1)
}
</script>

<template>
  <SideDrawer v-model="open" title="自定义发题" width="36rem">
    <div class="grid gap-4">
      <div class="grid gap-3">
        <div class="grid min-w-0 gap-1.5">
          <div class="flex items-center justify-between gap-2 text-z-xs">
            <span class="font-emphasis text-z-text-secondary">目标账号</span>
            <div class="flex items-center gap-2.5">
              <ZButton
                v-if="!allSelected"
                variant="link"
                size="small"
                class="h-auto! px-0!"
                :disabled="running || enabledAccounts.length === 0"
                @click="selectAll"
              >
                全选启用
              </ZButton>
              <ZButton
                v-if="accountIds.length > 0"
                variant="link"
                size="small"
                class="h-auto! px-0!"
                :disabled="running"
                @click="clearSelection"
              >
                清空
              </ZButton>
            </div>
          </div>
          <ZSelect
            v-model="accountIds"
            :options="accountOptions"
            :disabled="running || accountOptions.length === 0"
            multiple
            filterable
            collapse-tags
            :max-collapse-tags="3"
            placeholder="选择要发题的账号"
            empty-text="暂无可用账号"
            aria-label="目标账号"
          />
        </div>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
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
            <span>模型</span>
            <ZSelect
              v-model="model"
              :options="modelOptions"
              :disabled="running || modelsLoading || modelOptions.length === 0"
              :placeholder="modelsLoading ? '正在读取模型' : '暂无可用模型'"
              empty-text="暂无可用模型"
              filterable
              aria-label="模型"
            />
          </div>
        </div>

        <div class="grid grid-cols-3 gap-3">
          <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
            <span>思考等级</span>
            <ZSelect
              v-model="reasoningEffort"
              :options="effortOptions"
              :disabled="running"
              aria-label="思考等级"
            />
          </div>
          <div class="grid min-w-0 gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
            <span>每号次数</span>
            <ZInputNumber
              v-model="repeat"
              :min="1"
              :max="MAX_REPEAT"
              :precision="0"
              :disabled="running"
              class="w-full"
              aria-label="每号次数"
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

        <div class="grid min-w-0 gap-1.5">
          <div class="flex items-center justify-between gap-2 text-z-xs">
            <span class="font-emphasis text-z-text-secondary">题目</span>
            <ZButton
              v-if="prompt !== DEFAULT_PROMPT"
              variant="link"
              size="small"
              class="h-auto! px-0!"
              :disabled="running"
              @click="resetPrompt"
            >
              恢复默认题
            </ZButton>
          </div>
          <ZTextarea
            v-model="prompt"
            :rows="5"
            :disabled="running"
            aria-label="题目"
          />
        </div>

        <p
          v-if="uncoveredWarning"
          class="m-0 flex items-start gap-2 text-z-xs text-z-warning-text"
          role="status"
        >
          <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          {{ uncoveredWarning }}
        </p>

        <ZButton
          v-if="!running"
          type="primary"
          class="w-full"
          :disabled="!canRun"
          @click="emit('run')"
        >
          {{ accountIds.length === 0 ? '先选择账号' : '开始发题' }}
        </ZButton>
        <ZButton
          v-else
          type="danger"
          variant="plain"
          class="w-full"
          :loading="stopping"
          :disabled="stopping"
          @click="emit('stop')"
        >
          {{ stopping ? '等待在途结束…' : `停止（${finished} / ${total} 完成）` }}
        </ZButton>
      </div>

      <section v-if="rows.length > 0" class="grid min-w-0 gap-2 border-t border-z-border-secondary pt-4">
        <h3 class="m-0 text-z font-emphasis text-z-text-heading">
          结果
        </h3>
        <ul class="m-0 grid min-w-0 list-none gap-2.5 p-0 text-z-sm">
          <li
            v-for="row in rows"
            :key="row.id"
            class="grid min-w-0 gap-2 rounded-z border border-z-border-secondary bg-z-bg-container p-3"
          >
            <div class="flex items-center justify-between gap-2">
              <span class="min-w-0 truncate font-emphasis text-z-text">
                {{ row.accountName }}<span v-if="hasMultipleRepeats(row.accountId)" class="ml-1.5 font-normal text-z-text-secondary">第 {{ row.requestNumber }} 次</span>
              </span>
              <ZTag
                v-if="row.reply?.error"
                type="danger"
                size="small"
                class="shrink-0"
              >
                失败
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

            <template v-if="row.reply">
              <button
                v-if="!singleRow"
                type="button"
                class="flex min-w-0 cursor-pointer items-center gap-1 border-0 bg-transparent p-0 text-left text-z-sm"
                :class="row.reply.error === null ? 'text-z-link hover:text-z-link-hover' : 'text-z-error-text'"
                :aria-expanded="expanded.has(row.id)"
                @click="toggle(row.id)"
              >
                <ChevronDown
                  class="size-3.5 shrink-0 transition-transform"
                  :class="expanded.has(row.id) ? '' : '-rotate-90'"
                  aria-hidden="true"
                />
                <span class="truncate">{{ previewText(row.reply) }}</span>
              </button>
              <span class="text-z-xs text-z-text-secondary tabular-nums">{{ timingText(row.reply) }}</span>
              <ProbeDetail v-if="singleRow || expanded.has(row.id)" :reply="row.reply" />
            </template>

            <span v-else class="text-z-xs text-z-text-secondary">{{ waitingText(row) }}</span>
          </li>
        </ul>
      </section>
    </div>
  </SideDrawer>
</template>
