<script setup lang="ts">
import type { IpApiRecord, IpInfoRecord, ProxyCheckRecord, ProxyRow, VerdictGrade } from '@/api/proxyTypes'
import type { GradeFilter } from '@/composables/useProxyChecker'
import { ZButton, ZCard, ZEmpty, ZTag } from '@codex-proxy/ui'
import { Copy, RefreshCw } from '@lucide/vue'
import { computed } from 'vue'

const props = defineProps<{
  rows: ProxyRow[]
  stats: {
    total: number
    done: number
    recommended: number
    usable: number
    caution: number
    failed: number
  }
  running: boolean
}>()

const emit = defineEmits<{
  recheck: [id: string]
  copySingle: [row: ProxyRow]
  copyBatch: [mode: 'recommended' | 'usable' | 'original']
}>()

const filter = defineModel<GradeFilter>('filter', { required: true })

const filterTabs = computed(() => [
  { key: 'all' as const, label: '全部', count: props.stats.total },
  { key: 'recommended' as const, label: '推荐', count: props.stats.recommended },
  { key: 'usable' as const, label: '可用', count: props.stats.usable },
  { key: 'caution' as const, label: '慎用', count: props.stats.caution },
  { key: 'failed' as const, label: '不可用', count: props.stats.failed },
])

function gradeTagType(grade: VerdictGrade) {
  switch (grade) {
    case 'recommended': return 'success'
    case 'usable': return 'primary'
    case 'caution': return 'warning'
    case 'failed': return 'danger'
  }
}

function ipinfoText(info: IpInfoRecord | null): { text: string, tone: 'success' | 'warning' | 'danger' | 'default' } {
  if (!info)
    return { text: '-', tone: 'default' }
  if (info.rateLimited)
    return { text: '限速', tone: 'warning' }
  if (!info.ok)
    return { text: info.error ?? '失败', tone: 'default' }

  const privacy = info.privacy
  if (privacy && (privacy.vpn || privacy.proxy || privacy.tor || privacy.relay || privacy.hosting)) {
    const flags = [
      privacy.vpn && 'VPN',
      privacy.proxy && 'Proxy',
      privacy.tor && 'Tor',
      privacy.relay && 'Relay',
      privacy.hosting && 'Hosting',
    ].filter(Boolean)
    return {
      text: flags.join('/'),
      tone: 'danger',
    }
  }

  const isDualIsp = info.companyType?.toLowerCase() === 'isp' && info.asnType?.toLowerCase() === 'isp'
  if (isDualIsp)
    return { text: '双 ISP · CLEAN', tone: 'success' }

  const kind = [info.companyType, info.asnType].filter(Boolean).join('/')
  return {
    text: kind
      ? `${kind} · CLEAN`
      : 'CLEAN',
    tone: 'success',
  }
}

function ipApiText(api: IpApiRecord | null): { text: string, tone: 'success' | 'warning' | 'danger' | 'default' } {
  if (!api)
    return { text: '-', tone: 'default' }
  if (!api.ok)
    return { text: api.error ?? '失败', tone: 'default' }
  if (api.hosting)
    return { text: '机房', tone: 'danger' }
  if (api.proxy)
    return { text: '商用 proxy', tone: 'warning' }
  return { text: '干净', tone: 'success' }
}

function proxyCheckText(pc: ProxyCheckRecord | null): { text: string, tone: 'success' | 'warning' | 'danger' | 'default' } {
  if (!pc)
    return { text: '-', tone: 'default' }
  if (!pc.ok)
    return { text: pc.error ?? '失败', tone: 'default' }

  const score = pc.risk !== null
    ? `${pc.risk} 分`
    : ''
  const parts = [score, pc.kind].filter(Boolean).join(' · ')
  if (pc.proxy || (pc.risk !== null && pc.risk >= 50))
    return { text: parts || '高风险', tone: 'danger' }
  if (pc.risk !== null && pc.risk > 0)
    return { text: parts, tone: 'warning' }
  return { text: parts || '0 分', tone: 'success' }
}

