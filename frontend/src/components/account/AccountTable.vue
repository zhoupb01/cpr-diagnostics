<script setup lang="ts">
import type { TableSort } from '@codex-proxy/ui'
import type { AccountRow } from '@/composables/useAccounts'
import type { FingerprintTask } from '@/composables/useProbe'
import { defineTableColumns, ZButton, ZCheckbox, ZTable, ZTag } from '@codex-proxy/ui'
import { LoaderCircle } from '@lucide/vue'
import { computed } from 'vue'
import { formatClock, formatPercent } from '@/utils/accountFormat'

const props = defineProps<{
  rows: AccountRow[]
  tasks: Record<string, FingerprintTask>
  loading: boolean
  running: boolean
  canRunFingerprint: boolean
  cacheError: string
}>()

const emit = defineEmits<{
  testRow: [accountId: string]
  probeRow: [accountId: string]
  inspectRow: [accountId: string]
}>()

const selectedIds = defineModel<string[]>('selectedIds', { required: true })
const sort = defineModel<TableSort | undefined>('sort', { required: true })

const columns = defineTableColumns<AccountRow>([
  { key: 'selection', kind: 'selection', width: 44 },
  {
    key: 'account',
    label: '账号',
    kind: 'custom',
    minWidth: 200,
  },
  {
    key: 'status',
    label: '状态',
    kind: 'custom',
    width: 104,
    sortable: true,
  },
  {
    key: 'fingerprint',
    label: '指纹真身',
    kind: 'custom',
    minWidth: 172,
  },
  {
    key: 'topP',
    label: '被动 top_p',
    kind: 'custom',
    minWidth: 128,
  },
  {
    key: 'cache',
    label: '缓存命中率',
    kind: 'custom',
    width: 120,
    sortable: true,
  },
  {
    key: 'lastUsed',
    label: '最后使用',
    kind: 'custom',
    width: 96,
    sortable: true,
  },
  {
    key: 'actions',
    label: '操作',
    kind: 'actions',
    width: 168,
  },
])

const selectableVisibleIds = computed(() =>
  props.rows.filter(row => row.enabled).map(row => row.id),
)

const selectedVisibleCount = computed(() =>
  selectableVisibleIds.value.filter(id => selectedIds.value.includes(id)).length,
)

const allVisibleSelected = computed(() =>
  selectableVisibleIds.value.length > 0
  && selectedVisibleCount.value === selectableVisibleIds.value.length,
)

const someVisibleSelected = computed(() =>
  selectedVisibleCount.value > 0 && !allVisibleSelected.value,
)

function toggleSelectAll(checked: boolean) {
  const visible = new Set(selectableVisibleIds.value)
  if (checked) {
    selectedIds.value = Array.from(new Set([
      ...selectedIds.value,
      ...selectableVisibleIds.value,
    ]))
  }
  else {
    selectedIds.value = selectedIds.value.filter(id => !visible.has(id))
  }
}

function toggleSelectRow(id: string, checked: boolean) {
  if (checked) {
    if (!selectedIds.value.includes(id))
      selectedIds.value = [...selectedIds.value, id]
  }
  else {
    selectedIds.value = selectedIds.value.filter(item => item !== id)
  }
}

function taskOf(id: string) {
  return props.tasks[id] ?? null
}

