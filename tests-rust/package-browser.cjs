// Development-only, against an isolated unpacked trial. Never target a running installation.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { createInterface } = require('node:readline');
const { chromium } = require(require.resolve('playwright-core', { paths: [path.resolve(__dirname, '../frontend')] }));
const fixture = require('../contracts/v1/examples/demo.json');
const root = path.resolve(process.argv[2] || '');
const manifest = JSON.parse(fs.readFileSync(path.join(root,'star-package.json')));
assert.equal(manifest.frontend, true);
assert.equal(manifest.contract, '1.0.0-rc.4');
assert.equal(manifest.snapshot, fixture.pin.split(':')[1]);
const work = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'star-browser-'));
const env = { PATH:'', TEMP:work, TMP:work, STAR_PORT:'0', STAR_OFFLINE:'1', HSR_EXPORT_DIR:path.join(work,'empty') };
if (process.env.SystemRoot) env.SystemRoot = process.env.SystemRoot;

async function exercise(browser, url, width, height) {
  const page = await browser.newPage({viewport:{width,height}, hasTouch:width<=390, serviceWorkers:'block'});
  page.setDefaultTimeout(6000);
  const issues = [], calls = [], optional = new Set();
  let bad;
  await page.route('**/*', route=>{
    const request = route.request(), u = new URL(request.url());
    if (u.origin !== url) { issues.push('nonlocal '+u.host); return route.abort(); }
    if (bad && u.pathname==='/lab/run') {
      const body = bad; bad = null;
      return route.continue({postData:JSON.stringify(body)}); // real 422, no mocked response
    }
    return route.continue();
  });
  page.on('pageerror', e=>issues.push(e.message));
  page.on('websocket', ()=>issues.push('unexpected socket'));
  page.on('response', r=>{
    const name = new URL(r.url()).pathname;
    calls.push([name,r.status()]);
    if (r.status()===404 && /^\/dossier\/(sky|deck|dossier-icons)\.webp$/.test(name)) optional.add(name);
    else if (!r.ok() && !(r.status()===422 && name==='/lab/run')) issues.push(name+' '+r.status());
  });
  const loc = s=>page.locator(s), press = key=>page.keyboard.press(key);
  const hit = el=>width<=390?el.tap():el.click();
  const tab = (scope,name)=>hit(loc(scope).getByRole('button',{name,exact:true}));
  const sp = ()=>loc('.sp strong').innerText();
  try {
    await page.goto(url);
    await loc('[data-skill=basic]:enabled').waitFor();
    assert.equal(await loc('.connected').textContent(),'本机 Rust');
    assert.equal(await sp(),'3');
    assert.equal(calls.some(([p])=>p.startsWith('/dossier/')),false);
    await tab('.top .sections','角色');
    await loc('.readout').waitFor();
    assert.equal(await loc('.readout h2').first().innerText(),'停云');
    assert.equal(await loc('.strip button').count(),101);
    await tab('.pills','技能');
    await hit(loc('.skillLine').first());
    await hit(loc('[data-node="1202002"]'));
    assert.match(await loc('.readout .effect').innerText(),/50%.*25%.*40%/);
    await tab('.rail','遗器');
    assert.equal(await loc('.orbit button').count(),6);
    await hit(loc('.orbit button').first());
    await loc('.picker[open]').waitFor();
    await press('Escape'); await loc('.picker').waitFor({state:'detached'});
    await press('Escape'); await loc('.archive').waitFor({state:'detached'});
    const run = page.waitForResponse(r=>r.url()===url+'/lab/run');
    await hit(loc('[data-skill=basic]')); await hit(loc('[data-skill=basic]'));
    const step = await run;
    assert.equal(step.status(),200);
    assert.match(step.request().postDataJSON().lines[0][0],/^1202:basic:e\d+$/);
    await loc('.record').waitFor(); assert.equal(await sp(),'4');
    const inspect = async()=>{
      const reply=page.waitForResponse(r=>r.url()===url+'/lab/axis');
      await hit(loc('.axis')); await loc('.diff').first().waitFor();
      const data=await (await reply).json();
      assert.deepEqual([data.before.sp,data.after.sp],[3,4]);
      await press('Escape');
    };
    await inspect();
    for (const name of ['stale-pin','illegal-step']) {
      bad = fixture.cases.find(c=>c.case===name).body;
      await page.getByRole('button',{name:'重新开局'}).click();
      await page.getByText('确认开局').click();
      assert.match(await loc('[role=alert]').innerText(),/422/);
      await page.getByText('返回战场').click();
      assert.equal(await sp(),'4'); await inspect();
    }
    assert.equal(calls.filter(([p,n])=>p==='/lab/run' && n===422).length,2);
    assert.deepEqual(issues,[]);
    console.log('PASS',width,'roster, traces, picker, step, inspect, 2 real 422 recoveries, no external requests; absent optional images:', [...optional]);
  } catch (e) {
    console.error(width, calls, issues, (await loc('body').innerText()).slice(-350));
    throw e;
  } finally { await page.close(); }
}
async function main() {
  const server = spawn(path.join(root,process.platform==='win32'?'star-server.exe':'star-server'),[],{cwd:work,env,stdio:['ignore','ignore','pipe']});
  let browser;
  try {
    const [line] = await once(createInterface({input:server.stderr}),'line',{signal:AbortSignal.timeout(15000)});
    const url = line.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
    assert.ok(url && new URL(url).port!=='8765');
    const res=await fetch(url+'/dossier/index.json'); assert.equal(res.status,200);
    const doc=await res.json();
    if (process.env.STAR_TEST_LIBRARY) fs.writeFileSync(process.env.STAR_TEST_LIBRARY,JSON.stringify(doc),{flag:'wx'});
    const {archive}=await import(pathToFileURL(path.resolve(__dirname,'../frontend/src/api/schema.ts')));
    assert.ok(archive(doc)); assert.equal(doc.release,manifest.snapshot);
    assert.deepEqual([doc.characters.length,doc.cones.length,doc.sets.length,doc.sets.flatMap(s=>s.pieces).length,Object.values(doc.mainAffixes).flat().length,Object.values(doc.subAffixes).flat().length],[101,174,65,806,117,48]);
    console.log('PASS frontend archive guard, pin and catalog counts');
    browser=await chromium.launch({channel:process.env.CHROME_CHANNEL||'chrome'});
    for (const [w,h] of [[1440,900],[390,844],[320,700]]) await exercise(browser,url,w,h);
  } finally {
    server.kill();
    if (browser) await browser.close();
  }
}
main().catch(e=>{console.error(e);process.exitCode=1});
