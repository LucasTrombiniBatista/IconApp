import { invoke } from "@tauri-apps/api/core";

export type CategoryId = string;
export type Category = {
  id: CategoryId;
  name: string;
  icon: string;
  /** Aparece na pílula; as outras ficam só no painel. */
  onPill: boolean;
};
/** Categoria especial: mostra os apps marcados com estrela. */
export const FAVORITES = "favoritos";
export const MAX_ON_PILL = 5;
/** Categorias que guardam apps. */
export const homes = (categories: Category[]) => categories.filter(({ id }) => id !== FAVORITES);

/** "rosto" ou o id de uma categoria. */
export type Colors = Record<string, string>;
export type Sort = "mostUsed" | "recent";

export type Item = {
  id: string;
  name: string;
  category: CategoryId;
  opens: number;
  /** Aqui ou na Steam, o que for mais recente. */
  lastOpened: number;
  /** Tempo de jogo na Steam. */
  minutes: number | null;
  /** Desinstalado: fica guardado, fora da pílula, e volta se for reinstalado. */
  gone: boolean;
  favorite: boolean;
  /** Pasta dentro da categoria. */
  folder: string | null;
  icon: string | null;
};
export type Snapshot = {
  items: Item[];
  categories: Category[];
  colors: Colors;
  sort: Sort;
  still: boolean;
  pinned: boolean;
  /** Permissão para ler as horas da Steam. */
  steamHours: boolean;
  mode: ModeId | null;
  /** O personagem pode sugerir. */
  suggestions: boolean;
  shortcut: string | null;
};
export type ModeId = "estudar" | "trabalhar" | "jogar";
export const MODES: { id: ModeId; name: string; category: CategoryId }[] = [
  { id: "estudar", name: "Estudar", category: "estudos" },
  { id: "trabalhar", name: "Trabalhar", category: "trabalho" },
  { id: "jogar", name: "Jogar", category: "jogos" },
];
export type Suggestion =
  | { kind: "app"; id: string; name: string; key: string }
  | { kind: "mode"; mode: ModeId; key: string };

export type AiProvider = "claude" | "openai" | "opencode" | "claudeCode" | "codex";
export type AiStatus = { provider: AiProvider | null; model: string | null; hasKey: boolean };
export type AiChange = { id: string; name: string; category: string; folder: string | null; favorite: boolean };
export type AiAction =
  | { kind: "open"; id: string; name: string }
  | { kind: "openMany"; ids: string[]; names: string[] }
  | { kind: "mode"; mode: ModeId | null }
  | { kind: "link"; target: string; label: string }
  | { kind: "organize"; changes: AiChange[]; lines: string[] }
  | { kind: "task"; id: string; name: string; goal: string };
export type AgentUpdate = { kind: "start" | "step" | "done" | "failed"; text: string };
export type Playing = { title: string; artist: string; app: string; playing: boolean; cover: string | null; key: string };
export type AiCall = { id: string; server: string; tool: string; input: Record<string, unknown> };
export type AiTurn = {
  role: "user" | "assistant" | "tool";
  text: string;
  image?: string;
  raw?: unknown;
  results?: { id: string; text: string }[];
};
export type AiReply = { text: string; actions: AiAction[]; call: AiCall | null; raw: unknown; pending: string[] };
export type Block = {
  text: string; x: number; y: number; w: number; h: number;
  line: number; lines: number; background: string; color: string;
};
export type Shot = { blocks: Block[]; scale: number; reader: string; target: string; engine: string; error: string | null };
export type Translation = { target: string; engine: "offline" | "ia"; modifiers: number; key: number; label: string };
export type LanguagePair = { from: string; to: string; size: number };
export const LANGUAGES: [string, string][] = [
  ["pt", "Português"], ["en", "Inglês"], ["es", "Espanhol"], ["fr", "Francês"], ["de", "Alemão"],
  ["it", "Italiano"], ["nl", "Holandês"], ["pl", "Polonês"], ["ru", "Russo"], ["uk", "Ucraniano"],
  ["tr", "Turco"], ["ja", "Japonês"], ["ko", "Coreano"], ["zh", "Chinês"],
];
export const languageName = (code: string) => LANGUAGES.find(([c]) => c === code)?.[1] ?? code;
export type McpServer = { name: string; command: string };

export type Side = "left" | "center" | "right";
export type Settings = {
  side: Side;
  /** Vazio: o principal. */
  monitor: string | null;
  monitors: { id: string; label: string }[];
  autostart: boolean;
  iconsHidden: boolean;
};
/** O que há na área de trabalho e ainda não está aqui. */
export type DesktopScan = { shortcuts: string[]; folders: number; files: number };
export type Draft = {
  path: string;
  name: string;
  category: CategoryId;
  icon: string | null;
  error: string | null;
  /** Desmarcado na revisão: não é guardado. */
  skip?: boolean;
};

