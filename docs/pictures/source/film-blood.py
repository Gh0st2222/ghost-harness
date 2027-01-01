"""Films the clips of the README from the window in Blood, on a hidden desktop. From the project folder:
   python docs/pictures/source/film-blood.py <app folder> target/film build team themes
   python docs/pictures/source/film-blood.py <sharp app folder> target/film window changes night question
   python docs/pictures/source/cut.py target/film docs/pictures
An app folder holds ghost-ui.exe, ghost-bridge.exe, fonts and skills. In the sharp one, ghost-ui.exe is built with scale.c.
`window` needs HarbourLog.exe there too, and `night` Relay.exe, built from the .cs files here.
Each scene has a home and a project of its own, so several can be filmed at once with different FILM_PORTs.
The folder shows in the address bar, so not one with your name in it."""
import ctypes as C, ctypes.wintypes as W, json, os, shutil, socket, subprocess, sys, threading, time
from pathlib import Path
from PIL import Image, ImageDraw
app, film, names = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3:]
here, port = Path(__file__).resolve().parent, int(os.environ.get('FILM_PORT', 9891))
home = project = shots = None
# Git writes its files so that they can't be deleted without a word.
def force(do, path, _): os.chmod(path, 0o600); do(path)
def settings(**more): (home / 'settings.json').write_text(json.dumps({'notify': False, 'updates': False, 'recent_projects': [str(project)], **more}), encoding='utf-8')
def place(scene):
    """An empty home and a small project for a scene."""
    global home, project, shots
    top = film / scene
    if top.exists(): shutil.rmtree(top, onexc=force)
    home, project, shots = top / 'home', top / 'tide-clock', top / 'shots'
    for d in (home, project, shots): d.mkdir(parents=True)
    tide = (here / 'tide.js').read_text(encoding='utf-8').replace('min, and 50 minutes later each day.', 'min.').replace('tides(day) {\n  const high = (FIRST_HIGH + day * 0.84) % PERIOD;', 'tides() {\n  const high = FIRST_HIGH;')
    (project / 'tide.js').write_text(tide, encoding='utf-8', newline='\n')
    (project / 'README.md').write_text('# Tide clock\n\nShows high and low water for one harbour. `tide.js` has the times.\n', encoding='utf-8', newline='\n')
    for a in (['init', '-q', '-b', 'main'], ['config', 'user.name', 'Demo'], ['config', 'user.email', 'demo@example.invalid'], ['config', 'core.autocrlf', 'false'], ['add', '.'], ['commit', '-qm', 'Start']): subprocess.run(['git', *a], cwd=project, check=True)
    os.environ.update(GHOST_HOME=str(home), GHOST_BASE_URL=base); settings()
model = subprocess.Popen(['node', 'tests/fake-model.mjs', str(port)], env={**os.environ, 'GHOST_LOG': str(film / 'window' / 'tide-clock' / 'HarbourLog.exe'), 'FAKE_DELAY': '14', 'FAKE_SCENES': (here / 'scenes.mjs').as_uri()})
team = subprocess.Popen(['node', 'tests/fake-team.mjs', str(port + 1)], env={**os.environ, 'PLAN': str(here / 'team.json'), 'PACE': '5'})
base = f'http://127.0.0.1:{port}'
os.environ.update(GHOST_QUIET='1', GHOST_YOUR_BROWSER='none', GHOST_API_KEY='test-key', GHOST_SEARCH_URL=base + '/web', GHOST_PRO_URL=base + '/pro')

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
# Places are in points. In the sharp copy a point is 1.5 pixels.
K, at, arrow = 1.0, (0, 0), False
def size(w, t): u.SetWindowPos(h, None, 0, 0, round(w * K), round(t * K), 6); time.sleep(.5)
def start(w=1200, t=690, scale=1.0):
    global h, K
    K = scale; os.environ['TEST_DPI'] = str(round(96 * K))
    found.clear(); assert k.CreateProcessW(exe, C.create_unicode_buffer(f'"{exe}"'), None, None, False, 0, None, str(app), C.byref(si), C.byref(pi))
    while not found: time.sleep(.02); u.EnumDesktopWindows(H(desk), each, 0)
    h = found[0]; size(w, t); time.sleep(1)
def close(): u.PostMessageW(h, 0x10, 0, 0); time.sleep(1.5); k.TerminateProcess(pi.p, 0)

