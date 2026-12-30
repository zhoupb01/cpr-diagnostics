export interface ProbeMeta {
  inputTokens: number | null
  outputTokens: number | null
  reasoningTokens: number | null
  serviceTier: string | null
  errorCode: string | null
  retryAfter: string | null
}

function record(value: unknown) {
  return value !== null && typeof value === 'object'
    ? value as Record<string, unknown>
    : undefined
}

function numberValue(value: unknown) {
  return typeof value === 'number'
    ? value
    : null
}

function stringValue(value: unknown) {
  return typeof value === 'string'
    ? value
    : null
}

export function extractProbeMeta(raw: Record<string, unknown> | null): ProbeMeta {
  const response = record(raw?.response)
  const usage = record(response?.usage)
  const error = record(raw?.error)
  return {
    inputTokens: numberValue(usage?.input_tokens),
    outputTokens: numberValue(usage?.output_tokens),
    reasoningTokens: numberValue(record(usage?.output_tokens_details)?.reasoning_tokens),
    serviceTier: stringValue(response?.service_tier),
    errorCode: stringValue(error?.code) ?? stringValue(record(response?.error)?.code),
    retryAfter: stringValue(record(error?.headers)?.['retry-after']),
  }
}
