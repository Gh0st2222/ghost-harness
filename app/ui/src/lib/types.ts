export type Mode = 'plan' | 'ask' | 'auto' | 'full';
export interface Settings {
  provider: string; connected: string[]; own: Omit<Service, 'connected' | 'own'>[]; model: string; effort: string; mode: Mode; theme: string; window: string; text_size: number; notify: boolean; score_notice: boolean; updates: boolean; copy_to: string; auto_push: string[]; copy_id: string; web_search: boolean; paid_search: boolean;
  final_check: boolean; code_check: boolean; keep_awake: boolean; real_input: boolean; hidden_screen: boolean; compact_at: number; shell_timeout: number; allowed_apps: string[]; allowed_commands: Record<string, string[]>;
  mcp: Record<string, unknown>; allowed_tools: Record<string, string[]>; undo_days: number; tidy: boolean; your_browser: boolean; push_review: boolean; recent_projects: string[];
}
/** Something that takes space. `kept` means Git keeps files of it. */
export interface DiskItem { path: string; what: string; bytes: number; used: number; kept: boolean }
export interface DiskReport { path: string; leftovers: DiskItem[]; small: number; large: DiskItem[] }
/** Where models come from. */
export interface Service { id: string; name: string; about: string; url: string; api: 'chat' | 'messages' | 'responses'; keys: string; keyless: boolean; connected: boolean; /** Added by the user. */ own: boolean; /** Why it didn’t answer the last time. */ trouble?: string | null }
export interface Usage { input: number; cached: number; output: number; cost: number }
export interface PlanItem { text: string; status: 'todo' | 'doing' | 'done' }
/** One part of a large goal. `ms` is the time worked on it before `since`, which is 0 while nobody does. */
export interface Leg extends PlanItem { ms: number; since: number; late: number; done_when?: string }
/** A number that shows how far the goal is. `at`, `worked` and `moved` are working time. */
export interface Score { name: string; command: string; target: number | null; points: { ts: number; at: number; value: number }[]; worked: number; since: number; moved: number; trouble: string }
/** The second copy of everything on another drive. */
export interface Spare { busy: boolean; at: number; error: string; place: string; /** Projects on the same disk. An empty name means the chats and notes. */ same_disk: string[] }
/** A window on Ghost's own screen. */
export interface Win { id: number; title: string; app: string }
export interface Meta {
  id: string; title: string; project: string; created: number; updated: number; model: string; effort: string; mode: Mode; pinned: boolean; archived: boolean;
  plan: PlanItem[]; stages: Leg[]; score: Score | null; total: Usage; context: number; running?: boolean; waiting?: boolean;
  /** Set when the session works in its own copy of `of`. Then `project` is the folder in the copy. */
  copy: { of: string; root: string; branch: string } | null;
  /** The user is asleep and Ghost goes on by itself. `goal` is what has to be reached, empty for everything asked for. `limit` and `start` are dollars, `rest` is when it goes on after a pause. */
  away: { since: number; goal: string; limit: number; start: number; rounds: number; rest: number; /** What it needs from the user while it rests. */ need: string } | null;
  /** What the time without the user brought, until they have read it. */
  slept: { from: number; to: number; cost: number; done: string[]; open: string[]; files: number; added: number; removed: number; commits: number; need: string; why: string } | null;
}
/** Where the time went, in milliseconds. `top` is what took longest: name, time and how often. */
export interface Hours { think: number; wait: number; run: number; idle: number; condense: number; other: number; top: [string, number, number][]; until: number }
/** What is known of the part of a long chat that isn't loaded. `said` are the user's messages. */
export interface Early { count: number; files: string[]; turn: string | null; pictures: { entry: Entry; call?: Call }[]; said: [id: string, text: string][] }
export interface Call { id: string; name: string; args: string }
export interface FileStat { path: string; added: number; removed: number; kind: string }
/** A file this session changed. `mixed` says why undoing it would also take back somebody else's work. */
export interface Change extends FileStat { mixed: string | null }
export interface Changes { files: Change[]; patch: string; from: string; now: string; why: string | null; lost: string[]; unrecorded: string[] }
export type Entry =
  | { type: 'user'; id: string; ts: number; text: string; images: string[]; files?: string[]; auto: boolean }
  | { type: 'assistant'; id: string; ts: number; reasoning: string; text: string; calls: Call[]; usage: Usage; stopped: boolean; think_ms: number }
  | ToolEntry
  | { type: 'summary'; id: string; ts: number; text: string; /** Files that stayed open. */ kept?: string[] }
  | { type: 'turn'; id: string; ts: number; ms: number; before: string | null; after: string | null; files: FileStat[]; cost: number; no_undo?: string | null; pro?: ProUse | null }
  | { type: 'error'; id: string; ts: number; text: string };
