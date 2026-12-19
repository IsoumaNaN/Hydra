export type SearchScope =
  | 'root'
  | 'files'
  | 'clipboard'
  | 'windows'
  | 'processes'
  | 'settings';

export interface SearchRequest {
  query: string;
  scope: SearchScope;
  limit?: number;
}

export type IconSource =
  | { kind: 'cachedIcon'; value: string }
  | { kind: 'lucide'; value: string }
  | { kind: 'emoji'; value: string }
  | { kind: 'color'; value: string }
  | { kind: 'imageFile'; value: string };

export interface ActionDescriptor {
  id: string;
  title: string;
  shortcut?: string;
  icon?: string;
  destructive?: boolean;
  requiresConfirm?: boolean;
  payload?: unknown;
}

export interface SearchResultItem {
  id: string;
  providerId: string;
  title: string;
  subtitle?: string;
  category: string;
  score: number;
  matchIndices: number[];
  icon: IconSource;
  accessoryText?: string;
  accessoryTag?: string;
  pinned: boolean;
  actions: ActionDescriptor[];
}

export interface CalculatorResult {
  expression: string;
  answer: string;
  secondary?: string;
  colorHex?: string;
  formatLabel: string;
}

export interface SearchResponse {
  query: string;
  scope: SearchScope;
  items: SearchResultItem[];
  calculator?: CalculatorResult | null;
  elapsedMs: number;
}

export interface ExecuteActionRequest {
  providerId: string;
  itemId: string;
  actionId: string;
  payload?: unknown;
}

export type ActionOutcomeKind =
  | 'hide'
  | 'toast'
  | 'navigate'
  | 'refresh'
  | 'confirm'
  | 'noop';

export interface ActionOutcome {
  kind: ActionOutcomeKind;
  message?: string;
  scope?: SearchScope;
  confirmTitle?: string;
  confirmMessage?: string;
  confirmAction?: ExecuteActionRequest;
}

export type ClipboardContentType = 'text' | 'image' | 'color';

export type ClipboardFilter = 'all' | 'text' | 'image' | 'color' | 'pinned';

export type ClipboardActionKind =
  | 'paste'
  | 'copy'
  | 'pin'
  | 'unpin'
  | 'togglePin'
  | 'delete'
  | 'clearUnpinned'
  | 'clear_unpinned';

export interface ClipboardEntry {
  id: number;
  contentType: ClipboardContentType;
  textContent?: string;
  imageUrl?: string;
  sourceApp?: string;
  pinned: boolean;
  createdAt: number;
  charCount?: number;
}

export type FilePreviewKind = 'text' | 'image' | 'binary' | 'directory';

export interface FilePreview {
  path: string;
  name: string;
  isDir: boolean;
  sizeBytes: number;
  modifiedAt: number;
  extension?: string;
  previewKind: FilePreviewKind;
  textSnippet?: string;
  imageUrl?: string;
  childCount?: number;
}

export interface Quicklink {
  id: string;
  name: string;
  keyword: string;
  urlTemplate: string;
  icon?: string;
  builtIn: boolean;
}

export interface IndexStats {
  appCount: number;
  fileCount: number;
  isIndexing: boolean;
  lastIndexedAt: number | null;
}

export type ThemeMode = 'system' | 'dark' | 'light';
export type BackdropMode = 'acrylic' | 'mica' | 'solid';
export type ReindexTarget = 'all' | 'apps' | 'files';

export type ThemePresetId =
  | 'default'
  | 'anime-waifu'
  | 'christmas'
  | 'tet'
  | 'sakura'
  | 'cyberpunk'
  | 'aurora'
  | 'forest'
  | 'custom';

export type ThemeEffectId =
  | 'none'
  | 'sakura'
  | 'snow'
  | 'tet'
  | 'sparkles'
  | 'fireflies';

export type CustomBgPosition = 'right' | 'center' | 'top' | 'left';

export interface AppSettings {
  hotkey: string;
  clipboardHotkey: string;
  theme: ThemeMode;
  backdrop: BackdropMode;
  launchAtStartup: boolean;
  indexedFolders: string[];
  ignorePatterns: string[];
  clipboardEnabled: boolean;
  clipboardMaxItems: number;
  clipboardExcludedApps: string[];
  themePreset: ThemePresetId;
  themeEffects: boolean;
  customAccent: string;
  customBgImage: string | null;
  customBgOpacity: number;
  customBgBlur: number;
  customBgPosition: CustomBgPosition;
  customEffect: ThemeEffectId;
}

export interface ToastEventPayload {
  message: string;
  tone?: 'info' | 'success' | 'warning' | 'error';
}

export type HydraEventName =
  | 'hydra:opened'
  | 'hydra:navigate'
  | 'hydra:index-updated'
  | 'hydra:toast'
  | 'hydra:settings-updated';
