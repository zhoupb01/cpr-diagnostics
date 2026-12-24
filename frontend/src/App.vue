<script setup lang="ts">
// @env browser
import { ZConfigProvider } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { FlaskConical } from '@lucide/vue'
import AccountProbePage from './pages/AccountProbePage.vue'
import ProxyCheckerPage from './pages/ProxyCheckerPage.vue'
import { previewPages } from './preview'

defineProps<{
  preview: boolean
}>()

const pageId = window.codexProxyPlugin?.page?.id
const isProxy = pageId === 'proxy-checker'

function previewLink(id: string) {
  const url = new URL(window.location.href)
  url.searchParams.set('page', id)
  return url.href
}
</script>

<template>
  <ZConfigProvider :locale="zhHans">
    <main
      class="flex min-w-0 flex-col gap-4 font-sans text-z-text"
      :style="{ minHeight: preview ? '100dvh' : 'inherit' }"
    >
      <div
        v-if="preview"
        class="flex flex-wrap items-center gap-2 rounded-z bg-z-warning-container px-3 py-2 text-z-sm text-z-warning-on-container"
        role="note"
      >
        <FlaskConical class="size-4 shrink-0" aria-hidden="true" />
        {{ isProxy ? '独立模拟预览' : '独立模拟预览，不调用真实账号' }}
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

      <ProxyCheckerPage v-if="isProxy" />
      <AccountProbePage v-else />
    </main>
  </ZConfigProvider>
</template>
