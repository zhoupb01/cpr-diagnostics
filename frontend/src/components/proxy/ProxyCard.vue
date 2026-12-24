<script setup lang="ts">
import type { IpApiRecord, IpInfoRecord, ProxyCheckRecord, ProxyRow } from '@/api/proxyTypes'
import { ZButton, ZTag } from '@codex-proxy/ui'
import { computed } from 'vue'

const props = defineProps<{
  row: ProxyRow
  running: boolean
}>()

const emit = defineEmits<{
  recheck: [id: string]
  copySingle: [row: ProxyRow]
}>()

const gradeTypes = {
  recommended: 'success',
  usable: 'primary',
  caution: 'warning',
  failed: 'danger',
} as const

const result = computed(() => props.row.status === 'done'
  ? props.row.result
  : null)

const rating = computed(() => {
  const verdict = result.value?.verdict
  if (verdict)
    return { label: verdict.label, type: gradeTypes[verdict.grade] }
  if (props.row.status === 'checking')
    return { label: '检测中', type: 'info' } as const
  if (props.row.status === 'error')
    return { label: '出错', type: 'danger' } as const
  return { label: '等待中', type: 'default' } as const
})

const subtitle = computed(() => {
  const scheme = result.value?.usedScheme ?? props.row.proxy.explicitScheme
  return [
    scheme?.toUpperCase(),
    props.row.proxy.username,
  ].filter(Boolean).join(' · ')
})

const verdictNote = computed(() => {
  const verdict = result.value?.verdict
  return verdict
    ? [verdict.summary, ...verdict.tags].filter(Boolean).join(' · ')
    : ''
})

const ispLabel = computed(() => {
  const info = result.value?.ipinfo
  const api = result.value?.ipApi
  return [
    api?.countryCode ?? info?.country,
    api?.city ?? info?.city,
    api?.isp ?? info?.companyName ?? info?.org,
  ].filter(Boolean).join(' · ')
})

const success = 'text-z-success-text'
const warning = 'text-z-warning-text'
const danger = 'text-z-error-text'
const muted = 'text-z-text-secondary'

const sources = computed(() => [
  {
    name: 'IPinfo',
    ...ipinfoText(result.value?.ipinfo),
  },
  {
    name: 'ip-api',
    ...ipApiText(result.value?.ipApi),
  },
  {
    name: 'ProxyCheck',
    ...proxyCheckText(result.value?.proxycheck),
  },
])

function ipinfoText(info: IpInfoRecord | null | undefined) {
  if (!info)
    return { text: '—', color: muted }
  if (info.rateLimited)
    return { text: '限速', color: warning }
  if (!info.ok)
    return { text: info.error ?? '失败', color: muted }

  const privacy = info.privacy
  if (privacy) {
    const flags = [
      privacy.vpn && 'VPN',
      privacy.proxy && 'Proxy',
      privacy.tor && 'Tor',
      privacy.relay && 'Relay',
      privacy.hosting && 'Hosting',
    ].filter(Boolean)
    if (flags.length) {
      return {
        text: flags.join('/'),
        color: danger,
      }
    }
  }

  const isDualIsp = info.companyType?.toLowerCase() === 'isp' && info.asnType?.toLowerCase() === 'isp'
  if (isDualIsp)
    return { text: '双 ISP · CLEAN', color: success }

  const kind = [info.companyType, info.asnType].filter(Boolean).join('/')
  return {
    text: kind
      ? `${kind} · CLEAN`
      : 'CLEAN',
    color: success,
  }
}

function ipApiText(api: IpApiRecord | null | undefined) {
  if (!api)
    return { text: '—', color: muted }
  if (!api.ok)
    return { text: api.error ?? '失败', color: muted }
  if (api.hosting)
    return { text: '机房', color: danger }
  if (api.proxy)
    return { text: '商用 proxy', color: warning }
  return { text: '干净', color: success }
}

