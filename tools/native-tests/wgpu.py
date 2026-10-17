"""GPU smoke check for the optional wgpu binary; requires Python Pillow.

Run after building nelinka-wgpu in release mode. --window additionally checks
native X11 input using xdotool, targeting only the window started by this test.
All documents/replays are disposable; no authored level or campaign save is used.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
from PIL import Image, ImageChops

parser = argparse.ArgumentParser()
parser.add_argument('--window', action='store_true')
args = parser.parse_args()
repo = Path(__file__).resolve().parents[2]
binary = repo / 'target/release/nelinka-wgpu'
fixture = dict(version=5, name='GPU smoke', spawn=[100, 448], exit=[600, 448],
               surfaces=[dict(id=1, a=[-100, 448], b=[900, 448], depth=100,
                              material='grass', one_way=False)],
               treats=[dict(id=2, position=[250, 480])], objects=[], layers={})

with tempfile.TemporaryDirectory(prefix='nelinka-wgpu-test-') as directory:
    root = Path(directory)
    level = root / 'level.json'

    def render(name, document, replay=None):
        level.write_text(json.dumps(document))
        original = level.read_bytes()
        command = [str(binary), '--level', str(level), '--headless', str(root / f'{name}.png')]
        if replay is not None:
            path = root / 'replay.json'
            path.write_text(json.dumps(replay))
            command += ['--replay', str(path)]
        result = subprocess.run(command, check=True, capture_output=True, text=True, timeout=60)
        assert level.read_bytes() == original, 'Playtest modified authored input'
        image = Image.open(root / f'{name}.png').convert('RGBA')
        state = next((json.loads(line.removeprefix('Playtest result: '))
                      for line in result.stderr.splitlines() if line.startswith('Playtest result: ')), None)
        return image, state

    fixture['layers'] = {'2': -10}
    behind, _ = render('behind', fixture)
    fixture['layers'] = {'2': 10}
    front, _ = render('front', fixture)
    fixture['layers'] = {}
    fixture['treats'] = []
    empty, _ = render('no-treat', fixture)
    assert ImageChops.difference(behind, empty).convert('RGB').getbbox() is None, 'Buried treat leaked through terrain'
    assert ImageChops.difference(front, empty).convert('RGB').getbbox() is not None, 'Foreground treat hidden by terrain'

    # Cross the initial 64-instance capacity, then shrink after real pickups.
    fixture['treats'] = [dict(id=i+2, position=[300, 426]) for i in range(90)]
    _, state = render('completed', fixture, [{}]*10 + [dict(direction=1)]*180)
    assert state['won'] and state['treats'] == 90, state
    assert state['respawns'] == 0, state
    _, again = render('completed-again', fixture, [{}]*10 + [dict(direction=1)]*180)
    assert state == again, 'Replay was not deterministic'
    fixture['treats'] = []
    _, jump = render('jump', fixture, [{}]*10 + [dict(jump=True)]*10)
    assert jump['position'][1] < 400, jump
    assert jump['time'] < 0.35, jump

    rejected = subprocess.run([str(binary), '--chapter', '1', '--play'], capture_output=True, text=True, timeout=30)
    assert rejected.returncode != 0 and 'view-only' in rejected.stderr
    print('PASS: GPU layer occlusion, sprite-buffer growth/shrink, pickups, completion, jumping, deterministic replay, isolated documents')

    if args.window:
        level.write_text(json.dumps(fixture))
        env = os.environ.copy()
        env.pop('WAYLAND_DISPLAY', None)
        log = open(root / 'window.log', 'w+')
        app = subprocess.Popen([str(binary), '--level', str(level)], env=env, stdout=log, stderr=log)
        try:
            def run(*command):
                return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()

            window = ''
            for _ in range(100):
                found = subprocess.run(['xdotool', 'search', '--pid', str(app.pid)], capture_output=True, text=True).stdout.splitlines()
                if found:
                    window = found[0]
                    break
                if app.poll() is not None:
                    log.flush(); log.seek(0)
                    raise AssertionError(log.read())
                time.sleep(.1)
            assert window, 'No test window'
            run('xdotool', 'windowactivate', '--sync', window)

            def title_contains(text):
                for _ in range(50):
                    title = run('xdotool', 'getwindowname', window)
                    if text in title:
                        return
                    time.sleep(.1)
                log.flush(); log.seek(0)
                print(log.read()[-10000:])
                raise AssertionError(f'Expected {text!r}, got {title!r}')

            def key(name):
                run('xdotool', 'key', '--window', window, name)

            title_contains('Tab plays')
            key('Tab'); title_contains('Playing')
            key('p'); title_contains('Paused')
            key('p'); title_contains('Playing')
            key('r'); title_contains('Playing')
            run('xdotool', 'windowsize', window, '960', '600')
            # Keep one XTest connection alive for the entire held-key gesture,
            # after explicitly focusing our own window.
            run('xdotool', 'windowactivate', '--sync', window)
            try:
                run('xdotool', 'keydown', 'Right', 'sleep', '2', 'keyup', 'Right')
                title_contains('Home reached!')
            finally:
                run('xdotool', 'keyup', 'Right')
            key('r'); title_contains('Playing')
            key('Tab'); title_contains('Tab plays')
            key('Escape')
            assert app.wait(timeout=10) == 0
            print('PASS: native movement/completion, play/view, pause/resume, restart, resize and close input')
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=10)
            log.close()