# The pointer isn't part of a window, so it is drawn.
POINTER = [(0, 0), (0, 17), (4, 13.2), (6.7, 19.4), (9.3, 18.3), (6.6, 12.2), (12, 12)]
def picture():
    r = W.RECT(); u.GetClientRect(h, C.byref(r)); w, t = r.right, r.bottom; dc = u.GetDC(h); m = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, w, t); g.SelectObject(m, b); u.PrintWindow(h, m, 3)
    head, buf = (C.c_uint32 * 10)(40, w, (-t) & 0xffffffff, 1 | 32 << 16), C.create_string_buffer(w * t * 4); g.GetDIBits(m, b, 0, t, buf, head, 0); g.DeleteObject(b); g.DeleteDC(m); u.ReleaseDC(h, dc)
    im = Image.frombuffer('RGB', (w, t), buf, 'raw', 'BGRX', 0, 1)
    if arrow:
        f = 4; n = round(24 * K); big = Image.new('RGBA', (n * f, n * f)); p = [((x + 1.5) * K * f, (y + 1.5) * K * f) for x, y in POINTER]
        ImageDraw.Draw(big).polygon(p, fill='white'); ImageDraw.Draw(big).line(p + p[:2], fill='#111', width=round(1.3 * K * f), joint='curve')
        small = big.resize((n, n), Image.LANCZOS); im = im.copy(); im.paste(small, (round((at[0] - 1.5) * K), round((at[1] - 1.5) * K)), small)
    return im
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
def mouse(what, x, y, held=0): u.PostMessageW(h, what, held, round(y * K) << 16 | round(x * K))
def go(x, y, s=.45):
    """Moves the pointer there the way a hand does."""
    global at
    a, n = at, max(round(s / .016), 1)
    for i in range(1, n + 1):
        e = i / n; e = e * e * (3 - 2 * e); at = (a[0] + (x - a[0]) * e, a[1] + (y - a[1]) * e); mouse(0x200, *at); time.sleep(.016)
def wheel(n):
    r = (C.c_long * 4)(); u.GetWindowRect(h, C.byref(r)); u.PostMessageW(h, 0x20a, (n * 120 & 0xffff) << 16, r[1] + round(at[1] * K) << 16 | r[0] + round(at[0] * K))
def press(): mouse(0x201, *at, 1); time.sleep(.06); mouse(0x202, *at)
def click(x, y, away=True):
    mouse(0x200, x, y); time.sleep(.05); mouse(0x201, x, y, 1); time.sleep(.05); mouse(0x202, x, y)
    if away: mouse(0x200, 1190, 560)
def fresh(): click(120, 108); time.sleep(.7)

on = False
def roll():
    # A thread sees the windows of its own desktop.
    u.SetThreadDesktop(desk); t0 = time.time()
    while on: ms = round((time.time() - t0) * 1000); picture().save(shots / f'{ms:06}.jpg', quality=95, subsampling=0); time.sleep(.03)
def action():
    """From here on, everything is in the clip. So the scene has to be open before."""
    global on, camera
    on = True; camera = threading.Thread(target=roll); camera.start()
def cut(s):
    global on
    time.sleep(s); on = False; camera.join()

TIDE = 'Build a tide clock for our harbour. One page, today and tomorrow, no libraries.'
def before():
    ask('Sort the invoices in this folder by customer and month'); until('All 48'); time.sleep(1); fresh()
    ask('Why does the export test fail at night?'); until('UTC'); time.sleep(1); fresh()
def build():
    start(); before(); action(); time.sleep(.7); write(TIDE); time.sleep(.35); key(13); until('The tide clock is ready'); cut(3.2)
def themes():
    # The same chat in each look, which a new start opens with.
    start(); before(); ask(TIDE); until('The tide clock is ready')
    for i, look in enumerate(('blood', 'graphite', 'paper', 'glass')):
        close(); settings(theme=look, looks=1); start(); click(120, 184 if look == 'blood' else 176); time.sleep(1.2); picture().save(shots / f'{i * 1440:06}.jpg', quality=95, subsampling=0)
def team_():
    # A team has its own stand-in for the models. Somebody looks in on one agent while it works.
    os.environ['GHOST_BASE_URL'] = f'http://127.0.0.1:{port + 1}'; start(1120, 800); click(190, 72); time.sleep(1)
    write('Turn the tide clock into an app for phones. It finds the nearest harbour, shows the tide for seven days and works without a connection.', .002); time.sleep(1)
    click(390, 725); time.sleep(.6); action(); time.sleep(6.5); click(676, 190); time.sleep(3.5); click(1080, 31)
    done = lambda: any(json.loads(p.read_text(encoding='utf-8'))['state'] == 'done' for p in (home / 'teams').glob('*.json'))
    end = time.time() + 60
    while not done(): assert time.time() < end, 'The team takes too long.'; time.sleep(.2)
    cut(1.5)

