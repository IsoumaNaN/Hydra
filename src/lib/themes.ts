/// <reference types="vite/client" />

import animeWaifuImg from '../assets/themes/anime-waifu.jpg';
import christmasImg from '../assets/themes/christmas.jpg';
import tetImg from '../assets/themes/tet.jpg';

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

export interface ThemePresetMeta {
  id: ThemePresetId;
  name: string;
  subtitle: string;
  category: 'classic' | 'anime' | 'holiday' | 'aesthetic' | 'custom';
  accent: string;
  secondaryAccent: string;
  previewBg: string;
  previewSurface: string;
  previewImage?: string;
  iconName: string;
  defaultEffect: ThemeEffectId;
  forceDark: boolean;
  badgeEmoji: string;
}

export const THEME_ARTWORKS: Partial<Record<ThemePresetId, string>> = {
  'anime-waifu': animeWaifuImg,
  christmas: christmasImg,
  tet: tetImg,
};

export const THEME_PRESETS: ThemePresetMeta[] = [
  {
    id: 'default',
    name: 'Obsidian',
    subtitle: 'Classic dark & light glass',
    category: 'classic',
    accent: '#818cf8',
    secondaryAccent: '#67b8d6',
    previewBg: 'linear-gradient(135deg, #161820, #1f2230)',
    previewSurface: 'rgba(129, 140, 248, 0.14)',
    iconName: 'layers',
    defaultEffect: 'none',
    forceDark: false,
    badgeEmoji: '',
  },
  {
    id: 'anime-waifu',
    name: 'Anime Dusk',
    subtitle: 'Kyoto dusk window',
    category: 'anime',
    accent: '#d88aa4',
    secondaryAccent: '#8ea4c8',
    previewBg: 'linear-gradient(135deg, #12151e, #1f2436)',
    previewSurface: 'rgba(216, 138, 164, 0.16)',
    previewImage: animeWaifuImg,
    iconName: 'sparkles',
    defaultEffect: 'sakura',
    forceDark: true,
    badgeEmoji: '',
  },
  {
    id: 'christmas',
    name: 'Nordic Winter',
    subtitle: 'Giáng Sinh · Frost & brass',
    category: 'holiday',
    accent: '#cca35e',
    secondaryAccent: '#8ba4a8',
    previewBg: 'linear-gradient(135deg, #0e1515, #182727)',
    previewSurface: 'rgba(204, 163, 94, 0.16)',
    previewImage: christmasImg,
    iconName: 'sparkles',
    defaultEffect: 'snow',
    forceDark: true,
    badgeEmoji: '',
  },
  {
    id: 'tet',
    name: 'Lacquer Tết',
    subtitle: 'Tết Nguyên Đán · Sơn mài',
    category: 'holiday',
    accent: '#d6ad5c',
    secondaryAccent: '#b85b56',
    previewBg: 'linear-gradient(135deg, #1a0f10, #2d1719)',
    previewSurface: 'rgba(214, 173, 92, 0.16)',
    previewImage: tetImg,
    iconName: 'flame',
    defaultEffect: 'tet',
    forceDark: true,
    badgeEmoji: '',
  },
  {
    id: 'sakura',
    name: 'Rosé Dusk',
    subtitle: 'Muted twilight sakura',
    category: 'anime',
    accent: '#d48aa6',
    secondaryAccent: '#9b8ec4',
    previewBg: 'linear-gradient(135deg, #17141e, #241b2b)',
    previewSurface: 'rgba(212, 138, 166, 0.15)',
    iconName: 'moon',
    defaultEffect: 'sakura',
    forceDark: true,
    badgeEmoji: '',
  },
  {
    id: 'cyberpunk',
    name: 'Tokyo Midnight',
    subtitle: 'Restrained slate cyan',
    category: 'aesthetic',
    accent: '#7dcfff',
    secondaryAccent: '#9aa5ce',
    previewBg: 'linear-gradient(135deg, #10141f, #1a2135)',
    previewSurface: 'rgba(125, 207, 255, 0.15)',
    iconName: 'terminal',
    defaultEffect: 'none',
    forceDark: true,
    badgeEmoji: '',
  },
  {
    id: 'aurora',
    name: 'Nordic Mist',
    subtitle: 'Deep frost teal',
    category: 'aesthetic',
    accent: '#76b5b0',
    secondaryAccent: '#829ab8',
    previewBg: 'linear-gradient(135deg, #101820, #172630)',
    previewSurface: 'rgba(118, 181, 176, 0.15)',
    iconName: 'star',
    defaultEffect: 'none',
    forceDark: true,
    badgeEmoji: '',
  },
  {
    id: 'forest',
    name: 'Everforest',
    subtitle: 'Calm charcoal sage',
    category: 'aesthetic',
    accent: '#8fb996',
    secondaryAccent: '#c4b082',
    previewBg: 'linear-gradient(135deg, #131a16, #1d2922)',
    previewSurface: 'rgba(143, 185, 150, 0.15)',
    iconName: 'sun',
    defaultEffect: 'fireflies',
    forceDark: true,
    badgeEmoji: '',
  },
  {
    id: 'custom',
    name: 'Custom Studio',
    subtitle: 'Your own wallpaper & accent',
    category: 'custom',
    accent: '#d88aa4',
    secondaryAccent: '#8b96f6',
    previewBg: 'linear-gradient(135deg, #171820, #232532)',
    previewSurface: 'rgba(216, 138, 164, 0.15)',
    iconName: 'palette',
    defaultEffect: 'none',
    forceDark: false,
    badgeEmoji: '',
  },
];

