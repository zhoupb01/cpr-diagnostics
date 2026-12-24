// @env browser
import type { IpApiRecord, ProxyRow, ProxyScheme, VerdictGrade } from '@/api/proxyTypes'
import { createNotification } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { computed, ref } from 'vue'
import { batchIpApi, checkProxy } from '@/api/proxy'
import { formatOriginalLine, formatProxyUrl, parseProxyLines } from '@/utils/proxyParser'

export type GradeFilter = 'all' | VerdictGrade

const CONCURRENCY = 3
const notification = createNotification({ locale: zhHans })

async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
      return true
    }
  }
  catch {
    // 沙箱 iframe 里 Clipboard API 可能受限，回退到隐藏 textarea
  }
  const el = document.createElement('textarea')
  el.value = text
  el.setAttribute('readonly', '')
  el.style.position = 'fixed'
  el.style.opacity = '0'
  document.body.appendChild(el)
  el.select()
  const ok = document.execCommand('copy')
  document.body.removeChild(el)
  return ok
}

export function useProxyChecker() {
  const rawInput = ref('')
  const scheme = ref<ProxyScheme>('auto')
  const rows = ref<ProxyRow[]>([])
  const running = ref(false)
  const filter = ref<GradeFilter>('all')

  let activeRunId = 0

  const parsed = computed(() => parseProxyLines(rawInput.value))

  const stats = computed(() => {
    let done = 0
    let recommended = 0
    let usable = 0
    let caution = 0
    let failed = 0
    for (const row of rows.value) {
      if (row.status === 'done' || row.status === 'error')
        done += 1
      const grade = row.result?.verdict.grade
      if (grade === 'recommended')
        recommended += 1
      else if (grade === 'usable')
        usable += 1
      else if (grade === 'caution')
        caution += 1
      else if (grade === 'failed' || row.status === 'error')
        failed += 1
    }
    return {
      total: rows.value.length,
      done,
      recommended,
      usable,
      caution,
      failed,
    }
  })

  const filteredRows = computed(() => {
    if (filter.value === 'all')
      return rows.value
    return rows.value.filter((row) => {
      if (row.result)
        return row.result.verdict.grade === filter.value
      return filter.value === 'failed' && row.status === 'error'
    })
  })

  async function runOne(row: ProxyRow, prefetched?: IpApiRecord) {
    row.status = 'checking'
    row.requestError = null
    try {
      const result = await checkProxy({
        host: row.proxy.host,
        port: row.proxy.port,
        username: row.proxy.username,
        password: row.proxy.password,
        scheme: row.proxy.explicitScheme ?? scheme.value,
        prefetchedIpApi: prefetched,
      })
      row.result = result
      row.status = 'done'
    }
    catch (err) {
      row.result = null
      row.status = 'error'
      row.requestError = err instanceof Error
        ? err.message
        : '检测请求失败'
    }
  }

  async function startCheck() {
    const { items, invalidCount } = parsed.value
    if (items.length === 0) {
      notification.warning({
        title: '未识别到有效代理',
        message: invalidCount > 0
          ? `已忽略 ${invalidCount} 行格式错误`
          : '请先粘贴代理列表',
      })
      return
    }

    const runId = ++activeRunId
    running.value = true
    filter.value = 'all'
    rows.value = items.map(proxy => ({
      proxy,
      status: 'pending',
      result: null,
      requestError: null,
    }))

    let prefetchedMap: Record<string, IpApiRecord> = {}
    const uniqueHosts = [
      ...new Set(items.map(item => item.host)),
    ]
    try {
      const batch = await batchIpApi(uniqueHosts)
      if (runId !== activeRunId)
        return
      prefetchedMap = batch.results
    }
    catch {
      // 批量预查失败不影响单条检测，后端会按出口 IP 自动补查
    }

    let cursor = 0
    const workerCount = Math.min(CONCURRENCY, rows.value.length)
    await Promise.all(
      Array.from({ length: workerCount }, async () => {
        while (cursor < rows.value.length) {
          if (runId !== activeRunId)
            return
          const index = cursor++
          const row = rows.value[index]
          if (!row)
            return
          await runOne(row, prefetchedMap[row.proxy.host])
        }
      }),
    )

    if (runId !== activeRunId)
      return

    running.value = false
    const s = stats.value
    notification.success({
      title: '批量检测完成',
      message: `推荐 ${s.recommended} · 可用 ${s.usable} · 慎用 ${s.caution} · 不可用 ${s.failed}`,
    })
  }

  function stopCheck() {
    if (!running.value)
      return
    activeRunId += 1
    running.value = false
    notification.info({ message: '已停止剩余检测' })
  }

  async function recheckRow(id: string) {
    const row = rows.value.find(item => item.proxy.id === id)
    if (!row || row.status === 'checking')
      return
    await runOne(row)
    if (row.status === 'done' && row.result) {
      notification.success({
        title: `${row.proxy.host}:${row.proxy.port} 复检完成`,
        message: `${row.result.verdict.label} · ${row.result.verdict.summary}`,
      })
    }
    else if (row.requestError) {
      notification.error({
        title: `${row.proxy.host}:${row.proxy.port} 复检失败`,
        message: row.requestError,
      })
    }
  }

  function effectiveScheme(row: ProxyRow): 'socks5h' | 'http' {
    const used = row.result?.usedScheme
    if (used === 'socks5h' || used === 'http')
      return used
    if (row.proxy.explicitScheme)
      return row.proxy.explicitScheme
    return scheme.value === 'http'
      ? 'http'
      : 'socks5h'
  }

  async function copyRows(mode: 'recommended' | 'usable' | 'original') {
    const matched = rows.value.filter((row) => {
      const grade = row.result?.verdict.grade
      if (mode === 'recommended')
        return grade === 'recommended'
      return grade === 'recommended' || grade === 'usable'
    })
    if (matched.length === 0) {
      notification.warning({ message: '没有符合条件的代理可复制' })
      return
    }
    const text = matched
      .map(row =>
        mode === 'original'
          ? formatOriginalLine(row.proxy)
          : formatProxyUrl(row.proxy, effectiveScheme(row)),
      )
      .join('\n')
    const ok = await copyText(text)
    if (ok)
      notification.success({ message: `已复制 ${matched.length} 条代理` })
    else
      notification.error({ message: '复制失败，请手动复制' })
  }

  async function copySingleRow(row: ProxyRow) {
    const ok = await copyText(formatProxyUrl(row.proxy, effectiveScheme(row)))
    if (ok)
      notification.success({ message: `已复制 ${row.proxy.host}:${row.proxy.port}` })
    else
      notification.error({ message: '复制失败' })
  }

  function clearAll() {
    activeRunId += 1
    running.value = false
    rawInput.value = ''
    rows.value = []
    filter.value = 'all'
    notification.info({ message: '已清空输入与结果' })
  }

  return {
    rawInput,
    scheme,
    rows,
    running,
    filter,
    parsed,
    stats,
    filteredRows,
    startCheck,
    stopCheck,
    recheckRow,
    copyRows,
    copySingleRow,
    clearAll,
  }
}
