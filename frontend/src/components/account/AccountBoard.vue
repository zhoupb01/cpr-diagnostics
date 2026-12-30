<script setup lang="ts">
import type { SelectOption } from '@codex-proxy/ui'
import type { AccountGroupSection, AccountCard as Card } from '@/composables/useAccounts'
import { ZButton, ZSegmented, ZSelect, ZTag } from '@codex-proxy/ui'
import { ChevronDown, ChevronRight, CircleAlert } from '@lucide/vue'
import { computed, ref } from 'vue'
import { CACHE_PERIODS } from '@/constants'
import AccountCard from './AccountCard.vue'

const props = defineProps<{
  sections: AccountGroupSection[]
  disabledCards: Card[]
  groupOptions: SelectOption<string>[]
  noMarkerData: boolean
  loading: boolean
  selectable: boolean
  healthError: string
  cacheError: string
}>()

const period = defineModel<string>('period', { required: true })
const groupFilter = defineModel<string>('groupFilter', { required: true })
const accountIds = defineModel<string[]>('accountIds', { required: true })

const showDisabled = ref(false)
const collapsedKeys = ref<string[]>([])

const errors = computed(() => [
  props.healthError && `健康标记没读到：${props.healthError}`,
  props.cacheError && `缓存命中率没读到：${props.cacheError}`,
].filter(Boolean))

function collapsed(key: string) {
  return collapsedKeys.value.includes(key)
}

function toggleCollapse(key: string) {
  collapsedKeys.value = collapsed(key)
    ? collapsedKeys.value.filter(item => item !== key)
    : [...collapsedKeys.value, key]
}

function select(id: string, selected: boolean) {
  accountIds.value = selected
    ? (accountIds.value.includes(id)
        ? accountIds.value
        : [...accountIds.value, id])
    : accountIds.value.filter(item => item !== id)
}

function allIncluded(ids: string[]) {
  return ids.length > 0 && ids.every(id => accountIds.value.includes(id))
}

function toggleIds(ids: string[]) {
  if (allIncluded(ids)) {
    const remove = new Set(ids)
    accountIds.value = accountIds.value.filter(id => !remove.has(id))
  }
  else {
    accountIds.value = Array.from(new Set([
      ...accountIds.value,
      ...ids,
    ]))
  }
}
</script>

<template>
  <div class="flex min-w-0 flex-col gap-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <ZSelect
        v-model="groupFilter"
        :options="groupOptions"
        class="w-52 max-w-full"
        aria-label="按分组筛选"
      />
      <ZSegmented v-model="period" :options="CACHE_PERIODS" aria-label="缓存命中率看多久" />
    </div>

    <p
      v-for="error in errors"
      :key="error"
      class="m-0 flex items-start gap-2 text-z-sm text-z-error-text"
      role="alert"
    >
      <CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      {{ error }}
    </p>
    <p v-if="noMarkerData && !healthError && !loading" class="m-0 text-z-sm text-z-text-secondary">
      还没收到标记。如果一直这样，检查插件设置里的「请求开始」「每次尝试」「上游 WebSocket 事件」「请求完成与用量」有没有都打开。
    </p>
    <p v-if="sections.length === 0 && disabledCards.length === 0 && !loading" class="m-0 text-z-sm text-z-text-secondary">
      当前筛选下没有账号
    </p>

    <section v-for="section in sections" :key="section.key" class="grid gap-2.5">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h2 class="m-0 min-w-0 text-z-lg font-emphasis text-z-text-heading">
          <button
            type="button"
            class="flex max-w-full cursor-pointer items-center gap-2 border-0 bg-transparent p-0 text-left font-[inherit] text-inherit"
            :aria-expanded="!collapsed(section.key)"
            @click="toggleCollapse(section.key)"
          >
            <ChevronRight v-if="collapsed(section.key)" class="size-4 shrink-0 text-z-text-secondary" aria-hidden="true" />
            <ChevronDown v-else class="size-4 shrink-0 text-z-text-secondary" aria-hidden="true" />
            <span
              v-if="section.color"
              class="size-3.5 shrink-0 rounded-sm"
              :style="{ backgroundColor: section.color }"
              aria-hidden="true"
            />
            <span
              v-else
              class="size-3.5 shrink-0 rounded-sm border border-dashed border-z-border"
              aria-hidden="true"
            />
            <span class="truncate">{{ section.title }}</span>
            <span class="shrink-0 text-z-sm font-normal text-z-text-secondary">{{ section.cards.length }} 个</span>
            <ZTag v-if="!section.groupEnabled" size="small" class="shrink-0 font-normal">
              已禁用
            </ZTag>
            <ZTag v-if="section.attentionIds.length > 0" type="danger" size="small" class="shrink-0 font-normal">
              先看 {{ section.attentionIds.length }} 个
            </ZTag>
          </button>
        </h2>
        <div class="flex shrink-0 items-center gap-3">
          <ZButton
            v-if="section.attentionIds.length > 0"
            variant="link"
            size="small"
            class="px-0!"
            :disabled="!selectable"
            @click="toggleIds(section.attentionIds)"
          >
            {{ allIncluded(section.attentionIds) ? '取消异常' : '选异常' }}
          </ZButton>
          <ZButton
            variant="link"
            size="small"
            class="px-0!"
            :disabled="!selectable"
            @click="toggleIds(section.allIds)"
          >
            {{ allIncluded(section.allIds) ? '取消本组' : '全选本组' }}
          </ZButton>
        </div>
      </div>
      <div v-if="!collapsed(section.key)" class="grid grid-cols-[repeat(auto-fill,minmax(15.5rem,1fr))] gap-3">
        <AccountCard
          v-for="card in section.cards"
          :key="`${section.key}:${card.id}`"
          :card="card"
          :selectable="selectable"
          :cache-failed="cacheError !== ''"
          :selected="accountIds.includes(card.id)"
          @update:selected="select(card.id, $event)"
        />
      </div>
    </section>

    <section v-if="showDisabled && disabledCards.length > 0" class="grid gap-2.5">
      <h2 class="m-0 text-z-lg font-emphasis text-z-text-heading">
        已停用
      </h2>
      <div class="grid grid-cols-[repeat(auto-fill,minmax(15.5rem,1fr))] gap-3">
        <AccountCard
          v-for="card in disabledCards"
          :key="card.id"
          :card="card"
          :selectable="selectable"
          :cache-failed="cacheError !== ''"
          :selected="accountIds.includes(card.id)"
          @update:selected="select(card.id, $event)"
        />
      </div>
    </section>

    <ZButton
      v-if="disabledCards.length"
      variant="link"
      class="self-start px-0!"
      :aria-expanded="showDisabled"
      @click="showDisabled = !showDisabled"
    >
      {{ showDisabled ? '收起已停用的账号' : `还有 ${disabledCards.length} 个已停用的账号，点开看` }}
    </ZButton>
  </div>
</template>
