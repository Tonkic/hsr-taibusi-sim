// Development-only consumer check. No server, upstream, or real inventory required.
const assert = require('node:assert/strict');
const Ajv = require('ajv/dist/2020');
const api = require('../contracts/v1/openapi.json');
const smoke = require('../contracts/v1/examples/demo.json');
const more = require('../contracts/v1/examples/additional.json');
const ajv = new Ajv({strict: true, strictRequired: false});
assert.equal(api.info.version, '1.0.0-rc.4');
assert.equal(api.openapi, '3.1.0');
assert.equal(smoke.pin, more.pin);
const resolve = ref => ref.split('/').slice(1).reduce((obj, key) => obj[key], api);
// Compile the 2020-12 schemas separately from the OpenAPI document.
const defs = JSON.parse(JSON.stringify(api.components.schemas).replaceAll('#/components/schemas/', '#/$defs/'));
ajv.addSchema({$defs: defs}, 'urn:lab:g1');
const validators = new Map(Object.keys(defs).map(k => [k, ajv.getSchema('urn:lab:g1#/$defs/' + k)]));
function check(part, data, name) {
  const response = part.$ref ? resolve(part.$ref) : part;
  const ref = response.content['application/json'].schema.$ref;
  const validator = validators.get(ref.split('/').pop());
  if (!validator(data)) throw Error(`${name} ${ref}: ${ajv.errorsText(validator.errors)}`);
}
const cases = [...smoke.cases, ...more.cases];
const byName = Object.fromEntries(cases.map(c => [c.case, c]));
assert.deepEqual(Object.keys(byName), ['options','opening','step','inspect','stale-pin','illegal-step','targets','other-seed-target','other-inspect','summon-inspect']);
for (const c of cases) {
  assert.equal(c.method, 'POST');
  const op = api.paths[c.path].post;
  assert.equal(c.status, ['stale-pin','illegal-step'].includes(c.case) ? 422 : 200);
  if (c.case !== 'options' && c.case !== 'stale-pin') assert.equal(c.body.pin, smoke.pin);
  check(op.requestBody, c.body, c.case);
  check(op.responses[c.status], c.response, c.case);
  for (const code of [400,403,409,413,422,503]) check(op.responses[code], {error:'test'}, c.case);
}
const {options,opening,step,inspect} = byName;
assert.equal(options.response.pin, smoke.pin);
assert.deepEqual(opening.body.teams.map(t=>t.map(m=>m.id)), options.response.defaults);
const [before, after] = [opening,step].map(c => c.response.states[0]);
assert.deepEqual([before.active,before.sp,before.choices[0],after.active,after.sp], ['1202',3,'1202:basic:e1','1002',4]);
assert.deepEqual(step.body.lines, [[before.choices[0]],[]]);
assert.deepEqual(inspect.body.lines, step.body.lines);
assert.deepEqual(inspect.response.choices.map(x=>x.command), before.choices);
assert.deepEqual([inspect.response.before.sp,inspect.response.after.sp], [3,4]);
assert.notEqual(byName['stale-pin'].body.pin, smoke.pin);
assert.equal(byName['illegal-step'].body.lines[0][0], 'wait');
assert.deepEqual(byName['summon-inspect'].response.resourceChanges.map(e=>[e.before,e.after]), [[5,8],[8,3]]);
for (const [type, bad] of [
  ['InspectRequest',{...inspect.body,edit:{node:0,index:-1}}],
  ['InspectRequest',{...inspect.body,edit:{node:0,index:0,mode:'replace'}}],
  ['RunRequest',{...step.body,lines:[Array(641).fill('wait'),[]]}],
  ['RunRequest',{...step.body,seed:true}], ['RunRequest',{...step.body,teams:[[{id:1202}]]}],
  ['InspectResponse',{...inspect.response,resourceChanges:null}],
  ['State',{...after,choices:[{command:'wait'}]}], ['Enemy',{...after.enemies[0],id:'1002040'}],
  ['Error',{error:null}]
]) assert.equal(validators.get(type)(bad),false,type);
console.log(`${api.info.version}: ${validators.size} schemas, ${cases.length} cases, 9 negative mutations OK`);
assert.equal(Object.values(api.paths).filter(x=>x.post).length,26);
assert.equal(Object.values(api.paths).filter(x=>x.get).length,18);
if(process.env.STAR_TEST_LIBRARY){
  const doc=JSON.parse(require('node:fs').readFileSync(process.env.STAR_TEST_LIBRARY,'utf8'));
  check(api.paths['/dossier/index.json'].get.responses[200],doc,'dossier');
  assert.equal(doc.release,smoke.pin.split(':')[1]);
  const piece=doc.sets.flatMap(s=>s.pieces)[0];
  for(const invalid of [{...piece,mainGroup:1},{...piece,art:'../path'}])assert.equal(validators.get('LibraryPiece')(invalid),false);
  console.log('Live library and 2 negative mutations OK');
}
for(const [name,body] of [['ApplyRequest',{active:'builtin',target:'a'.repeat(64),ticket:'b'.repeat(32),confirm:1}],['CheckRequest',{active:'builtin',channel:'custom'}],['StockPreviewRequest',{active:'builtin',key:'../x'}],['Empty',{url:'x'}],['OptimizeRequest',{build:{id:'1002'},items:[],width:0}],['AxisRequest',{...inspect.body,edit:{node:0,index:0,mode:'replace'}}]]) assert.equal(validators.get(name)(body),false,name);
let total=0;
function validate(c){const op=api.paths[c.path].post;if(c.status===200)check(op.requestBody,c.body,c.case+' request');check(op.responses[c.status],c.response,c.case+' response');total++;}
for(const c of require('../contracts/v1/examples/extended.json').cases)validate(c);
for(const file of (process.env.STAR_TEST_CASES||'').split(';').filter(Boolean)){const data=JSON.parse(require('node:fs').readFileSync(file,'utf8'));for(const c of data.cases||data)validate(c);}
console.log(`26 POST, 18 GET, ${total} additional examples/matrix responses and 6 negative mutations OK`);
for(const [name,bad] of [
  ['OptionsRequest',{model:5}],['Command','1213:basic4:e1'],['Pin','5'+smoke.pin.slice(1)],
  ['CombatRequest',{id:1306}],['CombatRequest',{eidolon:7}],['CombatRequest',{url:'x'}],
  ['GuideRequest',{action:'preview',id:'1306',team:38,build:0}],['GuideRequest',{action:'team',team:38,choices:[]}],
  ['GuideRequest',{action:'allocate',team:38}],['GuideRequest',{action:'retain',items:[],path:'x'}],
  ['GuideRequest',{action:'optimize',id:'1213',team:38,combination:0,input:{build:{id:'1213'},items:[{item:{id:'123',main:1}}],sets:{}}}]
]) assert.equal(validators.get(name)(bad),false,name);
console.log('11 combat and guide negative mutations OK');
if(process.env.STAR_TEST_GUIDE_HTTP==='1')require('./guide-http.cjs')(validate).catch(e=>{console.error(e);process.exitCode=1});