function ispLabel(row: ProxyRow): string {
  const info = row.result?.ipinfo
  const api = row.result?.ipApi
  const loc = [
    api?.countryCode ?? info?.country,
    api?.city ?? info?.city,
  ].filter(Boolean).join(' · ')
  const org = api?.isp ?? info?.companyName ?? info?.org ?? ''
  return [loc, org].filter(Boolean).join(' · ')
}
</script>

<template>
  <ZCard title="检测结果">
    <template #actions>
      <div class="flex flex-wrap items-center gap-2">
        <ZButton
          variant="plain"
          size="small"
          :disabled="stats.recommended === 0"
          @click="emit('copyBatch', 'recommended')"
        >
          <Copy class="size-3.5" aria-hidden="true" />
          复制推荐 ({{ stats.recommended }})
        </ZButton>
        <ZButton
          variant="plain"
          size="small"
          :disabled="stats.recommended + stats.usable === 0"
          @click="emit('copyBatch', 'usable')"
        >
          <Copy class="size-3.5" aria-hidden="true" />
          复制全部可用 ({{ stats.recommended + stats.usable }})
        </ZButton>
        <ZButton
          variant="text"
          size="small"
          :disabled="stats.recommended + stats.usable === 0"
          @click="emit('copyBatch', 'original')"
        >
          复制原格式
        </ZButton>
      </div>
    </template>

    <div class="flex flex-col gap-3">
      <div class="flex flex-wrap items-center gap-1.5">
        <ZButton
          v-for="tab in filterTabs"
          :key="tab.key"
          size="small"
          :type="filter === tab.key ? 'primary' : 'default'"
          :variant="filter === tab.key ? 'solid' : 'plain'"
          @click="filter = tab.key"
        >
          {{ tab.label }} ({{ tab.count }})
        </ZButton>
      </div>

      <ZEmpty v-if="rows.length === 0" description="暂无匹配结果" />

      <div v-else class="overflow-x-auto rounded-z border border-z-border">
        <table class="w-full min-w-[820px] border-collapse text-left text-z-sm">
          <thead>
            <tr class="border-b border-z-border bg-z-fill-alter text-z-xs text-z-text-secondary">
              <th class="px-3 py-2 font-medium">
                代理地址
              </th>
              <th class="px-3 py-2 font-medium">
                评级
              </th>
              <th class="px-3 py-2 font-medium">
                Cloudflare
              </th>
              <th class="px-3 py-2 font-medium">
                出口 IP / 归属
              </th>
              <th class="px-3 py-2 font-medium">
                IPinfo
              </th>
              <th class="px-3 py-2 font-medium">
                ip-api
              </th>
              <th class="px-3 py-2 font-medium">
                ProxyCheck
              </th>
              <th class="px-3 py-2 text-right font-medium">
                操作
              </th>
            </tr>
          </thead>
          <tbody class="divide-y divide-z-split">
            <tr
              v-for="row in rows"
              :key="row.proxy.id"
              class="transition-colors hover:bg-z-fill-quaternary"
            >
              <td class="px-3 py-2.5 align-top">
                <div class="font-mono text-z-xs font-medium text-z-text">
                  {{ row.proxy.host }}:{{ row.proxy.port }}
                </div>
                <div class="mt-0.5 flex items-center gap-1.5 text-z-xs text-z-text-secondary">
                  <span v-if="row.result?.usedScheme" class="uppercase">
                    {{ row.result.usedScheme }}
                  </span>
                  <span v-else-if="row.proxy.explicitScheme" class="uppercase">
                    {{ row.proxy.explicitScheme }}
                  </span>
                  <span v-if="row.proxy.username">
                    {{ row.proxy.username }}
                  </span>
                </div>
              </td>

              <td class="px-3 py-2.5 align-top">
                <template v-if="row.status === 'pending'">
                  <ZTag size="small">
                    等待中
                  </ZTag>
                </template>
                <template v-else-if="row.status === 'checking'">
                  <ZTag type="info" size="small">
                    检测中
                  </ZTag>
                </template>
                <template v-else-if="row.status === 'error'">
                  <ZTag type="danger" size="small">
                    出错
                  </ZTag>
                  <div class="mt-1 text-z-xs text-z-error-text">
                    {{ row.requestError }}
                  </div>
                </template>
                <template v-else-if="row.result">
                  <div class="flex flex-wrap items-center gap-1">
                    <ZTag :type="gradeTagType(row.result.verdict.grade)" size="small">
                      {{ row.result.verdict.label }}
                    </ZTag>
                    <ZTag
                      v-for="tag in row.result.verdict.tags"
                      :key="tag"
                      size="small"
                    >
                      {{ tag }}
                    </ZTag>
                  </div>
                  <div class="mt-1 text-z-xs text-z-text-secondary">
                    {{ row.result.verdict.summary }}
                  </div>
                </template>
              </td>

              <td class="px-3 py-2.5 align-top">
                <template v-if="row.result?.cloudflare.ok">
                  <div class="font-mono text-z-xs text-z-text">
                    {{ row.result.cloudflare.loc ?? '-' }} · {{ row.result.cloudflare.colo ?? '-' }}
                  </div>
                  <div class="mt-0.5 text-z-xs text-z-text-secondary">
                    {{ row.result.cloudflare.latencyMs }}ms
                  </div>
                </template>
                <template v-else-if="row.result && !row.result.cloudflare.ok">
                  <span class="text-z-xs text-z-error-text">
                    {{ row.result.cloudflare.error ?? '不可达' }}
                  </span>
                </template>
                <span v-else class="text-z-xs text-z-text-secondary">-</span>
              </td>

              <td class="px-3 py-2.5 align-top">
                <div v-if="row.result?.exitIp" class="font-mono text-z-xs text-z-text">
                  {{ row.result.exitIp }}
                </div>
                <div v-else class="text-z-xs text-z-text-secondary">
                  -
                </div>
                <div v-if="ispLabel(row)" class="mt-0.5 max-w-[200px] truncate text-z-xs text-z-text-secondary" :title="ispLabel(row)">
                  {{ ispLabel(row) }}
                </div>
              </td>

              <td class="px-3 py-2.5 align-top">
                <ZTag
                  v-if="row.result?.ipinfo"
                  :type="ipinfoText(row.result.ipinfo).tone"
                  size="small"
                >
                  {{ ipinfoText(row.result.ipinfo).text }}
                </ZTag>
                <span v-else class="text-z-xs text-z-text-secondary">-</span>
              </td>

              <td class="px-3 py-2.5 align-top">
                <ZTag
                  v-if="row.result?.ipApi"
                  :type="ipApiText(row.result.ipApi).tone"
                  size="small"
                >
                  {{ ipApiText(row.result.ipApi).text }}
                </ZTag>
                <span v-else class="text-z-xs text-z-text-secondary">-</span>
              </td>

              <td class="px-3 py-2.5 align-top">
                <ZTag
                  v-if="row.result?.proxycheck"
                  :type="proxyCheckText(row.result.proxycheck).tone"
                  size="small"
                >
                  {{ proxyCheckText(row.result.proxycheck).text }}
                </ZTag>
                <span v-else class="text-z-xs text-z-text-secondary">-</span>
              </td>

              <td class="px-3 py-2.5 text-right align-top">
                <div class="inline-flex items-center gap-1">
                  <ZButton
                    variant="text"
                    size="small"
                    :disabled="running || row.status === 'checking'"
                    aria-label="重新检测该代理"
                    @click="emit('recheck', row.proxy.id)"
                  >
                    <RefreshCw class="size-3.5" :class="{ 'animate-spin': row.status === 'checking' }" aria-hidden="true" />
                  </ZButton>
                  <ZButton
                    variant="text"
                    size="small"
                    aria-label="复制代理链接"
                    @click="emit('copySingle', row)"
                  >
                    <Copy class="size-3.5" aria-hidden="true" />
                  </ZButton>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </ZCard>
</template>