export const DEFAULT_COLORS: Colors = {
  rosto: "#D11A38",
  estudos: "#E0AE3C",
  trabalho: "#4C9BFF",
  jogos: "#F0405A",
  criacao: "#B07CFF",
  utilitarios: "#3FBF7F",
  favoritos: "#FFE08A",
};

/** Cores prontas. A primeira livre vai para a próxima categoria criada. */
export const SWATCHES: [string, string][] = [
  ["Carmim", "#D11A38"],
  ["Dourado", "#E0AE3C"],
  ["Azul", "#4C9BFF"],
  ["Verde", "#3FBF7F"],
  ["Roxo", "#B07CFF"],
  ["Laranja", "#FF8A3D"],
  ["Creme", "#F7EEDF"],
];

/** As cores em uso: as escolhidas e, no que faltar, as originais. */
export const fullColors = (categories: Category[], chosen: Colors): Colors =>
  Object.fromEntries(
    ["rosto", ...categories.map(({ id }) => id)].map((key) => [
      key,
      chosen[key] ?? DEFAULT_COLORS[key] ?? DEFAULT_COLORS.rosto,
    ]),
  );

export const inCategory = (item: Item, category: CategoryId) =>
  !item.gone && (category === FAVORITES ? item.favorite : item.category === category);

/** Quanto um app é usado: cada abertura vale o mesmo que uma hora de jogo na Steam. */
const usage = (item: Item) => item.opens + (item.minutes ?? 0) / 60;

/** Os 5 da coluna: favoritos primeiro. Empates são decididos pelo uso mais recente. */
export function topItems(items: Item[], category: CategoryId, sort: Sort) {
  return items
    .filter((item) => inCategory(item, category))
    .sort(
      (a, b) =>
        Number(b.favorite) - Number(a.favorite) ||
        (sort === "mostUsed"
          ? usage(b) - usage(a) || b.lastOpened - a.lastOpened
          : b.lastOpened - a.lastOpened || usage(b) - usage(a)),
    )
    .slice(0, 5);
}

const plain = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Busca sem acentos. Nomes que começam com o texto vêm primeiro, depois os mais usados. */
export function search(items: Item[], query: string) {
  const wanted = plain(query.trim());
  const rank = (item: Item) => {
    const name = plain(item.name);
    if (name.startsWith(wanted)) return 0;
    return name.split(/[^\p{L}\p{N}]+/u).some((word) => word.startsWith(wanted)) ? 1 : 2;
  };
  return items
    .filter((item) => !item.gone && plain(item.name).includes(wanted))
    .sort((a, b) => rank(a) - rank(b) || usage(b) - usage(a) || a.name.localeCompare(b.name, "pt-BR"));
}

/** Uso curto para a lista e por extenso para quem parar o mouse em cima. */
export function usageText({ opens, minutes }: Item): [string, string] {
  const times = opens === 1 ? "Aberto 1 vez" : `Aberto ${opens} vezes`;
  if (!minutes) return [`${opens}×`, times];
  const short = minutes < 60 ? `${minutes} min` : `${Math.round(minutes / 60)} h`;
  return [short, `${short} na Steam. ${times} por aqui`];
}

