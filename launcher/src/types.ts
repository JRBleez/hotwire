export type Values = Record<string, string>
export type Language =
  | 'en'
  | 'zh-CN'
  | 'zh-TW'
  | 'es'
  | 'pt-BR'
  | 'fr'
  | 'de'
  | 'ru'
  | 'it'
  | 'pl'
  | 'tr'
  | 'ko'
export type Tab = 'Play' | 'Setup' | 'Settings' | 'Runtimes' | 'Console' | 'Credits'
export type ProcessKind = 'play' | 'shaders' | 'profile'
export type SettingsTab = 'graphics' | 'upscaling' | 'keybinds' | 'game' | 'advanced'
export type SprintMode = 'click' | 'hold' | 'tap' | 'holda'
export type PromptStyle = 'auto' | 'keys' | 'xbox' | 'playstation'
export type AutoCenterMode = 'auto' | 'off' | 'on'
export type LogFilter = 'all' | 'game' | 'shaders'
export type PresetId = 'ember' | 'obsidian' | 'paper' | 'zinc' | 'chalk' | 'ink' | 'neon'
export type BackendPresetId = 'ember' | 'obsidian' | 'paper' | 'zinc' | 'chalk'

export interface Paths {
  gameDir: string
  larpExe: string
  dataDir: string
  cacheDir: string
  bindings: string
  shaderReplace: string
}

export interface LaunchOptions {
  console: string
  resolution: string
  skipIntro: boolean
  streamBudget: number | null
  cardBudget: number | null
  keptMipsMb: number | null
  ultimateEdition: boolean
  viceCityPack: boolean
  dlssPreset: string
  dlssInt8: string
  rt: string
  mipBias: number | null
  subrenderWorkers: number
  lazyPipelines: boolean
  perfOverlay: boolean
  hidePipelineBanner: boolean
  autoMinimize: boolean
  minimizeToTray: boolean
  discordPresence: boolean
  gameLanguage: string
  ultrawide: boolean
  allowTearing: boolean
  vsync: boolean
  asyncCompute: boolean
  weatherFix: boolean
  dsTriggers: boolean
  dsTriggerStrength: string
  dsLightbar: string
  dsHaptics: boolean
  dstorageCacheGb: number | null
  useMfgUnlocker: boolean
  mfgUnlocker: string
}

export interface Theme {
  preset: string
  colors: Values
}

export interface Config {
  paths: Paths
  launch: LaunchOptions
  theme: Theme
  language: Language
  /** Hotwire: the first-start credits screen has been shown and acknowledged. */
  creditsSeen?: boolean
  /** Hotwire: the player's answer to sharing atlas data (left out: not asked yet). */
  atlasSharing?: boolean
  /** Hotwire: red and blue "wanted" lights around the window border (on unless turned off). */
  policeLights?: boolean
  /** Hotwire: the colour of the engine's in-game menus (F10). */
  menuAccent?: string
  /** Hotwire: the compatibility layer that starts the game. */
  engine?: EngineId
  /** Hotwire: each engine's own paths, kept while the other one is active. */
  enginePaths?: Partial<Record<EngineId, Paths>>
  /** Hotwire: look for engine updates at start (on unless turned off). */
  autoCheckUpdates?: boolean
  /** Hotwire: offer pre-release / test builds of the engines. */
  includeTestBuilds?: boolean
  /** Hotwire: the graphics card the settings were last tuned for (Recommended for this PC). */
  tunedFor?: string
  /** Hotwire: the graphics card the Enhancements question was answered on. */
  enhancedFor?: string
  nvHeapDismissed?: boolean
  lastSeenVersion?: string
  /** Hotwire: Easy mode (fewer pages, plain words) rather than Advanced. New installs start in Easy. */
  easyMode?: boolean
  /** Hotwire: the window's layout: `desktop` (default), `couch` (controller and TV) or `auto` (Couch from Steam Big Picture). */
  layout?: LayoutChoice
  /** Hotwire: the one-time question about the Couch layout was answered. */
  couchAsked?: boolean
}

export type LayoutChoice = 'desktop' | 'couch' | 'auto'

export type EngineId = 'hotwire'

export interface Definition {
  key: string
  label: string
  description: string
  choices: string[]
  defaultDetail: string | null
  advanced: boolean
  launchOnly: boolean
}

