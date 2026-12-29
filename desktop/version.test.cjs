const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const {version,prepare} = require('./version.cjs');
const dev = {latest:'0.1.0',channel:'dev',run:'15',attempt:'1'};
test('development, repeat, candidate and stable builds stay distinct', () => {
  assert.equal(version(dev),'0.2.0-dev.15');
  assert.equal(version({...dev,attempt:'2'}),'0.2.0-dev.15.2');
  assert.equal(version({...dev,channel:'rc',target:'0.1.1'}),'0.1.1-rc.15');
  assert.equal(version({...dev,channel:'stable',target:'0.10.0'}),'0.10.0');
});
test('reject invalid, duplicate and older versions', () => {
  for (const target of [undefined,'','0.1.0','0.0.9','0.01.1','v1.0.0','1.0.0-rc.1','1.2.3\nx=y','65536.0.0']) {
    assert.throws(() => version({...dev,channel:'stable',target}));
  }
  assert.throws(() => version({...dev,channel:'prod'}));
  assert.throws(() => version({...dev,run:'0'}));
});
test('only the application package is stamped; test installations use separate identifiers', t => {
  for (const channel of ['dev','rc','stable']) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(),'taibusi-build-'));
    t.after(() => fs.rmSync(dir,{recursive:true,force:true}));
    for (const file of ['tauri.conf.json','Cargo.toml','Cargo.lock']) fs.copyFileSync(path.join(__dirname,file),path.join(dir,file));
    const v = prepare(dir,{...dev,channel,target:'0.2.0'});
    const cfg = JSON.parse(fs.readFileSync(path.join(dir,'tauri.conf.json')));
    assert.equal(cfg.identifier,'io.github.tonkic.taibusi'+(channel === 'stable' ? '' : '.'+channel));
    assert.equal(cfg.version,v);
    for (const name of ['Cargo.toml','Cargo.lock']) assert(fs.readFileSync(path.join(dir,name),'utf8').includes(`name = "taibusi"\nversion = "${v}"`));
  }
});
