<script setup lang="ts">
import { ZCard } from '@codex-proxy/ui'
import { CircleAlert } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import AccountDetailDrawer from '@/components/account/AccountDetailDrawer.vue'
import AccountTable from '@/components/account/AccountTable.vue'
import AccountToolbar from '@/components/account/AccountToolbar.vue'
import CustomProbeDrawer from '@/components/account/CustomProbeDrawer.vue'
import { useAccounts } from '@/composables/useAccounts'
import { useProbe } from '@/composables/useProbe'

const probe = useProbe()
const accounts = useAccounts(probe.accounts, probe.groups, probe.running)

const selectedIds = ref<string[]>([])
const detailAccountId = ref<string | null>(null)
const detailOpen = ref(false)
const customDrawerOpen = ref(false)

const errors = computed(() => [
  probe.loadError.value && `配置读取失败：${probe.loadError.value}`,
  accounts.healthError.value && `健康状态读取失败：${accounts.healthError.value}`,
  accounts.cacheError.value && `缓存命中率读取失败：${accounts.cacheError.value}`,
].filter(Boolean) as string[])

const selectedOpenAiIds = computed(() =>
  selectedIds.value.filter((id) => {
    const row = accounts.rowById.value.get(id)
    return row !== undefined && row.enabled && row.monitored
  }),
)

const activeDetailAccount = computed(() =>
  detailAccountId.value
    ? (accounts.rowById.value.get(detailAccountId.value) ?? null)
    : null,
)

const activeDetailTask = computed(() =>
  detailAccountId.value
    ? (probe.fingerprintTasks.value[detailAccountId.value] ?? null)
    : null,
)

const toolbarUncoveredWarning = computed(() => {
  const targets = selectedIds.value.length > 0
    ? selectedIds.value
    : accounts.rows.value.filter(row => row.enabled && row.monitored).map(row => row.id)
  return probe.uncoveredWarningFor(targets)
})

const customUncoveredWarning = computed(() =>
  probe.uncoveredWarningFor(probe.customAccountIds.value),
)

watch(probe.running, (running, wasRunning) => {
  if (wasRunning && !running)
    void accounts.refresh()
})

watch(accounts.allRows, (rows) => {
  const enabledIds = new Set(rows.filter(row => row.enabled).map(row => row.id))
  selectedIds.value = selectedIds.value.filter(id => enabledIds.has(id))
})

function openDetail(accountId: string) {
  detailAccountId.value = accountId
  detailOpen.value = true
}

function openCustomProbe(targetIds: string[]) {
  detailOpen.value = false
  if (targetIds.length > 0)
    probe.customAccountIds.value = [...targetIds]
  customDrawerOpen.value = true
}

function runTestSelected() {
  void probe.runFingerprints(selectedOpenAiIds.value)
}

function runTestAttention() {
  void probe.runFingerprints(accounts.attentionOpenAiIds.value)
}
</script>

<template>
  <div class="flex min-h-0 min-w-0 flex-col gap-3">
    <p
      v-for="error in errors"
      :key="error"
      class="m-0 flex shrink-0 items-start gap-2 text-z-sm text-z-error-text"
      role="alert"
    >
      <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      {{ error }}
    </p>

    <p
      v-if="accounts.noHealthData.value && !accounts.healthError.value && !accounts.loading.value"
      class="m-0 shrink-0 text-z-sm text-z-text-secondary"
    >
      还没有被动监听记录；若一直为空，请检查插件高级设置中的「每次尝试」与「请求完成与用量」是否已开启
    </p>

    <ZCard padding="compact" class="min-h-0 flex-1">
      <template #header>
        <AccountToolbar
          v-model:search="accounts.search.value"
          v-model:status-filter="accounts.statusFilter.value"
          v-model:group-filter="accounts.groupFilter.value"
          v-model:period="accounts.period.value"
          v-model:client-key-id="probe.clientKeyId.value"
          v-model:model="probe.model.value"
          v-model:fingerprint-rounds="probe.fingerprintRounds.value"
          v-model:concurrency="probe.concurrency.value"
          :status-options="accounts.statusOptions.value"
          :group-options="accounts.groupOptions.value"
          :key-options="probe.keyOptions.value"
          :models="probe.models.value"
          :models-loading="probe.modelsLoading.value"
          :selected-count="selectedIds.length"
          :selected-open-ai-count="selectedOpenAiIds.length"
          :attention-count="accounts.attentionOpenAiIds.value.length"
          :running="probe.running.value"
          :stopping="probe.stopping.value"
          :finished="probe.finishedCount.value"
          :total="probe.totalCount.value"
          :can-run-fingerprint="probe.canRunFingerprint.value"
          :refreshing="accounts.loading.value"
          :uncovered-warning="toolbarUncoveredWarning"
          @clear-selection="selectedIds = []"
          @test-selected="runTestSelected"
          @probe-selected="openCustomProbe(selectedIds)"
          @test-attention="runTestAttention"
          @open-custom-probe="openCustomProbe([])"
          @stop="probe.stop"
          @refresh="accounts.refresh"
        />
      </template>

      <template #body>
        <AccountTable
          v-model:selected-ids="selectedIds"
          v-model:sort="accounts.sort.value"
          :rows="accounts.rows.value"
          :tasks="probe.fingerprintTasks.value"
          :loading="probe.loading.value || accounts.loading.value"
          :running="probe.running.value"
          :can-run-fingerprint="probe.canRunFingerprint.value"
          :cache-error="accounts.cacheError.value"
          @test-row="probe.runFingerprints([$event])"
          @probe-row="openCustomProbe([$event])"
          @inspect-row="openDetail"
        />
      </template>
    </ZCard>

    <AccountDetailDrawer
      v-model="detailOpen"
      :account="activeDetailAccount"
      :task="activeDetailTask"
      :period="accounts.period.value"
      :cache-error="accounts.cacheError.value"
      :running="probe.running.value"
      :can-run-fingerprint="probe.canRunFingerprint.value"
      @test-fingerprint="probe.runFingerprints([$event])"
      @open-custom-probe="openCustomProbe([$event])"
    />

    <CustomProbeDrawer
      v-model="customDrawerOpen"
      v-model:account-ids="probe.customAccountIds.value"
      v-model:client-key-id="probe.clientKeyId.value"
      v-model:model="probe.model.value"
      v-model:reasoning-effort="probe.reasoningEffort.value"
      v-model:prompt="probe.prompt.value"
      v-model:repeat="probe.repeat.value"
      v-model:concurrency="probe.concurrency.value"
      :accounts="accounts.allRows.value"
      :key-options="probe.keyOptions.value"
      :models="probe.models.value"
      :models-loading="probe.modelsLoading.value"
      :running="probe.running.value"
      :stopping="probe.stopping.value"
      :can-run="probe.canRunCustom.value"
      :finished="probe.finishedCount.value"
      :total="probe.totalCount.value"
      :uncovered-warning="customUncoveredWarning"
      :rows="probe.customRows.value"
      @run="probe.runCustomProbes()"
      @stop="probe.stop"
    />
  </div>
</template>