export interface Bootstrap {
  appVersion: string
  /** Hotwire: this build offers atlas sharing. */
  atlasSharingActive?: boolean
  config: Config
  configPath: string
  defaultLaunch: LaunchOptions
  definitions: Definition[]
  notice: string | null
  /** Hotwire: Steam's Big Picture (or a Steam Deck) started this. */
  bigPicture?: boolean
}

export interface UpdateInfo {
  currentVersion: string
  latestVersion: string
  updateAvailable: boolean
  releaseName: string
  releaseUrl: string
  notes: string
  assetUrl: string | null
  assetSize: number | null
  checksumsUrl: string | null
  source?: string
}

export interface UpdateProgress {
  stage: string
  message: string
  bytes: number
  total: number | null
}

export interface Hardware {
  gpu: string | null
  vramBytes: number | null
  logicalCores: number
  os: string
}

export interface ProcessStatus {
  kind: ProcessKind
  active: boolean
  message: string
  done: number | null
  total: number | null
  failed: boolean
  /** Hotwire: the crash report, when a Play run crashed (crashes.rs). */
  crash?: CrashInfo
}

/** crashes.rs CrashInfo. */
export interface CrashInfo {
  id: string
  dir: string
  zip: string | null
  code: string | null
  playedSeconds: number
  diagnosis: string
  steps: string[]
  recent: number
  hasDump: boolean
  summary: string
}

/** crashes.rs Overview. */
export interface CrashOverview {
  stability: { days: number, sessions: number, hours: number, crashes: number, perHour: number | null }
  reports: { id: string, dir: string, zip: string | null, time: number, code: string | null, diagnosis: string }[]
  folder: string
}

export interface LogLine {
  source: string
  text: string
}

export interface StoredLogLine extends LogLine {
  category: 'game' | 'shaders'
  timestamp: string
}

export interface Package {
  id: string
  title: string
  detail: string
  folder: string
  status: 'Verified' | 'Installed' | 'Missing'
  missing: string[]
  mismatched: string[]
}

/** Hotwire: a set of files and what it's for on this PC (enhance.rs). */
export interface Enhancement extends Package {
  name: string
  about: string
  level: 'needed' | 'recommended' | 'optional' | 'unsuited'
  why: string
  /** The setting that uses it now. */
  usedBy: string | null
  without: string
  turnOn: string
  switch: 'useMfgUnlocker' | 'dlssInt8' | null
  download: number
}

export interface Enhancements {
  gpu: string
  items: Enhancement[]
}

export interface RuntimeProgress {
  id: string
  message: string
  bytes: number
  total: number | null
}

export interface PathCheckState {
  state: 'ok' | 'missing' | 'optional' | 'error'
  detail: string
}

export interface ShaderStats {
  translated: number | null
  total: number | null
  cached: number | null
  pipelines: number | null
}

export interface LiveTelemetry {
  startedAt: number | null
  fps: number | null
  frameMs: number | null
}

export interface Bindings {
  sensitivity: number
  nativeAim: boolean
  aimSensitivity: number
  invertY: boolean
  menuMouse: boolean
  prompts: PromptStyle
  keyboardDriving: boolean
  vehicleAutoCenter: AutoCenterMode
  nativeActions: boolean
  wheelWeaponSwitch: boolean
  sprintMode: SprintMode
  keys: Record<string, string[]>
}

export interface BindingsPayload {
  path: string
  exists: boolean
  bindings: Bindings
}

export interface SetupCheck {
  id: string
  title: string
  status: 'ok' | 'warn' | 'bad' | 'info'
  detail: string
  fix?: string | null
  admin: boolean
  reboot: boolean
  /** For fixes the launcher applies itself: the value to set (the resolution). */
  value?: string | null
}

/** Hotwire: the PC as the recommendations see it (tuning.rs). */
export interface Machine {
  gpu: string
  vramGb: number
  ramGb: number
  cpu: string
  threads: number
  nvidia: boolean
  rtx: number | null
}

/** Hotwire: one story save slot (saves.rs). */
export interface SaveSlot {
  name: string
  number: number
  mission: string
  saved: number
  completion: number | null
  autosave: boolean
  bytes: number
}

/** Hotwire: a copy of the whole saves folder (saves.rs). */
export interface Snapshot {
  id: string
  label: string
  taken: number
  dir: string
  slots: SaveSlot[]
}

/** Hotwire: a picture level (picture.rs): Console, Sharp or Pro. */
export interface PictureLevel {
  id: string
  label: string
  about: string
  settings: [string, string][]
}

