import type { Transport } from '../../src/api/client.ts'

export interface Sample {case:string; method:string; path:string; status:number; body:unknown; response:unknown}
function canonical(value: unknown): string {
  return JSON.stringify(value, (_, v) => v && typeof v === 'object' && !Array.isArray(v)
    ? Object.fromEntries(Object.keys(v).sort().map(key => [key, v[key]])) : v)
}
export function matcher(cases: Sample[]) {
  const keys = cases.map(c => canonical(c.body))
  return (method:string, path:string, body:unknown) => {
    const key = canonical(body)
    return cases.find((c, i) => c.method === method && c.path === path && key === keys[i])
  }
}
export function mock(cases:Sample[]):Transport {
  const find = matcher(cases)
  return async (path, init) => {
    init.signal?.throwIfAborted()
    const hit = find(init.method!, path, JSON.parse(String(init.body)))
    return Response.json(hit?.response ?? {error:'没有匹配的模拟样例，请返回示例开局。'}, {status:hit?.status ?? 404})
  }
}
