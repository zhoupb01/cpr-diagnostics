<script setup lang="ts">
import { ZCard } from '@codex-proxy/ui'
import ProxyBoard from '@/components/proxy/ProxyBoard.vue'
import ProxyForm from '@/components/proxy/ProxyForm.vue'
import { useProxyChecker } from '@/composables/useProxyChecker'

const checker = useProxyChecker()
</script>

<template>
  <div class="flex flex-wrap items-start gap-5">
    <ProxyBoard
      v-model:filter="checker.filter.value"
      class="flex-[999_1_34rem]"
      :rows="checker.filteredRows.value"
      :stats="checker.stats.value"
      :running="checker.running.value"
      @recheck="checker.recheckRow"
      @copy-single="checker.copySingleRow"
    />
    <ZCard as="aside" padding="compact" class="min-w-0 flex-[1_1_21rem]" aria-label="代理列表">
      <ProxyForm
        v-model="checker.rawInput.value"
        v-model:scheme="checker.scheme.value"
        :valid-count="checker.parsed.value.items.length"
        :invalid-count="checker.parsed.value.invalidCount"
        :running="checker.running.value"
        :stats="checker.stats.value"
        @start="checker.startCheck"
        @stop="checker.stopCheck"
        @clear="checker.clearAll"
        @copy-batch="checker.copyRows"
      />
    </ZCard>
  </div>
</template>