/** Hotwire: one recommended change: a settings.ini option, a launch option or a picture level. */
export interface TuneChange {
  place: 'setting' | 'launch' | 'picture'
  key: string
  label: string
  from: string
  to: string
  why: string
}

/** Hotwire: a release's notes (the "What's new" window). */
export interface ReleaseNotes {
  name: string
  body: string
  page: string
  test: boolean
}

/** Hotwire: the NVIDIA shader heap upgrade card (nvheap.rs). */
export interface NvHeap {
  nvidia: boolean
  heapMib: number
  targetMib: number
  cacheOwn: boolean
  cacheUnlimited: boolean
  done: boolean
  problem: string | null
}

export interface Tuning {
  machine: Machine
  tier: string
  changes: TuneChange[]
  notes: string[]
}

/** A screen the game can play on (displays.rs). */
export interface DisplayInfo {
  name: string
  connection: string
  kind: 'monitor' | 'tv' | 'projector' | 'laptop'
  width: number
  height: number
  nativeWidth?: number | null
  nativeHeight?: number | null
  refreshHz?: number | null
  primary: boolean
  hdr?: boolean | null
}

export interface SaveSource {
  dataDir: string
  label: string
  slots: number
  newest: number
}

export interface ModAddon {
  name: string
  enabled: boolean
  bytes: number
}

export interface ModsStatus {
  modsDir: string
  loaderDir: string
  kerosene: string | null
  /** Kerosene.asi, not Kerosene.asi.off. */
  keroseneOn: boolean
  /** The mod loader is on (xinput1_4.dll, not xinput1_4.dll.off): mods load at all. */
  modsOn: boolean
  viceHook: boolean
  loader: boolean
  foreignLoader: boolean
  addons: ModAddon[]
}

/** mods.rs ImportResult */
export interface ModImport {
  added: string[]
  missing: string[]
  programs: string[]
}

/** modcheck.rs Checked: whether a dropped file fits Hotwire's engine. */
export interface CheckedMod {
  path: string
  file: string
  name: string
  version: string
  about: string
  verdict: 'fits' | 'unsure' | 'no'
  why: { tone: 'good' | 'note' | 'warn' | 'bad', text: string }[]
  needs: NamedMod[]
  replaces: boolean
  kerosene: boolean
}

/** modstore.rs AddonView: a plugin put in the mods folder by hand. */
export interface AddonMod {
  file: string
  enabled: boolean
  bytes: number
  /** The mod in the list it is. */
  id: string | null
  name: string
  author: string
  about: string
  version: string
  update: string | null
}

/** Players who tried a mod, and how many of them say it works. */
export interface ModTally {
  works: number
  of: number
}

/** modstore.rs Card: a mod in the mod browser. */
export interface ModCard {
  id: string
  name: string
  author: string
  homepage: string
  license: string
  category: string[]
  summary: string
  description: string
  howTo: string
  image: string | null
  version: string
  released: string
  bytes: number
  downloads: number
  stars: number
  status: string
  /** PortWatch's testers: on engines like Hotwire's, and on every engine. */
  report: { near: ModTally, all: ModTally } | null
  needs: string[]
  hotkeys: string[]
  /** Why it has to be installed from its own page. */
  byHand: string | null
  /** It changes the keyboard and mouse controls too. */
  controls: boolean
  helper: boolean
}

export interface NamedMod {
  id: string
  name: string
}

export interface InstalledMod {
  id: string
  name: string
  about: string
  author: string
  version: string
  enabled: boolean
  ownFile: boolean
  waiting: boolean
  helper: boolean
  update: string | null
  missing: NamedMod[]
}

export interface SkippedMod extends NamedMod {
  why: string
}

export interface ModPlan {
  names: NamedMod[]
  switchOff: NamedMod[]
  skipped: SkippedMod[]
  bytes: number
  kerosene: boolean
}

export interface ModOutcome {
  installed: string[]
  switchedOff: string[]
  failed: SkippedMod[]
}

export interface ModPack {
  name: string
  about: string
  mods: string[]
}

export interface KeroseneRelease {
  version: string
  source: string
  zipName: string
  zipUrl: string
  zipBytes: number
  sumsUrl: string
}

/** steam.rs SteamStatus: Hotwire's entry in the Steam library. */
export type SteamStart = 'launcher' | 'game'
export interface SteamStatus {
  found: boolean
  running: boolean
  account: string | null
  added: boolean
  pointsHere: boolean
  targetMissing: boolean
  target: string | null
  start: SteamStart
}
