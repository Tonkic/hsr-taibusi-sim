"""Check llmdoc navigation, source references and HTTP paths without a server."""

import argparse
import json
import re
import shutil
import subprocess
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / 'llmdoc'
HOME = DOCS / 'start.mdx'
REFERENCE = DOCS / 'reference/api.mdx'
ENTRY = ROOT / 'README.md'
INSTRUCTIONS = ROOT / 'AGENTS.md'
SOURCE_TYPES = {'.rs', '.ts', '.js', '.mjs', '.cjs', '.py', '.svelte', '.css', '.html', '.cmd'}


def read(path):
    return path.read_text(encoding='utf-8-sig')


def project_files():
    # Include new files before staging. Deleted files may still be in the index.
    names = subprocess.check_output([
        'git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard',
        '--', ':!data/**',
    ], cwd=ROOT).decode('utf-8')
    return {name for name in names.split('\0') if name and (ROOT / name).is_file()}


def pages(names, errors):
    files = set()
    for name in sorted(names):
        path = ROOT / name
        if path.suffix.lower() not in ('.md', '.mdx') or path in (ENTRY, INSTRUCTIONS):
            continue
        if path.suffix != '.mdx' or DOCS not in (path.parent, path.parent.parent):
            errors.append(f'{name}: put documentation in llmdoc/ or one topic directory')
        else:
            files.add(path)
    return files


def parse(path, errors):
    anchors, links, refs = set(), [], []
    metadata = path.suffix == '.mdx'
    fence = None
    titles = previous = 0
    for n, line in enumerate(read(path).splitlines(), 1):
        if metadata:
            if n == 1 and line != '---':
                errors.append(f'{path.relative_to(ROOT)}: missing YAML header')
                metadata = False
            else:
                if n > 1 and line == '---':
                    metadata = False
                continue
        text = line.lstrip()
        if fence:
            if text.startswith(fence) and not text.strip().strip(fence[0]):
                fence = None
            continue
        opening = re.match(r'(`{3,}|~{3,})', text)
        if opening:
            fence = opening[1]
            continue
        heading = re.match(r'^(#{1,6})\s+(.+)', text)
        if heading:
            level = len(heading[1])
            titles += level == 1
            if level > previous + 1:
                errors.append(f'{path.relative_to(ROOT)}:{n}: skipped heading level')
            previous = level
            slug = re.sub(r'[^\w -]', '', heading[2].strip().lower()).replace(' ', '-')
            anchor, suffix = slug, 0
            while anchor in anchors:
                suffix += 1
                anchor = f'{slug}-{suffix}'
            anchors.add(anchor)
        # Ignore inline examples such as the CodeRef template in maintenance.mdx.
        text = re.sub(r'(`+).*?\1', '', text)
        for tag in re.findall(r'<CodeRef\b[^>]*>', text):
            attrs = dict(re.findall(r'(\w+)="([^"]+)"', tag))
            name = attrs.get('path', '')
            target = (ROOT / name).resolve()
            if Path(name).anchor or not target.is_relative_to(ROOT) or not target.is_file():
                errors.append(f'{path.relative_to(ROOT)}:{n}: bad CodeRef {tag}')
                continue
            symbol = attrs.get('symbol')
            if symbol and not re.search(rf'(?<!\w){re.escape(symbol)}(?!\w)', read(target)):
                errors.append(f'{path.relative_to(ROOT)}:{n}: missing {symbol} in {name}')
            refs.append(target)
        # Project convention: relative inline links, no nested parentheses.
        for raw in re.findall(r'\]\((<[^>]+>|[^\s)]+)\)', text):
            url = urlsplit(raw.strip('<>'))
            if not url.scheme and not url.netloc:
                target = (path.parent / unquote(url.path)).resolve() if url.path else path
                links.append((n, raw, target, unquote(url.fragment)))
    if titles != 1 or fence:
        errors.append(f'{path.relative_to(ROOT)}: expected one H1 and closed code fences')
    return anchors, links, refs


def check_links(files, errors):
    docs = {path: parse(path, errors) for path in sorted(files | {ENTRY, INSTRUCTIONS})}
    if HOME not in {dest for _, _, dest, _ in docs[INSTRUCTIONS][1]}:
        errors.append('AGENTS.md must point to llmdoc/start.mdx')
    if [dest for _, _, dest, _ in docs[ENTRY][1]] != [HOME]:
        errors.append('README.md must link only to llmdoc/start.mdx')
    count = 0
    for path, (_, links, _) in docs.items():
        for n, raw, target, anchor in links:
            count += 1
            if not target.is_relative_to(ROOT) or not target.exists():
                errors.append(f'{path.relative_to(ROOT)}:{n}: bad local path {raw}')
            elif anchor and target in docs and anchor not in docs[target][0]:
                errors.append(f'{path.relative_to(ROOT)}:{n}: bad heading {raw}')
    seen, pending = set(), [HOME]
    while pending:
        path = pending.pop()
        if path not in seen and path in docs:
            seen.add(path)
            pending.extend(dest for _, _, dest, _ in docs[path][1] if dest in files)
    for path in sorted(files - seen):
        errors.append(f'{path.relative_to(ROOT)}: unreachable from llmdoc/start.mdx')
    refs = [target for _, _, targets in docs.values() for target in targets]
    print(f'llmdoc: {len(seen)}/{len(files)} reachable; {count} local links; '
          f'{len(refs)} CodeRefs to {len(set(refs))} files')


