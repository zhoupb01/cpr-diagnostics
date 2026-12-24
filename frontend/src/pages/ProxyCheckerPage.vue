<script setup lang="ts">
import ProxyInputPanel from '@/components/proxy/ProxyInputPanel.vue'
import ProxyResultTable from '@/components/proxy/ProxyResultTable.vue'
import { useProxyChecker } from '@/composables/useProxyChecker'

const checker = useProxyChecker()
</script>

<template>
  <ProxyInputPanel
    v-model="checker.rawInput.value"
    v-model:scheme="checker.scheme.value"
    :valid-count="checker.parsed.value.items.length"
    :invalid-count="checker.parsed.value.invalidCount"
    :running="checker.running.value"
    :done-count="checker.stats.value.done"
    :total-count="checker.stats.value.total"
    @start="checker.startCheck"
    @stop="checker.stopCheck"
    @clear="checker.clearAll"
  />

  <ProxyResultTable
    v-if="checker.rows.value.length > 0"
    v-model:filter="checker.filter.value"
    :rows="checker.filteredRows.value"
    :stats="checker.stats.value"
    :running="checker.running.value"
    @recheck="checker.recheckRow"
    @copy-single="checker.copySingleRow"
    @copy-batch="checker.copyRows"
  />
</template>