export const api = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  refresh: () => invoke<Snapshot>("refresh"),
  inspect: (paths: string[]) => invoke<Draft[]>("inspect", { paths }),
  add: (drafts: Draft[]) => invoke<{ snapshot: Snapshot; failed: Draft[] }>("add_items", { drafts }),
  update: ({ id, name, category, folder, favorite }: Item) =>
    invoke<Snapshot>("update_item", { id, name, category, folder, favorite }),
  /** Nome vazio desfaz a pasta. */
  renameFolder: (category: CategoryId, from: string, to: string) =>
    invoke<Snapshot>("rename_folder", { category, from, to }),
  setCategories: (categories: Category[]) => invoke<Snapshot>("set_categories", { categories }),
  remove: (id: string) => invoke<Snapshot>("remove_item", { id }),
  open: (id: string) => invoke<Snapshot>("open_item", { id }),
  setSort: (sort: Sort) => invoke<void>("set_sort", { sort }),
  setColors: (colors: Colors) => invoke<void>("set_colors", { colors }),
  setStill: (still: boolean) => invoke<void>("set_still", { still }),
  setSteamHours: (enabled: boolean) => invoke<Snapshot>("set_steam_hours", { enabled }),
  suggestion: () => invoke<Suggestion | null>("suggestion", { offset: new Date().getTimezoneOffset() }),
  snooze: (key: string, minutes: number) => invoke<void>("snooze", { key, minutes }),
  setMode: (mode: ModeId | null) => invoke<Snapshot>("set_mode", { mode }),
  setSuggestions: (enabled: boolean) => invoke<void>("set_suggestions", { enabled }),
  aiStatus: () => invoke<AiStatus>("ai_status"),
  aiSaveKey: (provider: AiProvider, key: string) => invoke<string[]>("ai_save_key", { provider, key }),
  aiModels: (provider: AiProvider) => invoke<string[]>("ai_models", { provider }),
  aiChoose: (provider: AiProvider, model: string) => invoke<void>("ai_choose", { provider, model }),
  aiForget: (provider: AiProvider) => invoke<void>("ai_forget", { provider }),
  agentStart: (id: string, goal: string) => invoke<void>("agent_start", { id, goal }),
  agentStop: () => invoke<void>("agent_stop"),
  mediaNow: (known: string) => invoke<Playing | null>("media_now", { known }),
  mediaControl: (action: "toggle" | "next" | "previous") => invoke<void>("media_control", { action }),
  aiAccounts: () => invoke<AiProvider[]>("ai_accounts"),
  aiChat: (history: AiTurn[], clock: string) => invoke<AiReply>("ai_chat", { history, clock }),
  mcpServers: () => invoke<McpServer[]>("mcp_servers"),
  mcpAdd: (name: string, command: string) => invoke<number>("mcp_add", { name, command }),
  mcpRemove: (name: string) => invoke<void>("mcp_remove", { name }),
  mcpCall: (server: string, tool: string, input: unknown) => invoke<string>("mcp_call", { server, tool, input }),
  applyChanges: (changes: AiChange[]) => invoke<Snapshot>("apply_changes", { changes }),
  openLink: (target: string) => invoke<void>("open_link", { target }),
  lookScreen: () => invoke<string>("look_screen"),
  translateScreen: () => invoke<void>("translate_screen"),
  overlayShot: () => invoke<Shot | null>("overlay_shot"),
  closeOverlay: () => invoke<void>("close_overlay"),
  translation: () => invoke<Translation>("translation_settings"),
  setTranslation: (translation: Translation) => invoke<Translation>("set_translation", { translation }),
  translateAi: (texts: string[], target: string) => invoke<string[]>("translate_ai", { texts, target }),
  offlineInstalled: () => invoke<LanguagePair[]>("offline_installed"),
  offlineAvailable: () => invoke<LanguagePair[]>("offline_available"),
  offlineDownload: (from: string, to: string) => invoke<LanguagePair>("offline_download", { from, to }),
  offlineRemove: (from: string, to: string) => invoke<void>("offline_remove", { from, to }),
  offlineParts: (from: string, to: string) => invoke<string[]>("offline_parts", { from, to }),
  offlineFile: (from: string, to: string, part: string) => invoke<ArrayBuffer>("offline_file", { from, to, part }),
  setPinned: (pinned: boolean) => invoke<void>("set_pinned", { pinned }),
  setBusy: (busy: boolean) => invoke<void>("set_busy", { busy }),
  settings: () => invoke<Settings>("settings"),
  setPlace: (side: Side, monitor: string | null) => invoke<void>("set_place", { side, monitor }),
  setAutostart: (enabled: boolean) => invoke<void>("set_autostart", { enabled }),
  setIconsVisible: (visible: boolean) => invoke<void>("set_desktop_icons_visible", { visible }),
  desktopScan: () => invoke<DesktopScan>("desktop_scan"),
  findGames: () => invoke<Draft[]>("find_games"),
  openPlace: (place: "desktop" | "trash") => invoke<void>("open_place", { place }),
  /** `false` ou `null` quando a pessoa cancela. */
  saveBackup: (name: string) => invoke<boolean>("save_backup", { name }),
  restoreBackup: () => invoke<Snapshot | null>("restore_backup"),
  pick: () => invoke<string[]>("pick_files"),
  layout: (width: number, height: number) => invoke<void>("layout", { width, height }),
};

export const toRgb = (hex: string) =>
  [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as [number, number, number];
export const toHex = (rgb: number[]) =>
  "#" + rgb.map((v) => v.toString(16).padStart(2, "0")).join("").toUpperCase();

const luminance = (hex: string) =>
  toRgb(hex)
    .map((v) => v / 255)
    .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);

export function contrast(a: string, b: string) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

export const BLACK = "#0B090A";
/** Texto claro ou escuro, o que for mais legível sobre a cor. */
export const textOn = (hex: string) => (contrast(hex, "#FFFFFF") >= contrast(hex, BLACK) ? "#FFFFFF" : BLACK);