def check_routes(errors):
    spec = json.loads(read(ROOT / 'contracts/v1/openapi.json'))
    contract = {p for p, ops in spec['paths'].items() if 'post' in ops}
    server = read(ROOT / 'crates/server/src/main.rs')
    routes = set(re.findall(r'^\s*"(/[^"\s]+)"\s*=>\s*Route::', server, re.M))
    center = read(ROOT / 'crates/infrastructure/src/sync/center.rs')
    fields = center.partition('fn fields(')[2].partition('_ => return None')[0]
    routes.update(re.findall(r'"(/data/[^"\s]+)"', fields))
    bridge = read(ROOT / 'frontend/dev/bridge.ts')
    allowed = re.search(r'const paths\s*=\s*new Set\(\[(.*?)\]', bridge, re.S)
    proxy = set(re.findall(r'''['"](/[^'"\s]+)['"]''', allowed[1])) if allowed else set()

    def table_routes(text):
        return {p for row in text.splitlines() if row.startswith('|')
                for p in re.findall(r'`(/[^`\s]+)`', row)}

    reference = read(REFERENCE)
    public, _, rest = reference.partition('## 源码扩展')

    listed = table_routes(public)
    extensions = table_routes(rest.partition('## 导入攻略')[0])
    get_paths = {p for p, ops in spec['paths'].items() if 'get' in ops}
    downloads = public.partition('## 资料与样例下载')[2]
    listed_get = set(re.findall(r'`(/[^`\s]+)`', downloads))
    version = spec['info']['version']
    expected_spec = listed | extensions
    if not listed or not extensions or extensions & listed:
        errors.append('Expected distinct base and extension route tables in llmdoc/reference/api.mdx')
    for name, actual, expected in [('GET reference vs OpenAPI', listed_get, get_paths),
                                   ('POST OpenAPI vs reference', contract, expected_spec),
                                   ('Rust vs reference', routes, listed | extensions)]:
        if actual != expected:
            errors.append(f'{name}: missing {sorted(expected-actual)}, extra {sorted(actual-expected)}')
    if proxy != contract:
        errors.append(f'Proxy: missing {sorted(contract-proxy)}, outside contract {sorted(proxy-contract)}')
    print(f'GET: reference {len(listed_get)}, OpenAPI {len(get_paths)}')
    print(f'POST: Rust {len(routes)}, OpenAPI {version}: {len(contract)}, proxy {len(proxy)}; '
          f'outside contract: {sorted(routes-contract)}, not proxied: {sorted(routes-proxy)}')


def batches(sources):
    # Leave room for npm.cmd arguments under the Windows command length limit.
    batch, size = [], 0
    for name in sources:
        if batch and size + len(name) > 6000:
            yield batch
            batch, size = [], 0
        batch.append(name)
        size += len(name) + 3
    if batch:
        yield batch


def check_knowledge(names, errors):
    npm = shutil.which('npm.cmd') or shutil.which('npm')
    if not npm:
        errors.append('Full checks require npm and a cached @tokenroll/llmdoc@3.9.0')
        return
    cmd = [npm, 'exec', '--yes', '--offline', '--ignore-scripts',
           '--package=@tokenroll/llmdoc@3.9.0', '--', 'llmdoc']
    for action in ('validate', 'eval'):
        result = subprocess.run([*cmd, action], cwd=ROOT, stdout=subprocess.PIPE, encoding='utf-8')
        if result.returncode:
            errors.append(f'llmdoc {action} failed: {result.stdout.strip()}')
            return
        print(result.stdout.partition('\n')[0] if action == 'eval' else result.stdout.strip())

    # Use the CLI's own glob and relation semantics, not a second YAML parser.
    sources = sorted(name for name in names if Path(name).suffix.lower() in SOURCE_TYPES)
    missing = set()
    for batch in batches(sources):
        for name in batch:
            if not re.fullmatch(r'[\w./ +@-]+', name) or name.startswith('-'):
                errors.append(f'Cannot safely pass source path to npm: {name!r}')
                return
        result = subprocess.run([*cmd, '--json', 'context', '--files', *batch],
                                cwd=ROOT, stdout=subprocess.PIPE, encoding='utf-8')
        if result.returncode:
            errors.append(f'llmdoc context failed: {result.stdout.strip()}')
            return
        missing.update(json.loads(result.stdout)['unmappedFiles'])
    print(f'Source mapping: {len(sources)-len(missing)}/{len(sources)}')
    errors.extend(f'Unmapped source: {name}' for name in sorted(missing))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--full', action='store_true', help='also validate, evaluate and check source mappings offline')
    args = parser.parse_args()
    errors = []
    names = project_files()
    files = pages(names, errors)
    if not ENTRY.is_file() or not INSTRUCTIONS.is_file() or not {HOME, REFERENCE} <= files:
        raise SystemExit('Missing README.md, AGENTS.md, llmdoc/start.mdx or llmdoc/reference/api.mdx')
    check_links(files, errors)
    check_routes(errors)
    if args.full:
        check_knowledge(names, errors)
    if errors:
        raise SystemExit('\n'.join(errors))


if __name__ == '__main__':
    main()
