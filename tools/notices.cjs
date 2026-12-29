// Collect license files from the local, locked Windows build. Do not copy source paths.
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const packages = JSON.parse(execFileSync('cargo', ['metadata','--locked','--offline','--format-version','1',
  '--filter-platform','x86_64-pc-windows-msvc'], {maxBuffer:16*1024*1024})).packages;
const texts = new Map();
function include(name,dir) {
  const entries = fs.readdirSync(dir,{withFileTypes:true}).filter(e=>e.isFile() && /^(?:licen[cs]e|copying|notice|copyright)(?:$|[-_.])/i.test(e.name));
  if(!entries.length) throw new Error(`Missing notices for ${name}`);
  for(const entry of entries) {
    const raw = fs.readFileSync(path.join(dir,entry.name),'utf8').trim();
    if(!texts.has(raw)) texts.set(raw,[]);
    texts.get(raw).push(`${name} · ${entry.name}`);
  }
}
for(const p of packages.filter(p=>p.source)) include(`${p.name} ${p.version}`,path.dirname(p.manifest_path));
const modules = path.resolve('frontend/node_modules');
for(const name of ['svelte','esm-env']) {
  const dir = path.join(modules,name);
  const pkg = JSON.parse(fs.readFileSync(path.join(dir,'package.json'),'utf8'));
  include(`${name} ${pkg.version}`,dir);
}
const content = [...texts].map(([raw,packages])=>packages.join('\n')+'\n\n'+raw).join('\n\n'+'-'.repeat(72)+'\n\n');
fs.writeFileSync(process.argv[2],content+'\n',{flag:'wx'});
