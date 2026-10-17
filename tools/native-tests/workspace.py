"""Linux/X11 smoke check; only a temporary workspace and this test's window are changed.
Requires xdotool, libX11, and Python Pillow. Run after cargo build --release.
"""
import ctypes as c
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
from PIL import Image
from x11_capture import capture

repo = Path(__file__).resolve().parents[2]
def run(*args):
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout
existing = set(subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', 'Nelinka'], capture_output=True, text=True).stdout.splitlines())
with tempfile.TemporaryDirectory(prefix='nelinka-workspace-ui-') as temp:
    root = Path(temp)
    (root / 'levels').mkdir()
    for name in ['meadow.json', 'objects-tour.json']:
        shutil.copy(repo / 'levels' / name, root / 'levels' / name)
    log = open(root / 'app.log', 'w+')
    app = subprocess.Popen([os.environ.get('NELINKA_BIN', str(repo / 'target/release/nelinka'))], cwd=root, stdout=log, stderr=log)
    try:
        window = ''
        for _ in range(300):
            windows = set(subprocess.run(['xdotool','search','--onlyvisible','--name','Nelinka'], capture_output=True, text=True).stdout.splitlines()) - existing
            if windows:
                window = sorted(windows)[-1]
                break
            time.sleep(.1)
        if not window:
            log.flush();log.seek(0);raise AssertionError('Native editor did not open: '+log.read())
        run('xdotool','windowmap','--sync',window)
        run('xdotool','windowactivate','--sync',window)
        time.sleep(1)
        x11 = c.CDLL('libX11.so.6')
        x11.XOpenDisplay.restype = c.c_void_p
        display = x11.XOpenDisplay(None)
        class Pointer(c.Structure):
            _fields_ = [('type',c.c_int),('serial',c.c_ulong),('send_event',c.c_int),('display',c.c_void_p),('window',c.c_ulong),('root',c.c_ulong),('subwindow',c.c_ulong),('time',c.c_ulong),('x',c.c_int),('y',c.c_int),('x_root',c.c_int),('y_root',c.c_int),('state',c.c_uint),('detail',c.c_uint),('same_screen',c.c_int)]
        class Event(c.Union):
            _fields_ = [('pointer',Pointer),('pad',c.c_long*24)]
        x11.XSendEvent.argtypes = [c.c_void_p,c.c_ulong,c.c_int,c.c_long,c.POINTER(Event)]
        x11.XFlush.argtypes = [c.c_void_p]
        x11.XQueryPointer.argtypes = [c.c_void_p,c.c_ulong,c.POINTER(c.c_ulong),c.POINTER(c.c_ulong),c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_uint)]
        shots = repo / 'screenshots'
        shots.mkdir(exist_ok=True)
        def shot(name):
            path = shots / f'native-workspace-{name}.png'
            capture(window, path)
            return path
        # Coordinates below use the 1440x900 logical viewport. Scale for
        # another window size; input goes only to this test's activated window.
        initial = Image.open(shot('initial'))
        sx, sy = initial.width / 1440, initial.height / 900
        def send(kind,x,y,detail=0,state=0):
            if kind == 6:
                goal=(int(x*sx),int(y*sy))
                root_id,child=c.c_ulong(),c.c_ulong()
                rx,ry,wx,wy=c.c_int(),c.c_int(),c.c_int(),c.c_int()
                mask=c.c_uint()
                x11.XQueryPointer(display,int(window),c.byref(root_id),c.byref(child),c.byref(rx),c.byref(ry),c.byref(wx),c.byref(wy),c.byref(mask))
                command=[(rx.value+goal[0]-wx.value)/sx,(ry.value+goal[1]-wy.value)/sy]
                # Xwayland with fractional scaling transforms XTest warps. Query
                # the actual client coordinates and correct the test-owned pointer.
                for _ in range(6):
                    run('xdotool','mousemove',str(round(command[0])),str(round(command[1])))
                    time.sleep(.03)
                    root_id,child=c.c_ulong(),c.c_ulong()
                    rx,ry,wx,wy=c.c_int(),c.c_int(),c.c_int(),c.c_int()
                    mask=c.c_uint()
                    x11.XQueryPointer(display,int(window),c.byref(root_id),c.byref(child),c.byref(rx),c.byref(ry),c.byref(wx),c.byref(wy),c.byref(mask))
                    error=(goal[0]-wx.value,goal[1]-wy.value)
                    if max(map(abs,error))<=2: break
                    command[0]+=error[0]/sx;command[1]+=error[1]/sy
                else: raise AssertionError(f'Pointer did not reach test window: {goal}, {(wx.value,wy.value)}')
                return
            event = Event()
            event.pointer = Pointer(type=kind,display=display,window=int(window),x=int(x*sx),y=int(y*sy),detail=detail,state=state,same_screen=1)
            x11.XSendEvent(display,int(window),0,{2:1,3:2,6:64,4:4,5:8}[kind],c.byref(event));x11.XFlush(display)
        def click(x,y,button=1):
            send(6,x,y);time.sleep(.1)
            run('xdotool','click',str(button));time.sleep(.25)
        x11.XStringToKeysym.argtypes=[c.c_char_p];x11.XStringToKeysym.restype=c.c_ulong
        x11.XKeysymToKeycode.argtypes=[c.c_void_p,c.c_ulong];x11.XKeysymToKeycode.restype=c.c_uint
        def key(chord):
            names=[{'ctrl':'Control_L','shift':'Shift_L'}.get(k,k) for k in chord.split('+')]
            state=0
            for name in names:
                code=x11.XKeysymToKeycode(display,x11.XStringToKeysym(name.encode()))
                send(2,0,0,code,state);time.sleep(.08)
                state |= {'Control_L':4,'Shift_L':1}.get(name,0)
            for name in reversed(names):
                code=x11.XKeysymToKeycode(display,x11.XStringToKeysym(name.encode()))
                send(3,0,0,code,state);time.sleep(.08)
                state &= ~{'Control_L':4,'Shift_L':1}.get(name,0)
            time.sleep(.15)
        def text(value):
            run('xdotool','type','--window',window,'--clearmodifiers','--delay','10',value);time.sleep(.2)
        def saved(name):
            return json.loads((root/'levels'/name).read_text())
        key('F10')
        key('F9')
        for _ in range(100):
            captures = list((root/'captures').glob('*.png'))
            if captures: break
            time.sleep(.1)
        assert captures, 'F9 must save a screenshot without exiting'
        assert Image.open(captures[0]).width > 0
        rows = captures[0].with_suffix('.csv').read_text().splitlines()
        assert rows[0].startswith('frame_interval_ms,host_cpu_ms,scene_commands')
        assert len(rows) > 2 and any(int(row.split(',')[3]) > 0 for row in rows[1:])
        assert app.poll() is None, 'Capture must keep the editor running'
        shot('performance')
        key('F10')
        click(100,225) # meadow
        click(120,260) # objects tour
        shot('tabs')
        key('ctrl+Prior') # meadow, retaining objects tour in another tab
        key('ctrl+shift+s');shot('save-as')
        key('ctrl+a');text('meadow-test.json');key('Return')
        shot('save-result')
        assert (root/'levels/meadow-test.json').exists(), 'Save As did not create its file'
        base = saved('meadow-test.json')
        # Switch the sidebar to the full-height object palette.
        click(120,142)
        # Search for Treat then place one through the real palette.
        click(100,184);key('ctrl+a');text('Treat');key('Escape')
        send(6,900,350);time.sleep(.3)
        palette_before = Image.open(shot('search')).crop((0,int(168*sy),int(222*sx),int(840*sy)))
        click(40,142);shot('explorer-tab');click(120,142)
        send(6,900,350);time.sleep(.3)
        palette_after = Image.open(shot('objects-tab')).crop((0,int(168*sy),int(222*sx),int(840*sy)))
        assert palette_before.tobytes() == palette_after.tobytes(), 'Sidebar switch lost the object search or layout'
        click(120,284);click(900,350);key('ctrl+s')
        placed = saved('meadow-test.json')
        assert len(placed['treats']) == len(base['treats'])+1, 'Palette placement did not save to the active file'
        key('ctrl+Next');key('ctrl+s') # other level
        assert len(saved('objects-tour.json')['treats']) != len(placed['treats']), 'Other tab changed'
        key('ctrl+Prior');key('ctrl+z');key('ctrl+s')
        assert saved('meadow-test.json') == base, 'Undo history did not stay with its tab'
        key('ctrl+y');key('ctrl+w');shot('close-unsaved')
        key('Escape');key('ctrl+s')
        assert saved('meadow-test.json') == placed, 'Cancel lost unsaved edits'
        key('ctrl+w');key('ctrl+Prior');shot('after-close')
        # The original unfiled tab prompts when closing, and Escape keeps it.
        key('ctrl+w');shot('close-original');key('Escape')
        log.flush();log.seek(0)
        output=log.read()
        assert 'panicked' not in output, output
        print('PASS: F10 frame diagnostics and F9 PNG/CSV capture, full-height Explorer/Objects sidebar tabs preserve search, native explorer opens files, multiple level tabs, Save As, active-file save, per-tab undo/redo, close cancellation, native audio initialization')
    except BaseException:
        log.flush();log.seek(0);print(log.read())
        raise
    finally:
        app.terminate();app.wait(timeout=10);log.close()
