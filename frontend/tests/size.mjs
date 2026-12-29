import { readFileSync, readdirSync, statSync } from 'node:fs'
import { gzipSync } from 'node:zlib'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'

const {pin,cases} = JSON.parse(readFileSync('../contracts/v1/examples/demo.json','utf8'))
const files = readdirSync('dist',{recursive:true}).filter(f=>statSync('dist/'+f).isFile())
let js=0, total=0, raw=0
for (const file of files.sort()) {
  const bytes=readFileSync('dist/'+file)
  const gz=gzipSync(bytes).length
  console.log(file,bytes.length,gz,createHash('sha256').update(bytes).digest('hex'))
  for(const token of [pin,'taibusi-demo','演练靶','1202:basic:e1','stale-pin','illegal-step','vite/client']) assert.ok(!bytes.includes(token), 'development data in '+file)
  if (file.endsWith('.js')) js+=gz
  total+=gz; raw+=bytes.length
}
console.log({staticRaw:raw,staticGzip:total,jsGzip:js})
assert.ok(js>0 && js<=102400)
for(const name of ['options','opening']) {
  const data=Buffer.from(JSON.stringify(cases.find(c=>c.case===name).response))
  console.log('mock response',name,data.length,gzipSync(data).length)
}
