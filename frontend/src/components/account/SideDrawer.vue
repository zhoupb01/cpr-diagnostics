<script setup lang="ts">
import { useModalFocus, ZIconButton, ZScrollbar } from '@codex-proxy/ui'
import { X } from '@lucide/vue'
import { nextTick, onBeforeUnmount, shallowRef, useId, useTemplateRef, watch } from 'vue'

withDefaults(defineProps<{
  title?: string
  width?: string
}>(), {
  title: '',
  width: '34rem',
})

const open = defineModel<boolean>({ required: true })

const rendered = shallowRef(false)
const panel = useTemplateRef<HTMLElement>('panel')
const titleId = useId()

const {
  rememberFocus,
  focusInitial,
  handleKeydown,
  restoreFocus,
} = useModalFocus(panel, {
  isOpen: () => open.value,
  onEscape: () => {
    close()
  },
})

function close() {
  if (open.value)
    open.value = false
}

function handleWindowKeydown(event: KeyboardEvent) {
  if (event.defaultPrevented || !open.value || event.key !== 'Escape')
    return
  event.preventDefault()
  event.stopPropagation()
  close()
}

function handleAfterLeave() {
  if (!open.value && rendered.value) {
    rendered.value = false
    restoreFocus()
  }
}

watch(open, async (visible) => {
  if (visible) {
    window.addEventListener('keydown', handleWindowKeydown)
    if (!rendered.value)
      rememberFocus()
    rendered.value = true
    await nextTick()
    focusInitial()
  }
  else {
    window.removeEventListener('keydown', handleWindowKeydown)
  }
}, { immediate: true })

onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleWindowKeydown)
})
</script>

<template>
  <Teleport to="body">
    <Transition name="z-drawer" persisted @after-leave="handleAfterLeave">
      <div
        v-if="rendered"
        v-show="open"
        :inert="!open"
        class="fixed inset-0 z-40 flex justify-end overflow-hidden"
        role="presentation"
        @keydown="handleKeydown"
      >
        <button
          type="button"
          tabindex="-1"
          aria-label="关闭抽屉"
          class="z-drawer-mask absolute inset-0 cursor-default border-0 bg-z-bg-mask p-0"
          @click="close"
        />
        <aside
          ref="panel"
          role="dialog"
          aria-modal="true"
          :aria-labelledby="titleId"
          tabindex="-1"
          class="z-drawer-panel relative z-1 flex h-full w-full max-w-full min-w-0 flex-col overflow-hidden border-l border-z-border-secondary bg-z-bg-container shadow-z outline-none"
          :style="{ width, backgroundColor: 'var(--z-color-bg-container, #ffffff)' }"
        >
          <header class="flex shrink-0 items-start justify-between gap-3 border-b border-z-border-secondary px-5 py-4">
            <div class="min-w-0 flex-1">
              <slot name="header" :title-id="titleId" :close="close">
                <h2 :id="titleId" class="m-0 truncate text-lg leading-6 font-heavy text-z-text">
                  {{ title }}
                </h2>
              </slot>
            </div>
            <ZIconButton size="small" aria-label="关闭" class="shrink-0" @click="close">
              <X :size="16" aria-hidden="true" />
            </ZIconButton>
          </header>

          <div class="min-h-0 flex-1 overflow-hidden">
            <ZScrollbar class="h-full">
              <div class="p-5">
                <slot />
              </div>
            </ZScrollbar>
          </div>
        </aside>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.z-drawer-enter-active,
.z-drawer-leave-active {
  transition: opacity 0.2s cubic-bezier(0.2, 0, 0, 1);
}

.z-drawer-enter-active .z-drawer-panel,
.z-drawer-leave-active .z-drawer-panel {
  transition: transform 0.22s cubic-bezier(0.2, 0, 0, 1);
}

.z-drawer-enter-from,
.z-drawer-leave-to {
  opacity: 0;
}

.z-drawer-enter-from .z-drawer-panel,
.z-drawer-leave-to .z-drawer-panel {
  transform: translateX(100%);
}

@media (prefers-reduced-motion: reduce) {
  .z-drawer-enter-active,
  .z-drawer-leave-active,
  .z-drawer-enter-active .z-drawer-panel,
  .z-drawer-leave-active .z-drawer-panel {
    transition: none;
  }
}
</style>
