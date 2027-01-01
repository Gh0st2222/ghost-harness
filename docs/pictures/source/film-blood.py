"""Films the first clip of the README, a team at work and the four looks from the window in Blood, on a hidden desktop. From the project folder:
   python docs/pictures/source/film-blood.py <folder with ghost-ui.exe, ghost-bridge.exe and fonts> target/film
   python docs/pictures/source/cut.py target/film docs/pictures
The folder shows in the address bar, so not one with your name in it."""
import ctypes as C, ctypes.wintypes as W, json, os, shutil, subprocess, sys, threading, time
from pathlib import Path
from PIL import Image
app, film = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
here, port = Path(__file__).resolve().parent, 9891
home, project = film / 'home', film / 'tide-clock'
# Git writes its files so that they can't be deleted without a word.
def force(do, path, _): os.chmod(path, 0o600); do(path)
for d in (home, project, *(film / 'film' / n for n in ('build', 'team', 'themes'))):
    if d.exists(): shutil.rmtree(d, onexc=force)
    d.mkdir(parents=True)
tide = (here / 'tide.js').read_text(encoding='utf-8').replace('min, and 50 minutes later each day.', 'min.').replace('tides(day) {\n  const high = (FIRST_HIGH + day * 0.84) % PERIOD;', 'tides() {\n  const high = FIRST_HIGH;')
(project / 'tide.js').write_text(tide, encoding='utf-8', newline='\n')
(project / 'README.md').write_text('# Tide clock\n\nShows high and low water for one harbour. `tide.js` has the times.\n', encoding='utf-8', newline='\n')
for a in (['init', '-q', '-b', 'main'], ['config', 'user.name', 'Demo'], ['config', 'user.email', 'demo@example.invalid'], ['config', 'core.autocrlf', 'false'], ['add', '.'], ['commit', '-qm', 'Start']): subprocess.run(['git', *a], cwd=project, check=True)
def settings(**more): (home / 'settings.json').write_text(json.dumps({'notify': False, 'updates': False, 'recent_projects': [str(project)], **more}), encoding='utf-8')
settings()
model = subprocess.Popen(['node', 'tests/fake-model.mjs', str(port)], env={**os.environ, 'FAKE_DELAY': '14', 'FAKE_SCENES': (here / 'scenes.mjs').as_uri()})
team = subprocess.Popen(['node', 'tests/fake-team.mjs', str(port + 1)], env={**os.environ, 'PLAN': str(here / 'team.json'), 'PACE': '5'})
base = f'http://127.0.0.1:{port}'
os.environ.update(GHOST_HOME=str(home), GHOST_QUIET='1', GHOST_YOUR_BROWSER='none', GHOST_API_KEY='test-key', GHOST_BASE_URL=base, GHOST_SEARCH_URL=base + '/web', GHOST_PRO_URL=base + '/pro')

u, k, g = (C.WinDLL(n, use_last_error=True) for n in ('user32', 'kernel32', 'gdi32'))
H, I, P = C.c_void_p, C.c_int, C.c_void_p
u.CreateDesktopW.restype = H; u.CreateDesktopW.argtypes = [W.LPCWSTR, P, P, W.DWORD, W.DWORD, P]; u.SetThreadDesktop.argtypes = [H]
u.GetDC.restype = H; u.GetDC.argtypes = [H]; u.ReleaseDC.argtypes = [H, H]; u.PrintWindow.argtypes = [H, H, W.UINT]; u.PostMessageW.argtypes = [H, W.UINT, C.c_size_t, C.c_ssize_t]
g.CreateCompatibleDC.restype = H; g.CreateCompatibleDC.argtypes = [H]; g.CreateCompatibleBitmap.restype = H; g.CreateCompatibleBitmap.argtypes = [H, I, I]; g.SelectObject.argtypes = [H, H]; g.GetDIBits.argtypes = [H, H, W.UINT, W.UINT, P, P, W.UINT]; g.DeleteObject.argtypes = [H]; g.DeleteDC.argtypes = [H]
u.SetWindowPos.argtypes = [H, H, I, I, I, I, W.UINT]; u.GetClientRect.argtypes = [H, P]; u.GetWindowThreadProcessId.argtypes = [H, P]; u.IsWindowVisible.argtypes = [H]
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
name = f'ghostfilm{os.getpid()}'
desk = u.CreateDesktopW(name, None, None, 0, 0x10000000, None); assert desk and u.SetThreadDesktop(desk)
class SI(C.Structure): _fields_ = [('cb', W.DWORD), ('r', W.LPWSTR), ('desk', W.LPWSTR), ('title', W.LPWSTR)] + [(n, W.DWORD) for n in 'x y xs ys xc yc fa fl'.split()] + [('sw', W.WORD), ('r2', W.WORD), ('pr', P), ('i', H), ('o', H), ('e', H)]
class PI(C.Structure): _fields_ = [('p', H), ('t', H), ('pid', W.DWORD), ('tid', W.DWORD)]
si, pi, exe = SI(desk=name), PI(), str(app / 'ghost-ui.exe'); si.cb = C.sizeof(SI)
h = None
k.CreateProcessW.argtypes = [W.LPCWSTR, W.LPWSTR, P, P, W.BOOL, W.DWORD, P, W.LPCWSTR, P, P]; k.TerminateProcess.argtypes = [H, W.UINT]
found = []
@C.WINFUNCTYPE(W.BOOL, H, W.LPARAM)
def each(h, _):
    p = W.DWORD(); u.GetWindowThreadProcessId(h, C.byref(p))
    if p.value == pi.pid and u.IsWindowVisible(h): found.append(h)
    return True