# The four small ones have the whole window to themselves, without the list of sessions.
SMALL = (540, 530)
def pointer(x, y):
    global arrow, at
    arrow, at = True, (x, y); mouse(0x200, x, y)
def window():
    # Wide at first, because then the picture of the program opens by itself.
    shutil.copy(app / 'HarbourLog.exe', project); start(1200, 690, 1.5); ask('Add the morning arrivals to the harbour log'); until('launch'); time.sleep(1.2); size(*SMALL); time.sleep(.4)
    action(); until('click'); cut(1.2)
def changes():
    # It starts with the list of files, all closed.
    start(*SMALL, 1.5); ask(TIDE); until('The tide clock is ready'); time.sleep(1); click(70, 381, False); time.sleep(1); click(430, 75, False); pointer(330, 330); time.sleep(.6)
    action(); time.sleep(.8); go(100, 224); press(); time.sleep(1); wheel(-1); time.sleep(.8); go(400, 322, .6); time.sleep(.5); press(); time.sleep(.7); write('Name this number. What is 0.84?', .045); time.sleep(.5); key(13); time.sleep(.3); go(430, 300); cut(1.5)
def legs(done, minutes, step, n):
    """The road map after hours of work: in which stage, for how long, at which of its steps, and how many checks were counted."""
    stages = [('Read the real tide table', 71, '', []), ('Colours for the night watch', 33, 'the dial can be read in the dark from the door', ['Choose reds that spare the eyes', 'Switch at sunset']),
              ('Keep running without a network', 0, 'it shows the right times after a day offline', ['Keep a copy of the tables', 'Catch up when it is back'])]
    state = lambda i, now: 'done' if i < now else 'doing' if i == now else 'todo'
    hour, checks = 3600000, [0, 4, 6, 6, 9, 14, 14, 17, 21, 23, 26]
    return {'plan': [{'text': t, 'status': state(i, step)} for i, t in enumerate(stages[done][3])],
            'stages': [{'text': t, 'status': state(i, done), 'ms': (m if i < done else minutes if i == done else 0) * 60000, 'since': 0, 'late': 0, **({'done_when': w} if i == done else {})} for i, (t, m, w, _) in enumerate(stages)],
            'score': {'name': 'Checks that pass', 'command': 'node checks.js', 'target': 30, 'worked': (.6 + n * .62) * hour, 'since': 0, 'moved': n * .62 * hour, 'trouble': '', 'points': [{'ts': 0, 'at': i * .62 * hour, 'value': v} for i, v in enumerate(checks[:n + 1])]}}
def night():
    for f in ('clock.html', 'clock.css', 'clock.js'): shutil.copy(here / f, project)
    door = socket.create_server(('127.0.0.1', port + 5)); door.settimeout(20)
    os.environ.update(GHOST_BRIDGE=str(app / 'Relay.exe'), FILM_ENGINE=str(app / 'ghost-bridge.exe'), FILM_FILL=str(port + 5))
    start(*SMALL, 1.5); line = door.accept()[0]
    fill = lambda *a: line.sendall(json.dumps(legs(*a)).encode() + b'\n')
    ask('Turn the clock into a display for the harbour office. It has to run day and night'); until('night.css'); time.sleep(2.5); fill(1, 4, 0, 5); time.sleep(.3); click(120, 388, False); pointer(330, 157); time.sleep(.8)
    action(); time.sleep(1); go(345, 460); press(); time.sleep(.9); write('all stages are done', .045); time.sleep(.4); go(120, 285); press(); time.sleep(.3); go(330, 157); time.sleep(.6)
    for a in ((1, 14, 1, 6), (1, 26, 1, 7), (2, 3, 0, 8), (2, 31, 1, 10)): fill(*a); time.sleep(1)
    cut(1); del os.environ['GHOST_BRIDGE']
def question():
    start(*SMALL, 1.5); ask('Design a poster for the chamber concert in the old swimming pool'); until('Which direction'); time.sleep(1); pointer(300, 440); time.sleep(.3)
    action(); time.sleep(.9); go(290, 272, .6); time.sleep(.5); go(250, 130, .5); time.sleep(.6); press(); until('The bow it is'); cut(1.2)

try:
    for n in names:
        place(n); {'team': team_}.get(n, globals()[n] if n != 'team' else None)(); close(); print(n, len(list(shots.glob('*.jpg'))), 'pictures')
finally:
    on = False; k.TerminateProcess(pi.p, 0); model.kill(); team.kill()
