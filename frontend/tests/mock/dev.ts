import raw from '../../../contracts/v1/examples/demo.json?raw'
import { ApiClient } from '../../src/api/client.ts'
import type { Config } from '../../src/api/schema.ts'
import { matcher, mock, type Sample } from './match.ts'

export function development() {
  const {cases,pin} = JSON.parse(raw) as {cases:Sample[], pin:string}
  const find = matcher(cases)
  const request = (key:string) => cases.find(c => c.case === key)!.body as Config
  const opening = request('opening')
  if (pin !== opening.pin) throw new Error('样例版本不一致')
  return new ApiClient(mock(cases), {
    opening, supports: body => find('POST','/lab/run',body)?.status === 200,
    failures:[{label:'模拟过期 pin',body:request('stale-pin')},{label:'模拟非法 wait',body:request('illegal-step')}]
  })
}
