import { useEffect, useState } from 'react';
import {
  Activity,
  AlertCircle,
  AlertTriangle,
  AppWindow,
  Archive,
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpRight,
  Bell,
  Bluetooth,
  BookOpen,
  Braces,
  Bug,
  Calculator,
  Check,
  CheckCircle2,
  Clipboard,
  ClipboardList,
  Clock,
  Code,
  Code2,
  Command,
  Copy,
  Cpu,
  Database,
  Download,
  ExternalLink,
  Eye,
  File,
  FileCode,
  FileImage,
  FileJson,
  FileText,
  Film,
  Flame,
  Folder,
  FolderOpen,
  FolderSearch,
  Globe,
  HardDrive,
  Hash,
  Home,
  Image,
  Info,
  Key,
  Keyboard,
  Layers,
  LayoutGrid,
  LayoutPanelLeft,
  LayoutPanelTop,
  Link,
  Link2,
  List,
  Lock,
  LogOut,
  Mail,
  Maximize2,
  Minimize2,
  Monitor,
  Moon,
  Music,
  Network,
  Package,
  Palette,
  Pin,
  PinOff,
  Pipette,
  Play,
  Plus,
  Power,
  RefreshCw,
  RotateCcw,
  Search,
  Server,
  Settings,
  Shield,
  ShieldAlert,
  Sliders,
  Sparkles,
  Square,
  Star,
  Sun,
  Terminal,
  Trash2,
  Unlink,
  Video,
  Volume1,
  Volume2,
  VolumeX,
  Wifi,
  Wrench,
  X,
  XCircle,
  Zap,
  type LucideIcon,
} from 'lucide-react';
import type { IconSource } from '../types/ipc';

const LUCIDE_ICON_MAP: Record<string, LucideIcon> = {
  activity: Activity,
  alertcircle: AlertCircle,
  alerttriangle: AlertTriangle,
  appwindow: AppWindow,
  archive: Archive,
  arrowdown: ArrowDown,
  arrowleft: ArrowLeft,
  arrowright: ArrowRight,
  arrowup: ArrowUp,
  arrowupright: ArrowUpRight,
  bell: Bell,
  bluetooth: Bluetooth,
  bookopen: BookOpen,
  braces: Braces,
  bug: Bug,
  calculator: Calculator,
  check: Check,
  checkcircle: CheckCircle2,
  checkcircle2: CheckCircle2,
  clipboard: Clipboard,
  clipboardlist: ClipboardList,
  clock: Clock,
  code: Code,
  code2: Code2,
  command: Command,
  copy: Copy,
  cpu: Cpu,
  database: Database,
  download: Download,
  externallink: ExternalLink,
  eye: Eye,
  file: File,
  filearchive: Archive,
  filecode: FileCode,
  fileimage: FileImage,
  filejson: FileJson,
  filetext: FileText,
  film: Film,
  flame: Flame,
  folder: Folder,
  folderopen: FolderOpen,
  foldersearch: FolderSearch,
  github: Code2,
  globe: Globe,
  harddrive: HardDrive,
  hash: Hash,
  home: Home,
  image: Image,
  info: Info,
  key: Key,
  keyboard: Keyboard,
  layers: Layers,
  layoutgrid: LayoutGrid,
  layoutpanelleft: LayoutPanelLeft,
  layoutpaneltop: LayoutPanelTop,
  link: Link,
  link2: Link2,
  list: List,
  lock: Lock,
  logout: LogOut,
  mail: Mail,
  maximize: Maximize2,
  maximize2: Maximize2,
  minimize: Minimize2,
  minimize2: Minimize2,
  monitor: Monitor,
  moon: Moon,
  music: Music,
  network: Network,
  package: Package,
  palette: Palette,
  pin: Pin,
  pinoff: PinOff,
  pipette: Pipette,
  play: Play,
  plus: Plus,
  power: Power,
  refreshcw: RefreshCw,
  restart: RotateCcw,
  rotateccw: RotateCcw,
  search: Search,
  server: Server,
  settings: Settings,
  shield: Shield,
  shieldalert: ShieldAlert,
  sliders: Sliders,
  sparkles: Sparkles,
  square: Square,
  star: Star,
  sun: Sun,
  terminal: Terminal,
  trash: Trash2,
  trash2: Trash2,
  unlink: Unlink,
  video: Video,
  volume1: Volume1,
  volume2: Volume2,
  volumex: VolumeX,
  wifi: Wifi,
  window: AppWindow,
  wrench: Wrench,
  x: X,
  xcircle: XCircle,
  youtube: Video,
  zap: Zap,
};

