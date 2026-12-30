<script setup lang="ts">
import { ZCard } from '@codex-proxy/ui'
import { computed, watch } from 'vue'
import AccountBoard from '@/components/account/AccountBoard.vue'
import ProbeForm from '@/components/account/ProbeForm.vue'
import ProbeResults from '@/components/account/ProbeResults.vue'
import { useAccounts } from '@/composables/useAccounts'
import { useProbe } from '@/composables/useProbe'

const probe = useProbe()
const accounts = useAccounts(probe.accounts, probe.groups)
const finished = computed(() => probe.rows.value.filter(row => row.reply || row.fingerprint).length)

watch(probe.running, (running) => {
  if (!running)
    void accounts.refresh()
})
</script>

<template>
  <div class="flex flex-wrap items-start gap-5">
    <AccountBoard
      v-model:period="accounts.period.value"
      v-model:group-filter="accounts.groupFilter.value"
      v-model:account-ids="probe.accountIds.value"
      class="flex-[999_1_34rem]"
      :sections="accounts.sections.value"
      :disabled-cards="accounts.disabledCards.value"
      :group-options="accounts.groupOptions.value"
      :no-health-data="accounts.noHealthData.value"
      :loading="accounts.loading.value"
      :selectable="!probe.running.value"
      :health-error="accounts.healthError.value"
      :cache-error="accounts.cacheError.value"
    />
    <ZCard as="aside" padding="compact" class="min-w-0 flex-[1_1_21rem]" aria-label="测试台">
      <div class="grid gap-4">
        <ProbeForm
          v-model:mode="probe.mode.value"
          v-model:client-key-id="probe.clientKeyId.value"
          v-model:model="probe.model.value"
          v-model:account-ids="probe.accountIds.value"
          v-model:reasoning-effort="probe.reasoningEffort.value"
          v-model:prompt="probe.prompt.value"
          v-model:fingerprint-rounds="probe.fingerprintRounds.value"
          v-model:repeat="probe.repeat.value"
          v-model:concurrency="probe.concurrency.value"
          :keys="probe.keys.value"
          :groups="probe.groups.value"
          :usable-ids="accounts.filteredUsableIds.value"
          :uncovered-count="probe.uncoveredCount.value"
          :models="probe.models.value"
          :loading="probe.loading.value"
          :models-loading="probe.modelsLoading.value"
          :running="probe.running.value"
          :stopping="probe.stopping.value"
          :can-run="probe.canRun.value"
          :finished="finished"
          :total="probe.rows.value.length"
          :error="probe.loadError.value"
          @run="probe.run"
          @stop="probe.stop"
        />
        <ProbeResults :rows="probe.rows.value" :running="probe.running.value" />
      </div>
    </ZCard>
  </div>
</template>