def start(w=1200, t=690):
    global h
    found.clear(); assert k.CreateProcessW(exe, C.create_unicode_buffer(f'"{exe}"'), None, None, False, 0, None, str(app), C.byref(si), C.byref(pi))
    while not found: time.sleep(.02); u.EnumDesktopWindows(H(desk), each, 0)
    h = found[0]; u.SetWindowPos(h, None, 0, 0, w, t, 6); time.sleep(1.5)
def close(): u.PostMessageW(h, 0x10, 0, 0); time.sleep(1.5); k.TerminateProcess(pi.p, 0)

def picture():
    r = W.RECT(); u.GetClientRect(h, C.byref(r)); w, t = r.right, r.bottom; dc = u.GetDC(h); m = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, w, t); g.SelectObject(m, b); u.PrintWindow(h, m, 3)
    head, buf = (C.c_uint32 * 10)(40, w, (-t) & 0xffffffff, 1 | 32 << 16), C.create_string_buffer(w * t * 4); g.GetDIBits(m, b, 0, t, buf, head, 0); g.DeleteObject(b); g.DeleteDC(m); u.ReleaseDC(h, dc)
    return Image.frombuffer('RGB', (w, t), buf, 'raw', 'BGRX', 0, 1)
def key(v): u.PostMessageW(h, 0x100, v, 1); time.sleep(.02); u.PostMessageW(h, 0x101, v, 1)
def write(t, each=.013):
    for c in t: u.PostMessageW(h, 0x102, ord(c), 1); time.sleep(each)
def log(): return '\n'.join(p.read_text(encoding='utf-8') for p in (home / 'sessions').glob('*/log.jsonl')) if (home / 'sessions').is_dir() else ''
def until(t, s=60):
    end = time.time() + s
    while t not in log():
        assert time.time() < end, t
        time.sleep(.1)
def ask(t): write(t, .002); time.sleep(.2); key(13)
def click(x, y, away=True):
    at = y << 16 | x; u.PostMessageW(h, 0x200, 0, at); time.sleep(.05); u.PostMessageW(h, 0x201, 1, at); time.sleep(.05); u.PostMessageW(h, 0x202, 0, at)
    if away: u.PostMessageW(h, 0x200, 0, 560 << 16 | 1190)
def fresh(): click(120, NEW); time.sleep(.7)

on, NEW = True, 108
def roll(name):
    # A thread sees the windows of its own desktop.
    u.SetThreadDesktop(desk); t0 = time.time()
    while on: at = round((time.time() - t0) * 1000); picture().save(film / 'film' / name / f'{at:06}.jpg', quality=95, subsampling=0); time.sleep(.03)
try:
    start(); ask('Sort the invoices in this folder by customer and month'); until('All 48'); time.sleep(1); fresh()
    ask('Why does the export test fail at night?'); until('UTC'); time.sleep(1); fresh()
    camera = threading.Thread(target=roll, args=['build']); camera.start(); time.sleep(.7)
    write('Build a tide clock for our harbour. One page, today and tomorrow, no libraries.'); time.sleep(.35); key(13)
    until('The tide clock is ready'); time.sleep(3.2); on = False; camera.join()
    # The same chat in each look, which a new start opens with.
    for i, look in enumerate(('blood', 'graphite', 'paper', 'glass')):
        close(); settings(theme=look, looks=1); start(); click(120, 184 if look == 'blood' else 176); time.sleep(1.2); picture().save(film / 'film' / 'themes' / f'{i * 1440:06}.jpg', quality=95, subsampling=0)
    # A team has its own stand-in for the models. Somebody looks in on one agent while it works.
    close(); settings(); os.environ['GHOST_BASE_URL'] = f'http://127.0.0.1:{port + 1}'; start(1120, 800); click(190, 72); time.sleep(1)
    write('Turn the tide clock into an app for phones. It finds the nearest harbour, shows the tide for seven days and works without a connection.', .002); time.sleep(1)
    click(390, 725); time.sleep(.6); on = True; camera = threading.Thread(target=roll, args=['team']); camera.start()
    time.sleep(6.5); click(676, 190); time.sleep(3.5); click(1080, 31)
    done = lambda: any('"state":"done"' in p.read_text(encoding='utf-8') and json.loads(p.read_text(encoding='utf-8'))['state'] == 'done' for p in (home / 'teams').glob('*.json'))
    end = time.time() + 60
    while not done(): assert time.time() < end, 'The team takes too long.'; time.sleep(.2)
    time.sleep(1.5); on = False; camera.join()
    for d in (film / 'film').iterdir(): print(d.name, len(list(d.glob('*.jpg'))), 'pictures')
finally:
    on = False; close(); model.kill(); team.kill()