export function resolveLucideIcon(name?: string): LucideIcon {
  if (!name) return Sparkles;
  const normalized = name.toLowerCase().replace(/[^a-z0-9]/g, '');
  return LUCIDE_ICON_MAP[normalized] ?? Sparkles;
}

export interface LucideIconByNameProps {
  name?: string;
  size?: number;
  strokeWidth?: number;
  className?: string;
}

export function LucideIconByName({
  name,
  size = 16,
  strokeWidth = 1.85,
  className,
}: LucideIconByNameProps) {
  const Icon = resolveLucideIcon(name);
  return <Icon size={size} strokeWidth={strokeWidth} className={className} />;
}

export interface IconRendererProps {
  icon: IconSource;
  size?: number;
  className?: string;
}

export function IconRenderer({
  icon,
  size = 26,
  className = '',
}: IconRendererProps) {
  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [icon.kind, icon.value]);

  if (icon.kind === 'cachedIcon' || icon.kind === 'imageFile') {
    if (!imgFailed && icon.value) {
      return (
        <div
          className={`flex shrink-0 items-center justify-center overflow-hidden rounded-[7px] ${className}`}
          style={{ width: size, height: size }}
        >
          <img
            src={icon.value}
            alt=""
            width={size}
            height={size}
            loading="lazy"
            decoding="async"
            draggable={false}
            onError={() => setImgFailed(true)}
            className="h-full w-full object-contain"
          />
        </div>
      );
    }

    const FallbackIcon = icon.kind === 'cachedIcon' ? AppWindow : File;
    return (
      <div
        className={`flex shrink-0 items-center justify-center rounded-[7px] ${className}`}
        style={{
          width: size,
          height: size,
          background: 'var(--icon-well-bg)',
          color: 'var(--text-secondary)',
        }}
      >
        <FallbackIcon size={Math.round(size * 0.58)} strokeWidth={1.8} />
      </div>
    );
  }

  if (icon.kind === 'color') {
    return (
      <div
        className={`relative shrink-0 overflow-hidden rounded-[7px] ${className}`}
        style={{
          width: size,
          height: size,
          border: '1px solid var(--border-popover)',
          backgroundImage:
            'linear-gradient(45deg, rgba(128,128,128,0.22) 25%, transparent 25%), linear-gradient(-45deg, rgba(128,128,128,0.22) 25%, transparent 25%), linear-gradient(45deg, transparent 75%, rgba(128,128,128,0.22) 75%), linear-gradient(-45deg, transparent 75%, rgba(128,128,128,0.22) 75%)',
          backgroundSize: '8px 8px',
          backgroundPosition: '0 0, 0 4px, 4px -4px, -4px 0',
        }}
      >
        <div
          className="h-full w-full"
          style={{ backgroundColor: icon.value }}
        />
      </div>
    );
  }

  if (icon.kind === 'emoji') {
    return (
      <div
        className={`flex shrink-0 items-center justify-center rounded-[7px] leading-none ${className}`}
        style={{
          width: size,
          height: size,
          background: 'var(--icon-well-bg)',
          fontSize: Math.round(size * 0.6),
        }}
      >
        {icon.value}
      </div>
    );
  }

  const LucideIcon = resolveLucideIcon(icon.value);
  return (
    <div
      className={`flex shrink-0 items-center justify-center rounded-[7px] ${className}`}
      style={{
        width: size,
        height: size,
        background: 'var(--icon-well-bg)',
        color: 'var(--accent)',
      }}
    >
      <LucideIcon size={Math.round(size * 0.58)} strokeWidth={1.85} />
    </div>
  );
}
