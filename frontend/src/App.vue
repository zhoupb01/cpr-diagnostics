<script setup lang="ts">
// @env browser
import { ZConfigProvider } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { FlaskConical } from '@lucide/vue'
import { computed } from 'vue'
import AccountProbePage from './pages/AccountProbePage.vue'
import ProxyCheckerPage from './pages/ProxyCheckerPage.vue'
import { previewPages } from './preview'

const props = defineProps<{
  preview: boolean
}>()

const pageId = window.codexProxyPlugin?.page?.id
const proxyPage = pageId === 'proxy-checker'

const mainClass = computed(() => {
  if (!proxyPage && props.preview)
    return 'box-border flex h-dvh min-h-112 min-w-0 flex-col gap-3 p-4 font-sans text-z-text'
  return 'flex min-w-0 flex-col gap-4 font-sans text-z-text'
})

const mainStyle = computed(() => {
  if (proxyPage) {
    return {
      minHeight: props.preview ? '100dvh' : 'inherit',
    }
  }
  if (props.preview)
    return undefined
  return { height: 'max(26rem, var(--plugin-viewport-height, 100dvh))' }
})

function previewLink(id: string) {
  const url = new URL(window.location.href)
  url.searchParams.set('page', id)
  return url.href
}
</script>

<template>
  <ZConfigProvider :locale="zhHans">
    <main :class="mainClass" :style="mainStyle">
      <div
        v-if="preview"
        class="flex shrink-0 flex-wrap items-center gap-2 rounded-z bg-z-warning-container px-3 py-2 text-z-sm text-z-warning-on-container"
        role="note"
      >
        <FlaskConical class="size-4 shrink-0" aria-hidden="true" />
        {{ proxyPage ? '独立模拟预览' : '独立模拟预览，不调用真实账号' }}
        <nav class="ml-auto flex gap-3" aria-label="预览页面">
          <a
            v-for="page in previewPages"
            :key="page.id"
            :href="previewLink(page.id)"
            :aria-current="page.id === pageId ? 'page' : undefined"
            :class="page.id === pageId ? 'font-bold' : 'underline'"
          >
            {{ page.title }}
          </a>
        </nav>
      </div>

      <ProxyCheckerPage v-if="proxyPage" />
      <AccountProbePage v-else class="min-h-0 flex-1" />
    </main>
  </ZConfigProvider>
</template>
