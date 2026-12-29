// Exercise the actual Windows artifact, not the fixture transport or a developer's service.
import assert from 'node:assert/strict'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {mkdtempSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join, resolve} from 'node:path'
import {createInterface} from 'node:readline'
import {browser, isolated} from './harness.mjs'

assert.ok(process.argv[2], 'Pass the staged artifact root')
const cwd = resolve(process.argv[2])
const empty = mkdtempSync(join(tmpdir(), 'star-empty-'))
const child = spawn(join(cwd, 'bin/star-server.exe'), [], {
  cwd, stdio: ['ignore','ignore','pipe'],
  env: {SystemRoot:process.env.SystemRoot, STAR_PORT:'0', STAR_OFFLINE:'1',
    STAR_DATA_DIR:empty, HSR_EXPORT_DIR:empty, PATH:''}
})
const closed = once(child,'close')
const lines = createInterface({input:child.stderr})
const guard = setTimeout(()=>child.kill(), 30000)
let chrome
try {
  let url
  for await (const line of lines) {
    url = /^star-server (http:\/\/127\.0\.0\.1:\d+) \(unavailable\)$/.exec(line)?.[1]
    if (url) break
  }
  assert.ok(url, 'No loopback address from star-server')
  chrome = await browser()
  const {p,issues} = await isolated(chrome,url,1280,800)
  const options = p.waitForResponse(r=>r.url()===url+'/lab/options' && r.request().method()==='POST')
  const [page,response] = await Promise.all([p.goto(url),options])
  assert.equal(page.status(),200)
  assert.equal(response.status(),503)
  assert.deepEqual(response.request().postDataJSON(),{model:4})
  assert.equal(await p.evaluate(async()=> (await fetch('/duo')).status),200)
  assert.equal((await fetch(url+'/lab/options',{method:'POST',headers:{'Content-Type':'application/json',Origin:'https://example.invalid'},body:'{}'})).status,403)
  assert.deepEqual(issues.external,[])
  assert.deepEqual(issues.errors,[])
  console.log('PASS Rust + Chrome: UI, sample, missing data (503), foreign origin (403)')
} finally {
  clearTimeout(guard)
  child.kill()
  await chrome?.close()
  await closed
  rmSync(empty,{recursive:true,force:true})
}
