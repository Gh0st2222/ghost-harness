import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { forget } from './pictures';
import type { AccountView, Ask, Changes, Command, CopyState, Early, Entry, Job, Leg, Meta, Mode, Model, Note, ProMe, Service, Settings, Shot, Skill, Spare, Stage, Waiting, Update, Upload, Win } from './types';

/** What a session is doing right now. Kept for every session, so switching back shows it. */
export const ESC_HINT = 'Press Esc again to stop the agent.';

export class Live {
  running = $state(false);
  /** It was asked to stop at the next safe point. */
  winding = $state(false);
  since = $state(0);
  reasoning = $state('');
  text = $state('');
  writing = $state<{ name: string; size: number } | null>(null);
  notice = $state('');
  /** When the last step was written down, and when the open question came. */
  at = $state(Date.now());
  asked = $state(Date.now());
  active = $state<Record<string, { name: string; args: any; at: number }>>({});
  output = $state<Record<string, string>>({});
  helpers = $state<Record<string, string[]>>({});
  asks = $state<Ask[]>([]);
  queue = $state<Waiting[]>([]);
  /** The waiting messages should be read right away. */
  processes = $state<Job[]>([]);
  /** The window the agent uses. `hidden` when it is on Ghost's own screen. */
  screen = $state({ app: '', title: '', window: 0, hidden: false, frame: '' });
  /** What is open on Ghost's own screen. */
  windows = $state<Win[]>([]);
  page = $state({ url: '', title: '', frame: '', width: 1280, height: 820, x: -1, y: -1, press: 0 });

  clear() {
    this.reasoning = '';
    this.text = '';
    this.writing = null;
  }
}

const NONE: Early = { count: 0, files: [], turn: null, pictures: [], said: [] };
/** So many entries are shown at most while the end is in view. Then only the newest part stays. */
const MOST = 1500;

/** Counting on needs the start, not the age at the time of the message. */
const timed = (l: Job[]) => l.map((j) => ({ ...j, since: Date.now() - j.seconds * 1000 }));

class Store {
  ready = $state(false);
  settings = $state<Settings>(null!);
  hasKey = $state(false);
  user = $state('');
  home = $state('');
  version = $state('');
  sessions = $state<Meta[]>([]);
  models = $state<Model[]>([]);
  services = $state<Service[]>([]);
  meta = $state<Meta | null>(null);
  /** The message whose go-back card is open. */
  back = $state('');
  /** The newest part of the chat, and what is known of the rest. */
  entries = $state.raw<Entry[]>([]);
  early = $state.raw<Early>(NONE);
  /** The end of the chat is in view. */
  atEnd = true;
  /** The card that shows where the time went. */
  hours = $state(false);
  skills = $state.raw<Skill[]>([]);
  commands = $state.raw<Command[]>([]);
  project = $state('');
  sidebar = $state(true);
  stage = $state<Stage | null>(null);
  stageTurn = $state<string | null>(null);
  dialog = $state<'settings' | 'palette' | 'closing' | 'update' | null>(null);
  /** The plans dialog (Ghost Pro), over everything else. */
  plans = $state(false);
  /** The signed-in Ghost Pro account (Google or GitHub), when there is one. */
  acct = $state<AccountView | null>(null);
  /** The plan this computer uses, when there is one. */
  pro = $state<ProMe | null>(null);
  /** Services that are being asked for their models right now. */
  checking = $state<string[]>([]);
  /** Profile pictures already fetched, by address, as data: addresses the page can show without the web. */
  pics = $state<Record<string, string>>({});
  /** Addresses already asked for, so a picture that can't be fetched is never asked for again. */
  #asked = new Set<string>();
  uploads = $state<Upload[]>([]);
  /** Somebody asked why a project isn't pushed, so the answer should be open. */
  pushCard = $state(false);
  spare = $state<Spare>({ busy: false, at: 0, error: '', place: '', same_disk: [] });
  update = $state<Update>({ doing: '', found: null, done: 0, error: '', looked: 0, installed: false });
  section = $state('account');
  readonly hasPro = $derived(this.services.some((s) => s.id === 'ghostpro' && s.connected));
  /** Background commands in all sessions, asked for when the app is about to close. */
  jobs = $state(0);
  /** The background command to show first. */
  job = $state('');
  /** False when another program holds Ctrl+Alt+Esc. */
  stopKey = $state(true);
  /** Whether the window written in Blood is installed beside this one. */
  two = $state(false);
  toast = $state<{ text: string; bad: boolean } | null>(null);
  /** Text and pictures for the message box, from a taken back message or a suggestion. */
  draft = $state.raw<{ text: string; images?: Shot[] } | null>(null);
  /** Unsent messages, for each session. The start page has the empty name. */
  drafts = new Map<string, { text: string; images: Shot[] }>(Object.entries(JSON.parse(localStorage.drafts ?? '{}')).map(([k, text]) => [k, { text: String(text), images: [] }]));
  /** The picture shown large. */
  /** A command that waits in the terminal for the user's Enter. */
  typed = '';
  zoom = $state<{ src: string; path?: string; around?: string[] } | null>(null);
  /** Notes the user took back, by the step that made them. */
  undone = $state<Record<string, boolean>>({});
  /** The next session gets its own copy of the project. */
  apart = $state(false);
  /** Comments on code that weren't sent yet, for each session. */
  notes = $state<Record<string, Note[]>>(saved('notes'));
  /** What the user has looked at, for each session and file: changes from one state of the file to another. */
  viewed = $state<Record<string, Record<string, [string, string][]>>>(saved('viewed'));
  #lives = new Map<string, Live>();
  #empty = new Live();
  #loading = '';
  #reaching = false;
  #late: Entry[] = [];
  #pending = new Map<Live, { r: string; t: string }>();
  #frame = 0;
  #toastTimer = 0;
  /** The user closed the side pane, so it no longer opens by itself in this turn. */
  #keepClosed = false;