export interface ToolEntry { type: 'tool'; id: string; ts: number; call_id: string; name: string; ok: boolean; output: string; images: string[]; view: any; ms: number }
export interface Ask { id: string; call: string; kind: string; title: string; detail: string; reason: string; view: any; always: string }
/** `id` is "service:model". */
export interface Model { priced: boolean; id: string; name: string; description: string; context: number; output: number; vision: boolean; efforts: string[]; price_in: number; price_out: number; price_cached: number; /** The maker's list price per 1M tokens, on a market such as Pro. */ list_in: number; list_out: number; factor: number; featured: boolean }
/** One plan as the in-app plans dialog shows it. */
export interface Plan { key: string; name: string; price_usd: number; popular: boolean; tagline: string; /** What a month of the plan's AI is worth at list prices — the approximate "about $110+". */ worth_usd: number; max_parallel: number; max_repos: number | null; devices: number }
/** The plans of this app's product, from Starter to Max X2. */
export interface PlanList { product: string; pro_name: string; currency: string; interval: string; tiers: Plan[]; total_models: number | null; no_refund: string }
/** What one reply cost on a Pro plan, and what is left this month. */
export interface ProUse { cost_usd: number; used_period_usd: number; used_week_usd: number; used_5h_usd: number; remaining_usd: number }
export interface ProLimits { five_hour_usd: number; week_usd: number; month_usd: number; max_parallel: number; max_repos: number | null; devices: number }
/** The Pro plan as the gateway reports it. */
export interface ProMe { product: string; tier_key: string; tier_name: string; status: string; commercial_licence: boolean; allowance_usd: number; used_period_usd: number; used_week_usd: number; used_5h_usd: number; limits: ProLimits; period_start: string; period_end: string; cancel_at_period_end: boolean; remaining_usd: number; portal_url: string; upgrade_url: string }
/** The Pro account on the gateway: the person signed in with Google or GitHub. */
export interface AccountUser { id: string; email: string; name: string; username: string; picture: string; providers: { google: boolean; github: boolean } }
/** One computer linked to a Pro plan. */
export interface AccountDevice { id: string; name: string; created_at: string; last_seen_at: string }
/** A plan on the account: the same fields as ProMe, plus its computers. */
export interface AccountSubscription extends ProMe { subscription_id: string; usable: boolean; devices: AccountDevice[] }
/** The signed-in account and its plans. `device_error` says why this computer could not join the plan. */
export interface AccountView { user: AccountUser; subscriptions: AccountSubscription[]; device_error: string }
/** Where "Continue with Google / GitHub" starts: open `url` in the browser, then poll the sign-in with `code`. */
export interface AuthStart { code: string; url: string; interval: number; expires_in: number }
/** One poll of the sign-in. */
export type AccountPoll = { state: 'pending' } | { state: 'signed_in'; view: AccountView } | { state: 'failed'; message: string }
export interface Skill { name: string; description: string; category: string; path: string }
export interface Command { name: string; description: string; body: string }
export interface Repo { branch: string | null; commits: boolean; upstream: string | null; remote: string | null; ahead: number; behind: number; busy: string | null; files: { path: string; new: boolean }[]; elsewhere: number }
/** A project whose commits go to its remote by themselves. `who` can put the error right. */
export interface Upload { project: string; busy: boolean; at: number; sent: number; error: string; who: '' | 'later' | 'agent' | 'user'; /** How many commits a second reader looks at right now. */ reading: number; /** When the commits that wait go out at the latest. */ next: number }
export interface CopyState { exists: boolean; uncommitted: number; ahead: number; target: string | null }
export interface Problem { line: number; column: number; text: string; code: string }
/** A comment on changed code. Without a line it is about the whole file. `old` marks a removed line. */
export interface Note { id: string; file: string; line: number; old: boolean; code: string; text: string }
/** A command that runs, or ran, in the background. */
export interface Job { id: string; about: string; command: string; running: boolean; /** Programs that go on although the command has ended. */ left: string[]; stopped: boolean; exit: number | null; seconds: number; since: number }
/** A picture in the message box. `path` is set when it came from the disk. */
export interface Shot { src: string; path?: string }
export interface Waiting { text: string; pictures: number }
export interface Check { name: string; state: 'ok' | 'bad' | 'run' | 'skip'; url: string }
export interface Pull { number: number; title: string; url: string; state: 'open' | 'merged' | 'closed'; draft: boolean; author: string; branch: string; base: string; review: 'approved' | 'changes' | 'waiting' | ''; conflicts: boolean; comments: number; checks: Check[]; updated: string }
export interface Issue { number: number; title: string; url: string; author: string; labels: string[]; updated: string }
/** How a project stands on GitHub. */
export interface Hub { installed: boolean; user: string | null; name: string | null; remote: boolean; branch: string; base: string; private: boolean; trouble: string | null; here: Pull | null }
export type Stage = 'changes' | 'github' | 'browser' | 'screen' | 'terminal' | 'jobs' | 'gallery';
/** A new version of Ghost, and what is being done about it. */
export interface Update { doing: '' | 'looking' | 'loading' | 'waiting' | 'leaving'; found: { version: string; notes: string; page: string; size: number } | null; done: number; error: string; looked: number; installed: boolean }