export const ACCENT_SWATCHES: Array<{ name: string; hex: string }> = [
  { name: 'Dusty Rose', hex: '#d88aa4' },
  { name: 'Antique Gold', hex: '#d6ad5c' },
  { name: 'Warm Brass', hex: '#cca35e' },
  { name: 'Ice Cyan', hex: '#7dcfff' },
  { name: 'Soft Indigo', hex: '#8b96f6' },
  { name: 'Sage', hex: '#8fb996' },
  { name: 'Terracotta', hex: '#cf7e6a' },
  { name: 'Lavender', hex: '#b49ae6' },
];

export const EFFECT_OPTIONS: Array<{
  id: ThemeEffectId;
  label: string;
  description: string;
}> = [
  {
    id: 'none',
    label: 'None',
    description: 'Clean static backdrop with zero ambient particles',
  },
  {
    id: 'sakura',
    label: 'Sakura Petals',
    description: 'Delicate pale-rose petals drifting gently on the right',
  },
  {
    id: 'snow',
    label: 'Winter Snow',
    description: 'Fine frosted snow specks drifting calmly in depth',
  },
  {
    id: 'tet',
    label: 'Tết Gold Dust',
    description: 'Subtle antique-gold dust motes and delicate mai petals',
  },
  {
    id: 'sparkles',
    label: 'Soft Glints',
    description: 'Faint starlight glints pulsing slowly',
  },
  {
    id: 'fireflies',
    label: 'Woodland Fireflies',
    description: 'Dim warm sage-gold points floating gently',
  },
];

const PRESET_MAP: Record<string, ThemePresetMeta> = Object.fromEntries(
  THEME_PRESETS.map((preset) => [preset.id, preset]),
);

export function getThemePresetMeta(id: string): ThemePresetMeta {
  return PRESET_MAP[id] ?? THEME_PRESETS[0];
}

export function resolveActiveEffect(
  preset: ThemePresetId,
  effectsEnabled: boolean,
  customEffect: ThemeEffectId,
): ThemeEffectId {
  if (!effectsEnabled) {
    return 'none';
  }
  if (preset === 'custom') {
    return customEffect;
  }
  return getThemePresetMeta(preset).defaultEffect;
}

export function buildLocalImageUrl(
  path: string | null | undefined,
): string | null {
  if (!path) return null;
  const trimmed = path.trim();
  if (!trimmed) return null;
  if (
    trimmed.startsWith('http://') ||
    trimmed.startsWith('https://') ||
    trimmed.startsWith('data:') ||
    trimmed.startsWith('blob:')
  ) {
    return trimmed;
  }
  return `http://hydra-file.localhost/?path=${encodeURIComponent(trimmed)}`;
}