  live(id?: string): Live {
    if (!id) return this.#empty;
    let l = this.#lives.get(id);
    if (!l) this.#lives.set(id, (l = new Live()));
    return l;
  }
  get now(): Live {
    return this.live(this.meta?.id);
  }

  say(text: string, bad = false) {
    this.toast = { text, bad };
    clearTimeout(this.#toastTimer);
    this.#toastTimer = window.setTimeout(() => (this.toast = null), bad ? 7000 : 3000);
  }

  /** Calls the engine and shows any failure to the user. */
  async do<T>(name: string, args: Record<string, unknown> = {}): Promise<T | undefined> {
    try {
      return await invoke<T>(name, args);
    } catch (e) {
      this.say(String(e), true);
      return undefined;
    }
  }

  async start() {
    await listen<any>('ghost', (e) => this.#event(e.payload));
    await listen<string>('show', (e) => ((this.dialog = null), this.open(e.payload)));
    await listen<number>('closing', (e) => ((this.jobs = e.payload), (this.dialog = 'closing')));
    await listen<Update>('update', (e) => (this.update = e.payload));
    const b = await this.do<any>('boot');
    if (!b) return;
    this.update = (await this.do<Update>('update_now')) ?? this.update;
    this.do<Upload[]>('uploads').then((l) => l && (this.uploads = l));
    this.do<Spare>('spare').then((s) => s && (this.spare = s));
    this.settings = b.settings;
    this.hasKey = b.has_key;
    this.sessions = b.sessions;
    this.user = b.user;
    this.home = b.home;
    this.version = b.version;
    this.stopKey = b.stop_key;
    this.two = b.two_windows;
    this.project = b.settings.recent_projects[0] ?? '';
    this.look();
    this.ready = true;
    if (localStorage.version && localStorage.version !== b.version) this.say(`Ghost is now ${b.version}.`);
    localStorage.version = b.version;
    if (!this.stopKey) this.say('Another program uses Ctrl+Alt+Esc, so it won’t stop Ghost. Press Esc twice in this window instead.', true);
    this.loadExtras();
    this.loadModels();
    this.loadServices();
    void this.loadAccount();
    // After an update, the work goes on by itself, so show it.
    const on = this.sessions.find((s) => s.running);
    if (on) this.open(on.id);
  }

  look() {
    document.documentElement.dataset.theme = this.settings.theme;
    document.documentElement.style.setProperty('--fs', this.settings.text_size + 'px');
  }

  /** Shows what is known at once. Then every service is asked by itself, so a slow one holds up nobody. */
  async loadModels() {
    this.models = (await this.do<Model[]>('models', { saved: true })) ?? this.models;
    this.checking = [...this.settings.connected];
    await Promise.all(this.checking.map(async (of) => {
      const list = await invoke<Model[]>('models', { of }).catch(() => null);
      if (list) this.models = list;
      this.checking = this.checking.filter((x) => x !== of);
      void this.loadServices();
    }));
  }
  async loadServices() {
    this.services = (await this.do<Service[]>('services')) ?? this.services;
  }
  #asking: Promise<void> | null = null;
  #asked_at = 0;
  /**
   * Reads the signed-in Ghost Pro account and the plan; null while there is none. What was known shows at once, and everybody
   * who asks at the same time shares one request. `force` asks again even if the last answer is fresh.
   */
  loadAccount(force = false): Promise<void> {
    if (this.#asking) return this.#asking;
    if (!force && Date.now() - this.#asked_at < 20_000) return Promise.resolve();
    const first = !this.#asked_at;
    return (this.#asking = (async () => {
      if (first) await invoke<{ pro: ProMe | null; account: AccountView | null }>('pro_saved').then((x) => ((this.pro = x.pro), (this.acct = x.account))).catch(() => {});
      await Promise.all([
        invoke<AccountView | null>('account_status').then((x) => (this.acct = x ?? null)).catch(() => {}),
        invoke<ProMe | null>('pro_status', { force: true }).then((x) => (this.pro = x ?? null)).catch(() => {}),
      ]);
      // Reading the account can link this computer to its plan, and then there is a plan to read.
      if (!this.pro && this.acct?.subscriptions.some((x) => x.product === 'ghost' && x.usable)) this.pro = (await invoke<ProMe | null>('pro_status', { force: true }).catch(() => null)) ?? null;
      this.#asked_at = Date.now();
      this.#asking = null;
    })());
  }
  /** Signs out of the Pro account here and on the gateway, and frees this computer's place in the plan. */
  async signOutAccount() {
    await this.do('account_logout');
    this.acct = null;
    this.pro = null;
    await Promise.all([this.reload(), this.loadAccount(true)]);
  }
  /**
   * The profile picture as a `data:` address, fetched once by the engine. '' until it arrives or when it can't be
   * fetched — the pages then show the first letter of the name instead.
   */
  pic(url: string): string {
    if (!url) return '';
    const have = this.pics[url];
    if (have !== undefined) return have;
    if (!this.#asked.has(url)) {
      this.#asked.add(url);
      invoke<string | null>('account_avatar', { url }).then((d) => { if (d) this.pics[url] = d; }).catch(() => {});
    }
    return '';
  }
  /** After a service was connected or removed. */
  async reload() {
    const b = await this.do<any>('boot');
    if (b) ((this.settings = b.settings), (this.hasKey = b.has_key));
    await Promise.all([this.loadModels(), this.loadServices()]);
  }
  model = (id: string) => this.models.find((m) => m.id === id);
  service = (id: string) => this.services.find((s) => s.id === id)?.name ?? id;
  async loadExtras() {
    const x = await this.do<{ skills: Skill[]; commands: Command[] }>('extras', { project: this.meta?.project ?? this.project });
    if (x) ((this.skills = x.skills), (this.commands = x.commands));
  }

  async save() {
    this.look();
    const has = await this.do<boolean>('save_settings', { settings: $state.snapshot(this.settings) });
    if (has !== undefined) this.hasKey = has;
  }

  async refresh() {
    this.sessions = (await this.do<Meta[]>('sessions')) ?? this.sessions;
  }

  async open(id: string) {
    if (this.meta?.id === id) return;
    this.#loading = id;
    this.#late = [];
    const s = await this.do<any>('open_session', { id });
    if (!s || this.#loading !== id) return;
    this.#show(s);
  }

  #show(s: any) {
    const known = new Set(s.entries.map((e: Entry) => e.id));
    this.meta = s.meta;
    this.project = home(s.meta);
    this.entries = [...s.entries, ...this.#late.filter((e) => !known.has(e.id))];
    this.early = s.early;
    this.#loading = '';
    const l = this.live(s.meta.id);
    l.running = s.running;
    if (s.running && !l.since) l.since = Date.now();
    l.asks = s.asks;
    l.queue = s.queue;
    l.processes = timed(s.processes);
    l.winding = s.winding;
    l.windows = s.windows;
    this.stageTurn = null;
    this.back = '';
    this.hours = false;
    this.loadExtras();
  }

  /** Loads the part before, or everything back to an entry. False when there is nothing more or it's on its way. */
  async older(to?: string): Promise<boolean> {
    const [m, first] = [this.meta, this.entries[0]];
    if (!m || !first || !this.early.count || this.#reaching) return false;
    this.#reaching = true;
    const r = await this.do<{ entries: Entry[]; early: Early }>('earlier', { id: m.id, before: first.id, to: to ?? null });
    this.#reaching = false;
    if (!r?.entries.length || this.meta?.id !== m.id || this.entries[0] !== first) return false;
    this.entries = [...r.entries, ...this.entries];
    this.early = r.early;
    return true;
  }

  /** Loads the newest part anew. That lets go of the older one, so a session that runs for days stays quick. */
  async #shorten(always = false) {
    const id = this.meta!.id;
    if (this.#loading || this.#reaching) return;
    this.#loading = id;
    this.#late = [];
    const s = await this.do<any>('open_session', { id });
    if (this.#loading !== id) return;
    this.#loading = '';
    if (!s || this.meta?.id !== id || (!always && (!this.atEnd || this.back))) return;
    const known = new Set(s.entries.map((e: Entry) => e.id));
    this.entries = [...s.entries, ...this.#late.filter((e) => !known.has(e.id))];
    this.early = s.early;
  }

  /** The user's last message, also when it isn't loaded. */
  async lastSaid(): Promise<string | undefined> {
    const u = this.entries.findLast((e) => e.type === 'user' && !e.auto);
    if (u) return u.id;
    const id = this.early.said.at(-1)?.[0];
    return id && (await this.older(id)) ? id : undefined;
  }

  home_() {
    this.meta = null;
    this.entries = [];
    this.early = NONE;
    this.hours = false;
    this.stage = null;
  }

  keepDraft(id: string, text: string, images: Shot[]) {
    if (text.trim() || images.length) this.drafts.set(id, { text, images });
    else if (!this.drafts.delete(id)) return;
    // Pictures are too large to store. Text survives a restart.
    localStorage.drafts = JSON.stringify(Object.fromEntries([...this.drafts].filter(([, d]) => d.text.trim()).map(([k, d]) => [k, d.text])));
  }

  async #shots(paths: string[]): Promise<Shot[]> {
    const all = await Promise.all(paths.map(async (path) => ({ path, src: (await this.do<string>('load_image', { path })) ?? '' })));
    return all.filter((s) => s.src);
  }

  /** Puts a waiting message back into the message box. */
  async takeBack(at: number) {
    const r = await this.do<{ text: string; images: string[] } | null>('take_back', { id: this.meta!.id, at });
    if (r) this.draft = { text: r.text, images: await this.#shots(r.images) };
  }

  async fork(turn: string) {
    const id = await this.do<string>('fork_session', { id: this.meta!.id, turn });
    if (!id) return;
    await this.refresh();
    await this.open(id);
    this.say('This is a new session. The old one stays as it was.');
  }

  async export(s: Meta) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ title: 'Save the conversation', defaultPath: s.title.replace(/[\\/:*?"<>|]/g, ' ').trim() + '.md', filters: [{ name: 'Markdown', extensions: ['md'] }] });
    if (!path) return;
    const ok = await this.do<null>('export_session', { id: s.id, path });
    if (ok !== undefined) this.say('Saved.');
  }

  async archive(s: Meta) {
    const archived = !s.archived;
    await this.change({ archived }, s.id);
    if (archived && this.meta?.id === s.id) this.home_();
  }

  static sizes = [13, 14, 15, 17];
  /** One step larger or smaller, or back to normal. */
  textSize(step: number) {
    const all = Store.sizes;
    const at = Math.max(0, all.indexOf(this.settings.text_size));
    this.settings.text_size = step ? all[Math.min(all.length - 1, Math.max(0, at + step))] : 14;
    this.save();
  }

  async send(text: string, images: { data: string; path?: string }[], start: Partial<Meta> = {}, away: { limit: number; goal: string } | null = null) {
    if (!this.meta) {
      const s = await this.do<any>('create_session', { project: this.project, mode: start.mode, copy: this.apart ? text : null });
      if (!s) return false;
      this.apart = false;
      this.#show(s);
      if (start.effort !== s.meta.effort || start.model !== s.meta.model) await this.change({ effort: start.effort, model: start.model });
      this.settings.recent_projects = [home(s.meta), ...this.settings.recent_projects.filter((p) => p.toLowerCase() !== home(s.meta).toLowerCase())];
    }
    // Before the message, so it knows from its first step on.
    if (away) await this.sleep(away);
    this.#keepClosed = false;
    try {
      await invoke('send', { id: this.meta!.id, text, images });
    } catch (e) {
      this.say(String(e), true);
      return false;
    }
    this.refresh();
    return true;
  }

  /** Ghost goes on by itself until the goal is reached. An empty goal is everything asked for, a limit of 0 dollars is none, and null means the user is back. */
  async sleep(away: { limit: number; goal: string } | null) {
    await this.do('set_away', { id: this.meta!.id, limit: away?.limit ?? null, goal: away?.goal ?? '' });
  }

  async change(change: Partial<Meta>, id = this.meta?.id) {
    if (!id) return;
    if (this.meta?.id === id) Object.assign(this.meta, change);
    await this.do('change_session', { id, change });
    this.refresh();
  }

  async remove(id: string, withCopy = false) {
    try {
      await invoke('delete_session', { id, withCopy });
    } catch (e) {
      this.say(String(e), true);
      return this.refresh();
    }
    this.setNotes(id, []);
    delete this.viewed[id];
    localStorage.viewed = JSON.stringify(this.viewed);
    this.keepDraft(id, '', []);
    this.#lives.delete(id);
    if (this.meta?.id === id) this.home_();
    this.refresh();
  }

  setNotes(id: string, list: Note[]) {
    if (list.length) this.notes[id] = list;
    else delete this.notes[id];
    localStorage.notes = JSON.stringify(this.notes);
  }

  /** Whether the user has seen every step between two states of a file. */
  hasSeen(file: string, from: string, to: string) {
    const steps = this.viewed[this.meta!.id]?.[file] ?? [];
    const reached = new Set([from]);
    for (const at of reached) for (const [a, b] of steps) if (a === at) reached.add(b);
    return reached.has(to);
  }
  setSeen(file: string, from: string, to: string, on: boolean) {
    const mine = (this.viewed[this.meta!.id] ??= {});
    // A step that leads on from here is part of what is taken back.
    mine[file] = on ? [...(mine[file] ?? []), [from, to]] : (mine[file] ?? []).filter(([, b]) => b !== to);
    if (!mine[file].length) delete mine[file];
    localStorage.viewed = JSON.stringify(this.viewed);
  }

  copyState = (id: string) => this.do<CopyState | null>('copy_state', { id });

  async changes(of: { since?: string; turn?: string | null } = {}): Promise<Changes> {
    const d = await this.do<Changes>('changes', { id: this.meta!.id, since: of.since, turn: of.turn });
    return { files: [], patch: '', from: '', now: '', why: 'they couldn’t be read', lost: [], unrecorded: [], ...d };
  }

  async rewind(entry: string, files: { from: string; now: string; paths: string[] } | null) {
    const r = await this.do<{ text: string; images: string[]; stages: Leg[]; restored: string[]; kept: string[] }>('rewind', { id: this.meta!.id, entry, from: files?.from ?? '', now: files?.now ?? '', paths: files?.paths ?? null });
    if (!r) return false;
    this.entries = this.entries.slice(0, this.entries.findIndex((e) => e.id === entry));
    // What came before it wasn't loaded.
    if (!this.entries.length && this.early.count) await this.#shorten(true);
    if (this.meta) ((this.meta.plan = []), (this.meta.stages = r.stages));
    this.draft = { text: r.text, images: await this.#shots(r.images) };
    this.say(files ? `Went back and restored ${count(r.restored)}.${kept(r.kept)}` : 'Went back. Files were left as they are.');
    return true;
  }

  /** On to the picture beside the large one. */
  async zoomOn(by: number) {
    const z = this.zoom;
    const path = z?.around?.[z.around.indexOf(z.path ?? '') + by];
    const src = path && (await this.do<string>('read_image', { path }));
    // It may have been closed meanwhile.
    if (src && this.zoom?.path === z!.path) this.zoom = { src, path, around: z!.around };
  }

  /** How the commits of this project go out by themselves, if that is switched on. */
  upload(project: string): Upload | undefined {
    return this.uploads.find((u) => u.project.toLowerCase() === project.toLowerCase());
  }

  /** Where the user can see why commits aren't pushed, and do something about it. */
  async showUpload(project: string) {
    const its = (m: Meta) => home(m).toLowerCase() === project.toLowerCase() && !m.copy;
    if (!this.meta || !its(this.meta)) {
      const s = this.sessions.find((r) => its(r));
      if (!s) return this.say(this.upload(project)?.error ?? '');
      await this.open(s.id);
    }
    this.pushCard = true;
    this.showStage('changes');
  }

  showStage(s: Stage | null, turn: string | null = null) {
    this.stage = s;
    this.stageTurn = turn;
    if (!s) this.#keepClosed = true;
  }

  /** Brings up what the agent is using, unless the user closed the pane or is in the terminal. */
  #follow(id: string, s: Stage) {
    if (this.meta?.id === id && !this.#keepClosed && this.stage !== 'terminal' && window.innerWidth > 1000) this.stage = s;
  }

  #flush = () => {
    this.#frame = 0;
    for (const [l, p] of this.#pending) {
      if (p.r) l.reasoning += p.r;
      if (p.t) l.text += p.t;
    }
    this.#pending.clear();
  };

  #event(e: any) {
    const l = this.live(e.session);
    const here = this.meta?.id === e.session;
    const row = this.sessions.find((s) => s.id === e.session);
    if (['entry', 'clear', 'ended'].includes(e.kind)) this.#flush();
    switch (e.kind) {
      case 'uploads':
        this.uploads = e.list;
        break;
      case 'spare':
        this.spare = e.state;
        break;
      case 'started':
        l.running = true;
        l.since = l.at = Date.now();
        if (row) row.running = true;
        break;
      case 'reasoning':
      case 'text': {
        const p = this.#pending.get(l) ?? { r: '', t: '' };
        if (e.kind === 'text') p.t += e.text;
        else p.r += e.text;
        this.#pending.set(l, p);
        l.notice = '';
        // A timer, because a hidden window gets no animation frames.
        this.#frame ||= window.setTimeout(this.#flush, 40);
        break;
      }
      case 'clear':
        l.clear();
        l.notice = e.notice;
        break;
      case 'writing':
        l.writing = { name: e.name, size: e.size };
        break;
      case 'entry':
        l.at = Date.now();
        if (e.entry.type === 'assistant') l.clear();
        if (e.entry.type !== 'user' || !e.entry.auto) l.notice = '';
        if (e.entry.type === 'tool') {
          delete l.active[e.entry.call_id];
          delete l.output[e.entry.call_id];
          delete l.helpers[e.entry.call_id];
        }
        if (this.#loading === e.session) this.#late.push(e.entry);
        if (here) {
          this.entries = [...this.entries, e.entry];
          if (this.entries.length > MOST && this.atEnd && e.entry.type !== 'assistant') this.#shorten();
          if (e.entry.type === 'turn' && e.entry.files.length && !this.stage) this.#follow(e.session, 'changes');
        }
        break;
      case 'running':
        l.active[e.call] = { name: e.name, args: e.args, at: Date.now() };
        if (e.name === 'browser') this.#follow(e.session, 'browser');
        break;
      case 'output': {
        const s = (l.output[e.call] ?? '') + e.text;
        l.output[e.call] = s.length > 30000 ? s.slice(-24000) : s;
        break;
      }
      case 'helper':
        l.helpers[e.call] = [...(l.helpers[e.call] ?? []), e.text].slice(-40);
        break;
      case 'plan':
        if (here) ((this.meta!.plan = e.steps), (this.meta!.stages = e.stages));
        break;
      case 'ask':
        if (!l.asks.length) l.asked = Date.now();
        l.asks = [...l.asks, e.ask];
        if (row) row.waiting = true;
        break;
      case 'answered':
        l.asks = l.asks.filter((a) => a.id !== e.ask);
        if (row) row.waiting = l.asks.length > 0;
        // The answer may have added a rule. Without this, the next saved setting would drop it again.
        this.do<any>('boot').then((b) => b && (this.settings = b.settings));
        break;
      case 'queue':
        l.queue = e.messages;
        break;
      case 'meta':
        if (here) this.meta = e.meta;
        if (row) Object.assign(row, e.meta);
        break;
      case 'processes':
        l.processes = timed(e.list);
        break;
      case 'winding':
        l.winding = e.on;
        break;
      case 'screen':
        l.screen = { app: e.app, title: e.title, window: e.window, hidden: e.hidden, frame: '' };
        if (e.app) this.#follow(e.session, 'screen');
        break;
      case 'windows':
        if (!l.windows.length && l.running) this.#follow(e.session, 'screen');
        l.windows = e.list;
        break;
      case 'screen_frame':
        l.screen.frame = 'data:image/jpeg;base64,' + e.data;
        break;
      case 'browser': {
        const b = e.live;
        if (b.type === 'frame') Object.assign(l.page, { frame: 'data:image/jpeg;base64,' + b.data, width: b.width, height: b.height });
        else if (b.type === 'cursor') Object.assign(l.page, { x: b.x, y: b.y, press: l.page.press + (b.press ? 1 : 0) });
        else Object.assign(l.page, { url: b.url, title: b.title });
        break;
      }
      case 'ended':
        l.running = false;
        l.winding = false;
        forget();
        if (this.toast?.text === ESC_HINT) this.toast = null;
        l.clear();
        l.active = {};
        l.output = {};
        l.helpers = {};
        l.notice = '';
        if (row) ((row.running = false), (row.waiting = false));
        this.#keepClosed = false;
        this.refresh();
        break;
    }
  }
}

function saved(name: 'notes' | 'viewed') {
  try {
    return JSON.parse(localStorage[name] ?? '{}');
  } catch {
    return {};
  }
}

export const app = new Store();

/** The folder the user chose, also when the work happens in a copy of it. */
export const home = (m: Meta) => m.copy?.of ?? m.project;
export const many = (n: number, one: string, more = one + 's') => `${n} ${n === 1 ? one : more}`;

/** A command that runs, or that has ended but left programs running. */
export const busy = (j: Job) => j.running || j.left.length > 0;
export const count = (p: string[]) => (p.length === 1 ? p[0] : `${p.length} files`);
export const kept = (p: string[]) => (p.length ? ` ${count(p)} changed again in the meantime and stayed as ${p.length === 1 ? 'it is' : 'they are'}.` : '');
export const base = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p;
export const tilde = (p: string) => (app.user && p.toLowerCase().startsWith(app.user.toLowerCase()) ? '~' + p.slice(app.user.length) : p);
export const money = (n: number) => (n === 0 ? '$0' : n < 0.01 ? '<$0.01' : '$' + n.toFixed(2));
/** An amount the user chose, without empty cents. */
export const dollars = (n: number) => '$' + (Number.isInteger(n) ? n : n.toFixed(2));
export const tokens = (n: number) => (n < 1000 ? String(n) : n < 1e6 ? Math.round(n / 1000) + 'k' : (n / 1e6).toFixed(n % 1e6 ? 1 : 0) + 'M');
export const span = (ms: number) => {
  const s = Math.round(ms / 1000);
  return ms < 1000 ? '<1s' : s < 60 ? s + 's' : s < 3600 ? `${Math.floor(s / 60)}m ${s % 60}s` : `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m`;
};
export const modes: { id: Mode; name: string; about: string }[] = [
  { id: 'plan', name: 'Plan', about: 'Looks and thinks, changes nothing' },
  { id: 'ask', name: 'Ask', about: 'Asks before each edit and command' },
  { id: 'auto', name: 'Auto', about: 'Works freely in the project, asks before risky steps' },
  { id: 'full', name: 'Full access', about: "Doesn't ask, except before something that could wipe a drive" },
];
/** How long a model thinks. Each has its own choice of these. */
export const effortNames: Record<string, string> = { minimal: 'Instant', low: 'Quick', medium: 'Balanced', high: 'Thorough', xhigh: 'Deep', max: 'Maximum' };
/** The level a model has that is closest to the wanted one, the stronger of two. The engine does the same. */
export const nearest = (has: string[], want: string) => {
  const all = Object.keys(effortNames), at = all.indexOf(want);
  return [...has].sort((a, b) => Math.abs(all.indexOf(a) - at) - Math.abs(all.indexOf(b) - at) || all.indexOf(b) - all.indexOf(a))[0] ?? want;
};