function statusBadge(row: AccountRow): { label: string, type: 'default' | 'info' | 'success' | 'warning' | 'danger', spinning?: boolean } | null {
  const task = taskOf(row.id)
  if (task?.status === 'running')
    return { label: '采样中', type: 'info', spinning: true }
  if (task?.status === 'queued')
    return { label: '排队中', type: 'default' }
  if (!row.monitored)
    return null
  switch (row.statusKind) {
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
}

function fingerprintDisplay(row: AccountRow) {
  const task = taskOf(row.id)
  const reply = task?.reply
  if (reply) {
    if (reply.verdict === 'failed') {
      return {
        primary: '测试失败',
        secondary: reply.error ?? '请求失败',
        danger: true,
        warning: false,
      }
    }
    if (!reply.prediction) {
      return {
        primary: '样本不足',
        secondary: `${reply.validRounds}/${reply.requestedRounds} 轮有效`,
        danger: false,
        warning: true,
      }
    }
    return {
      primary: reply.prediction,
      secondary: reply.probability !== null
        ? `${formatPercent(reply.probability)} · ${formatClock(task.updatedAtMs)}`
        : `${reply.validRounds}/${reply.requestedRounds} 轮 · ${formatClock(task.updatedAtMs)}`,
      danger: reply.verdict === 'degraded',
      warning: reply.verdict === 'inconclusive',
    }
  }
  if (row.health?.fingerprintModel) {
    return {
      primary: row.health.fingerprintModel,
      secondary: formatClock(row.health.fingerprintAtMs),
      danger: Boolean(row.health.fingerprintDegraded),
      warning: false,
    }
  }
  return null
}

function topPWarning(row: AccountRow) {
  return row.statusKind === 'abnormal' || row.statusKind === 'suspect'
}
</script>

<template>
  <ZTable
    class="min-h-0 flex-1 [--z-table-row-height:64px]"
    :columns="columns"
    :data="rows"
    row-key="id"
    :selected-row-keys="selectedIds"
    :sort="sort"
    :loading="loading && rows.length === 0"
    show-header-when-empty
    empty-text="当前筛选下没有账号"
    @sort-change="sort = $event"
  >
    <template #header-selection>
      <ZCheckbox
        :model-value="allVisibleSelected"
        :indeterminate="someVisibleSelected"
        :disabled="running || selectableVisibleIds.length === 0"
        aria-label="全选当前列表启用账号"
        @update:model-value="toggleSelectAll"
      />
    </template>

    <template #selection="{ row }">
      <ZCheckbox
        v-if="row.enabled"
        :model-value="selectedIds.includes(row.id)"
        :disabled="running"
        :aria-label="`选择 ${row.name}`"
        @update:model-value="toggleSelectRow(row.id, $event)"
      />
    </template>

    <template #account="{ row }">
      <div class="grid min-w-0 gap-0.5 py-1">
        <div class="flex min-w-0 items-center gap-1.5">
          <button
            type="button"
            class="min-w-0 truncate border-0 bg-transparent p-0 text-left text-z-sm font-emphasis text-z-text transition-colors hover:text-z-link"
            @click="emit('inspectRow', row.id)"
          >
            {{ row.name }}
          </button>
          <ZTag v-if="!row.enabled" size="small" class="shrink-0">
            已停用
          </ZTag>
          <ZTag v-if="!row.monitored" size="small" class="shrink-0">
            {{ row.provider }}
          </ZTag>
        </div>
        <div class="flex min-w-0 items-center gap-2 text-z-xs text-z-text-secondary">
          <span
            v-for="group in row.groups"
            :key="group.id"
            class="inline-flex shrink-0 items-center gap-1"
          >
            <span
              class="size-2 shrink-0 rounded-full"
              :style="{ backgroundColor: group.color }"
              aria-hidden="true"
            />
            <span class="max-w-24 truncate">{{ group.name }}</span>
          </span>
          <span v-if="row.groups.length === 0" class="shrink-0 text-z-text-tertiary">未分组</span>
          <span v-if="row.email" class="min-w-0 truncate text-z-text-tertiary">{{ row.email }}</span>
        </div>
      </div>
    </template>

    <template #status="{ row }">
      <ZTag
        v-if="statusBadge(row)"
        :type="statusBadge(row)!.type"
        size="small"
      >
        <span class="inline-flex items-center gap-1">
          <LoaderCircle
            v-if="statusBadge(row)!.spinning"
            class="size-3 animate-spin motion-reduce:animate-none"
            aria-hidden="true"
          />
          {{ statusBadge(row)!.label }}
        </span>
      </ZTag>
      <span v-else class="text-z-xs text-z-text-tertiary">—</span>
    </template>

    <template #fingerprint="{ row }">
      <button
        v-if="fingerprintDisplay(row)"
        type="button"
        class="grid max-w-full min-w-0 gap-0.5 border-0 bg-transparent p-0 text-left transition-opacity hover:opacity-80"
        @click="emit('inspectRow', row.id)"
      >
        <span
          class="truncate font-mono text-z-sm"
          :class="fingerprintDisplay(row)!.danger
            ? 'font-emphasis text-z-error-text'
            : fingerprintDisplay(row)!.warning
              ? 'font-emphasis text-z-warning-text'
              : 'text-z-text'"
        >
          {{ fingerprintDisplay(row)!.primary }}
        </span>
        <span class="truncate text-z-xs text-z-text-secondary tabular-nums">
          {{ fingerprintDisplay(row)!.secondary }}
        </span>
      </button>
      <span v-else class="text-z-xs text-z-text-tertiary">{{ row.monitored ? '未测' : '—' }}</span>
    </template>

    <template #topP="{ row }">
      <div v-if="row.health?.lastTopP != null" class="grid min-w-0 gap-0.5">
        <div class="flex items-center gap-1.5 font-mono text-z-sm tabular-nums">
          <span :class="topPWarning(row) ? 'font-emphasis text-z-error-text' : 'text-z-text'">
            {{ row.health.lastTopP }}
          </span>
          <span
            v-if="row.health.abnormalStreak > 0"
            class="font-sans text-z-xs"
            :class="row.health.abnormalStreak >= 3 ? 'text-z-error-text' : 'text-z-warning-text'"
          >
            连出 {{ row.health.abnormalStreak }} 次
          </span>
        </div>
        <span class="truncate text-z-xs text-z-text-secondary tabular-nums">
          {{ formatClock(row.health.lastCheckedMs) }}
        </span>
      </div>
      <span v-else class="text-z-xs text-z-text-tertiary">—</span>
    </template>

    <template #cache="{ row }">
      <button
        v-if="row.cache && row.cache.hitRate !== null"
        type="button"
        class="grid max-w-full min-w-0 gap-0.5 border-0 bg-transparent p-0 text-left transition-opacity hover:opacity-80"
        @click="emit('inspectRow', row.id)"
      >
        <span
          class="font-mono text-z-sm font-emphasis tabular-nums"
          :class="row.lowCache ? 'text-z-error-text' : 'text-z-text'"
        >
          {{ formatPercent(row.cache.hitRate) }}
        </span>
        <span class="truncate text-z-xs text-z-text-secondary tabular-nums">
          {{ row.cache.requests.toLocaleString('en-US') }} 次请求
        </span>
      </button>
      <span v-else-if="!row.cache" class="text-z-xs text-z-text-tertiary">
        {{ cacheError ? '读取失败' : '读取中…' }}
      </span>
      <span v-else class="text-z-xs text-z-text-tertiary tabular-nums">
        {{ row.cache.requests === 0 ? '无请求' : `${row.cache.requests} 次` }}
      </span>
    </template>

    <template #lastUsed="{ row }">
      <span class="font-mono text-z-xs text-z-text-secondary tabular-nums">
        {{ formatClock(row.lastUsedMs) }}
      </span>
    </template>

    <template #actions="{ row }">
      <div class="flex items-center gap-1">
        <ZButton
          type="primary"
          variant="plain"
          size="small"
          :loading="taskOf(row.id)?.status === 'running'"
          :disabled="!row.enabled || !row.monitored || !canRunFingerprint || taskOf(row.id)?.status === 'queued'"
          @click="emit('testRow', row.id)"
        >
          {{ taskOf(row.id)?.status === 'queued' ? '排队中' : '测指纹' }}
        </ZButton>
        <ZButton
          variant="text"
          size="small"
          class="px-2!"
          :disabled="!row.enabled || running"
          @click="emit('probeRow', row.id)"
        >
          发题
        </ZButton>
        <ZButton
          variant="text"
          size="small"
          class="px-2!"
          @click="emit('inspectRow', row.id)"
        >
          详情
        </ZButton>
      </div>
    </template>
  </ZTable>
</template>
