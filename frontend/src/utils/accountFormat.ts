export function formatPercent(rate: number) {
  return `${(rate * 100).toFixed(1)}%`
}

export function formatSeconds(ms: number) {
  return `${(ms / 1000).toFixed(1)} 秒`
}

export function formatClock(ms: number | null | undefined) {
  if (ms == null || ms === 0)
    return '—'
  const date = new Date(ms)
  const pad = (value: number) => String(value).padStart(2, '0')
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`
  return date.toDateString() === new Date().toDateString()
    ? time
    : `${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${time}`
}

export function formatCompactCount(value: number) {
  if (value >= 1_000_000)
    return `${(value / 1_000_000).toFixed(1)}M`
  if (value >= 10_000)
    return `${(value / 1_000).toFixed(1)}K`
  return value.toLocaleString('en-US')
}
