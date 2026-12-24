// @env browser
const encoder = new TextEncoder()

export function json(value: unknown, status = 200) {
  return { status, contentType: 'application/json', body: encoder.encode(JSON.stringify(value)).buffer }
}