function proxyCheckText(pc: ProxyCheckRecord | null | undefined) {
  if (!pc)
    return { text: '—', color: muted }
  if (!pc.ok)
    return { text: pc.error ?? '失败', color: muted }

  const score = pc.risk !== null
    ? `${pc.risk} 分`
    : ''
  const parts = [score, pc.kind].filter(Boolean).join(' · ')
  if (pc.proxy || (pc.risk !== null && pc.risk >= 50))
    return { text: parts || '高风险', color: danger }
  if (pc.risk !== null && pc.risk > 0)
    return { text: parts, color: warning }
  return { text: parts || '0 分', color: success }
}
</script>

<template>
  <article class="flex min-w-0 flex-col gap-3 rounded-z border border-z-border bg-z-bg-container p-4 text-z-sm">
    <div class="flex items-start justify-between gap-2">
      <span class="grid min-w-0 gap-0.5 leading-snug">
        <span class="truncate font-mono font-emphasis text-z-text">{{ row.proxy.host }}:{{ row.proxy.port }}</span>
        <span v-if="subtitle" class="truncate text-z-xs font-normal text-z-text-secondary">{{ subtitle }}</span>
      </span>
      <ZTag :type="rating.type" size="small" class="shrink-0">
        {{ rating.label }}
      </ZTag>
    </div>

    <div class="flex flex-1 flex-col gap-1.5">
      <template v-if="result?.cloudflare.ok">
        <div class="flex items-center gap-2.5">
          <span
            class="text-3xl font-emphasis tabular-nums"
            :class="result.verdict.grade === 'caution' ? 'text-z-warning-text' : 'text-z-text'"
          >
            {{ result.cloudflare.latencyMs }}<span class="ml-0.5 text-z-sm font-normal text-z-text-secondary">ms</span>
          </span>
          <span class="grid text-z-xs text-z-text-secondary">
            <span class="font-mono">{{ result.cloudflare.loc ?? '—' }} · {{ result.cloudflare.colo ?? '—' }}</span>
            <span>Cloudflare</span>
          </span>
        </div>
        <p v-if="verdictNote" class="m-0 wrap-anywhere text-z-xs text-z-text-secondary">
          {{ verdictNote }}
        </p>
      </template>
      <p v-else-if="row.status === 'error' || result" class="m-0 wrap-anywhere text-z-sm text-z-error-text">
        {{ row.requestError ?? result?.cloudflare.error ?? '不可达' }}
      </p>
      <p v-else class="m-0 text-z-sm text-z-text-secondary">
        {{ row.status === 'checking' ? '正在检测…' : '等待检测' }}
      </p>
    </div>

    <dl class="m-0 grid gap-1 border-t border-z-border-secondary pt-2.5 text-z-xs [&_dd]:m-0 [&_dd]:min-w-0 [&_dd]:truncate [&_dd]:text-right [&_dd]:tabular-nums [&_div]:flex [&_div]:justify-between [&_div]:gap-2 [&_dt]:shrink-0 [&_dt]:text-z-text-secondary">
      <div>
        <dt>出口 IP</dt>
        <dd class="font-mono text-z-text">
          {{ result?.exitIp ?? '—' }}
        </dd>
      </div>
      <div v-if="ispLabel">
        <dt>归属</dt>
        <dd class="text-z-text" :title="ispLabel">
          {{ ispLabel }}
        </dd>
      </div>
      <div v-for="source in sources" :key="source.name">
        <dt>{{ source.name }}</dt>
        <dd :class="source.color" :title="source.text">
          {{ source.text }}
        </dd>
      </div>
    </dl>

    <div class="flex items-center justify-between gap-2 border-t border-z-border-secondary pt-2">
      <ZButton
        variant="link"
        size="small"
        class="px-0!"
        :disabled="running || row.status === 'checking'"
        @click="emit('recheck', row.proxy.id)"
      >
        重新检测
      </ZButton>
      <ZButton variant="link" size="small" class="px-0!" @click="emit('copySingle', row)">
        复制链接
      </ZButton>
    </div>
  </article>
</template>
