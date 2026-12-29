// Change only the disposable CI checkout. No commits, refs or releases here.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');

function parts(value) {
  assert(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(value), 'Expected X.Y.Z');
  const numbers = value.split('.').map(Number);
  assert(numbers.every(n => n <= 65535), 'Windows version component out of range');
  return numbers;
}
function version({latest, channel, target, run, attempt}) {
  const previous = parts(latest);
  if (channel === 'stable') assert(target, 'Missing release version');
  const base = target || `${previous[0]}.${previous[1] + 1}.0`;
  const next = parts(base);
  const delta = next.map((n,i) => n - previous[i]).find(n => n !== 0);
  assert(delta > 0, 'Version must be newer than the latest release');
  if (channel === 'stable') return base;
  assert(['dev','rc'].includes(channel), 'Unknown build channel');
  for (const n of [run, attempt]) assert(/^[1-9]\d*$/.test(n), 'Invalid Actions counter');
  return `${base}-${channel}.${run}${attempt === '1' ? '' : '.' + attempt}`;
}
function prepare(root, build) {
  const value = version(build);
  const file = name => path.join(root, name);
  const read = name => fs.readFileSync(file(name), 'utf8');
  const config = JSON.parse(read('tauri.conf.json'));
  const original = config.version;
  parts(original);
  const manifest = read('Cargo.toml');
  const lock = read('Cargo.lock');
  const before = `version = "${original}"`;
  const after = `version = "${value}"`;
  const entry = `name = "taibusi"\n${before}`;
  assert(manifest.startsWith(`[package]\n${entry}\n`) && lock.split(entry).length === 2, 'Desktop versions disagree');
  config.version = value;
  if (build.channel !== 'stable') {
    config.identifier += '.' + build.channel;
    config.productName += ' ' + build.channel.toUpperCase();
  }
  fs.writeFileSync(file('Cargo.toml'), manifest.replace(before, after));
  fs.writeFileSync(file('Cargo.lock'), lock.replace(entry, entry.replace(before, after)));
  fs.writeFileSync(file('tauri.conf.json'), JSON.stringify(config,null,2) + '\n');
  return value;
}
if (require.main === module) {
  const e = process.env;
  assert(e.GITHUB_ACTIONS === 'true' && e.GITHUB_OUTPUT, 'Only run inside Actions');
  const value = prepare(__dirname, {latest:e.LATEST, channel:e.CHANNEL, target:e.TARGET_VERSION,
    run:e.GITHUB_RUN_NUMBER, attempt:e.GITHUB_RUN_ATTEMPT});
  fs.appendFileSync(e.GITHUB_OUTPUT, `version=${value}\n`);
  console.log(`Windows desktop ${value}`);
}
module.exports = {version, prepare};
