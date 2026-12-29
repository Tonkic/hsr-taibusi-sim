// Usage: node desktop/stage.cjs <unpacked Windows artifact> <matching public checkout>
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const [artifact, source] = process.argv.slice(2).map(p => fs.realpathSync(p));
assert(artifact && source, 'Specify the reviewed Windows artifact and public checkout');
const stage = path.join(__dirname, 'stage');
const frontend = path.join(source, 'frontend');
const runtime = path.join(stage, 'runtime');
const demo = path.join(frontend, 'node_modules/.vite/taibusi-desktop');
function node(cwd, ...args) {
  execFileSync(process.execPath, args, {cwd, stdio:'inherit'});
}
function plain(root, name) {
  const file = path.join(root, name);
  assert(fs.lstatSync(file).isFile() && fs.realpathSync(file) === file, `Not a regular file: ${name}`);
  return fs.readFileSync(file);
}
function copyUI(root, dest, synthetic) {
  const assets = fs.readdirSync(path.join(root,'assets'));
  const names = ['index.html', ...assets.map(name => {
    assert(/^(?:(?:index|workshop|dev)-[\w-]+\.(?:css|js)|dossier-text\.json)$/.test(name), name);
    return `assets/${name}`;
  })];
  const files = names.map(name => [name, plain(root,name)]);
  assert.equal(files.some(([,b]) => b.includes('taibusi-demo')), synthetic);
  if (synthetic) assert(files.some(([,b]) => b.includes('taibusi-demo: fictional interface examples')));
  fs.mkdirSync(path.join(dest,'assets'), {recursive:true});
  for (const [name,b] of files) fs.writeFileSync(path.join(dest,name),b);
}
function notices() {
  const args = ['metadata','--locked','--offline','--format-version','1','--features','custom-protocol',
    '--filter-platform','x86_64-pc-windows-msvc'];
  const {packages} = JSON.parse(execFileSync('cargo',args,{cwd:__dirname,maxBuffer:32*1024*1024}));
  const docs = new Map();
  const list = ['Desktop dependencies. Unmodified sources:'];
  for (const p of packages.filter(p => p.source)) {
    const name = `${p.name} ${p.version}`;
    list.push(`${name} (${p.license}) https://crates.io/crates/${p.name}/${p.version}`);
    // Same repository and license for both alloc crates. selectors uses MPL 2.0.
    const sibling = {'alloc-stdlib':'alloc-no-stdlib', selectors:'cssparser'}[p.name];
    const origin = sibling ? packages.find(q => q.name === sibling && q.license === p.license) : p;
    const dir = path.dirname(origin.manifest_path);
    let texts = fs.readdirSync(dir,{withFileTypes:true})
      .filter(e => e.isFile() && /^(?:licen[cs]e|copying|notice|copyright)(?:$|[-_.])/i.test(e.name))
      .map(e => fs.readFileSync(path.join(dir,e.name),'utf8').trim());
    if (['webview2-com','webview2-com-sys','webview2-com-macros'].includes(p.name)) {
      assert.equal(p.license,'MIT');
      texts = [fs.readFileSync(path.join(__dirname,'WEBVIEW2-LICENSE.txt'),'utf8').trim()];
    }
    assert(texts.length, `Missing license: ${name}`);
    for (const text of texts) {
      if (!docs.has(text)) docs.set(text,[]);
      docs.get(text).push(name);
    }
  }
  return list.join('\n')+'\n\n'+[...docs].map(([text,names]) => names.join(', ')+'\n\n'+text).join('\n\n')+'\n';
}
node(source,'contracts/v1/demo.cjs','--check');
const mock = plain(source,'frontend/tests/mock/dev.ts').toString();
assert(mock.includes("from '../../../contracts/v1/examples/demo.json?raw'"), 'Public demo required');
node(frontend,'--input-type=module','-e',`import {build} from 'vite'; await build({mode:'demo',publicDir:false,build:{outDir:'node_modules/.vite/taibusi-desktop',emptyOutDir:true}})`);
const licenses = notices();
if (fs.existsSync(stage)) {
  assert(!fs.lstatSync(stage).isSymbolicLink() && fs.existsSync(path.join(stage,'.generated')), 'Unexpected stage directory');
  fs.rmSync(stage,{recursive:true});
}
fs.mkdirSync(runtime,{recursive:true});
fs.writeFileSync(path.join(stage,'.generated'),'');
fs.writeFileSync(path.join(runtime,'DESKTOP-NOTICES.txt'),licenses);
for (const name of ['bin/star-server.exe','MODEL4-NOTICES.txt','THIRD-PARTY-NOTICES.txt']) {
  fs.writeFileSync(path.join(runtime,path.basename(name)),plain(artifact,name));
}
copyUI(path.join(artifact,'frontend/dist'),path.join(runtime,'dist'),false);
copyUI(demo,path.join(stage,'demo'),true);
