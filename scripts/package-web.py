#!/usr/bin/env python3
"""Package a built WASM release for another repository; never deploy it."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

root = Path(__file__).resolve().parent.parent
subprocess.run(['git', 'diff', '--exit-code', 'HEAD', '--'], cwd=root, check=True, stdout=subprocess.DEVNULL)
commit = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip()
# Build from this exact committed checkout so a manifest cannot label stale WASM.
subprocess.run(['bash', 'scripts/build-web.sh'], cwd=root, check=True)
release = root / 'dist' / 'release'
if release.exists():
    shutil.rmtree(release)
release.mkdir()
for name in ['nelinka.js', 'nelinka_bg.wasm', 'nelinka_bg.wasm.gz', 'loader.js', 'shared.css', 'storage.js', 'player.js', 'player.css', 'nelinka-actions.png', 'meadow-objects-v2.png', 'nelinka-bark.wav', 'AUDIO.txt', 'LICENSE-APACHE', 'LICENSE-MIT', 'THIRD_PARTY.md']:
    shutil.copy2(root / 'dist' / name, release / name)
shutil.copytree(root / 'dist' / 'snippets', release / 'snippets')
shutil.copy2(root / 'web' / 'player.html', release / 'index.html')
shutil.copy2(root / 'web' / 'index.html', release / 'workshop.html')
# The website keeps a stable entry URL. Version asset requests so a browser
# cannot combine cached files from the previous release with the new index.
for name in ['index.html', 'workshop.html']:
    page = release / name
    html = page.read_text()
    if name == 'index.html':
        html = html.replace('href="index.html"', 'href="workshop.html"')
    if name == 'workshop.html':
        html = html.replace('data-player="player.html"', 'data-player="index.html"')
    for asset in ['nelinka.js', 'loader.js', 'shared.css', 'storage.js', 'player.js', 'player.css']:
        html = html.replace(asset, f'{asset}?v={commit[:12]}')
    page.write_text(html)
# The generated module loads WASM and inline bridge modules using relative URLs.
# Version those imports too, so the whole artifact advances as one release.
loader = release / 'nelinka.js'
source = loader.read_text().replace('nelinka_bg.wasm', f'nelinka_bg.wasm?v={commit[:12]}')
for snippet in (release / 'snippets').rglob('*.js'):
    name = snippet.relative_to(release).as_posix()
    # Only ES module specifiers are URLs. The same strings also appear as
    # WebAssembly import-object keys, which must match the compiled module.
    source = ''.join(
        line.replace(name, f'{name}?v={commit[:12]}')
        if line.startswith('import ') else line
        for line in source.splitlines(keepends=True)
    )
loader.write_text(source)
credits = release / 'credits'
credits.mkdir()
for pattern in ['*PROVENANCE.txt', '*LICENSE*', 'CREDITS.md']:
    for source in (root / 'assets').glob(pattern):
        shutil.copy2(source, credits / source.name)
shutil.copy2(root / 'levels' / 'README.md', credits / 'LEVELS.md')
# Foley is embedded in WASM; keep its input/output manifest and original notice.
(credits / 'audio').mkdir()
for name in ['sources.json', 'KENNEY-LICENSE.txt']:
    shutil.copy2(root / 'assets' / 'audio' / name, credits / 'audio' / name)
manifest = {'repository': 'https://github.com/filipkunc/Nelinka', 'commit': commit, 'chapters': json.loads((root / 'levels' / 'campaign.json').read_text()), 'sha256': {str(p.relative_to(release)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(release.rglob('*')) if p.is_file()}}
(release / 'release.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n')
print(f'Release {commit[:12]}: {release}')
