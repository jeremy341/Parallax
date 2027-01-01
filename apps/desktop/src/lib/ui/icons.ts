/** The icon set: Lucide (@lucide/svelte), 2 px line icons on currentColor, imported by name so unused icons never ship.
 *  Old Phosphor-era names stay as aliases; add new names here, not in pages. */
import type { Component } from 'svelte';
import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
import CalendarIcon from '@lucide/svelte/icons/calendar';
import CameraIcon from '@lucide/svelte/icons/camera';
import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
import ChartLineIcon from '@lucide/svelte/icons/chart-line';
import CheckIcon from '@lucide/svelte/icons/check';
import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
import ChevronLeftIcon from '@lucide/svelte/icons/chevron-left';
import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
import ChevronUpIcon from '@lucide/svelte/icons/chevron-up';
import CircleAlertIcon from '@lucide/svelte/icons/circle-alert';
import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
import CircleDotIcon from '@lucide/svelte/icons/circle-dot';
import ClockIcon from '@lucide/svelte/icons/clock';
import CodeIcon from '@lucide/svelte/icons/code';
import CopyIcon from '@lucide/svelte/icons/copy';
import CpuIcon from '@lucide/svelte/icons/cpu';
import DownloadIcon from '@lucide/svelte/icons/download';
import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
import FolderIcon from '@lucide/svelte/icons/folder';
import GaugeIcon from '@lucide/svelte/icons/gauge';
import GlobeIcon from '@lucide/svelte/icons/globe';
import HouseIcon from '@lucide/svelte/icons/house';
import InfoIcon from '@lucide/svelte/icons/info';
import KeyIcon from '@lucide/svelte/icons/key';
import LaptopIcon from '@lucide/svelte/icons/laptop';
import LayersIcon from '@lucide/svelte/icons/layers';
import LockIcon from '@lucide/svelte/icons/lock';
import LogInIcon from '@lucide/svelte/icons/log-in';
import MessageSquareIcon from '@lucide/svelte/icons/message-square';
import MinusIcon from '@lucide/svelte/icons/minus';
import MonitorIcon from '@lucide/svelte/icons/monitor';
import MoonIcon from '@lucide/svelte/icons/moon';
import PauseIcon from '@lucide/svelte/icons/pause';
import PencilIcon from '@lucide/svelte/icons/pencil';
import PlayIcon from '@lucide/svelte/icons/play';
import PlugIcon from '@lucide/svelte/icons/plug';
import PlugZapIcon from '@lucide/svelte/icons/plug-zap';
import PlusIcon from '@lucide/svelte/icons/plus';
import PowerIcon from '@lucide/svelte/icons/power';
import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
import Rows3Icon from '@lucide/svelte/icons/rows-3';
import ScissorsIcon from '@lucide/svelte/icons/scissors';
import SearchIcon from '@lucide/svelte/icons/search';
import SettingsIcon from '@lucide/svelte/icons/settings';
import ShieldCheckIcon from '@lucide/svelte/icons/shield-check';
import SquareIcon from '@lucide/svelte/icons/square';
import SquareDashedIcon from '@lucide/svelte/icons/square-dashed';
import SunIcon from '@lucide/svelte/icons/sun';
import TableIcon from '@lucide/svelte/icons/table';
import TerminalIcon from '@lucide/svelte/icons/terminal';
import TimerIcon from '@lucide/svelte/icons/timer';
import Trash2Icon from '@lucide/svelte/icons/trash-2';
import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
import WifiOffIcon from '@lucide/svelte/icons/wifi-off';
import XIcon from '@lucide/svelte/icons/x';

export const icons = {
  home: HouseIcon,
  today: HouseIcon,
  calendar: CalendarIcon,
  habits: CalendarIcon,
  folder: FolderIcon,
  projects: FolderIcon,
  'bar-chart': ChartColumnIcon,
  trends: ChartLineIcon,
  code: CodeIcon,
  languages: CodeIcon,
  layers: LayersIcon,
  'message-square': MessageSquareIcon,
  prompts: MessageSquareIcon,
  monitor: MonitorIcon,
  desktop: MonitorIcon,
  computers: LaptopIcon,
  settings: SettingsIcon,
  'circle-dot': CircleDotIcon,
  recording: CircleDotIcon,
  search: SearchIcon,
  plus: PlusIcon,
  x: XIcon,
  close: XIcon,
  check: CheckIcon,
  'check-circle': CircleCheckIcon,
  'chevron-down': ChevronDownIcon,
  'chevron-up': ChevronUpIcon,
  'chevron-left': ChevronLeftIcon,
  'chevron-right': ChevronRightIcon,
  info: InfoIcon,
  'alert-triangle': TriangleAlertIcon,
  warning: TriangleAlertIcon,
  error: CircleAlertIcon,
  'external-link': ExternalLinkIcon,
  external: ExternalLinkIcon,
  trash: Trash2Icon,
  pencil: PencilIcon,
  pause: PauseIcon,
  play: PlayIcon,
  stop: SquareIcon,
  power: PowerIcon,
  sun: SunIcon,
  moon: MoonIcon,
  'wifi-off': WifiOffIcon,
  offline: WifiOffIcon,
  clock: ClockIcon,
  lock: LockIcon,
  refresh: RefreshCwIcon,
  minimize: MinusIcon,
  maximize: SquareIcon,
  restore: CopyIcon,
  'arrow-right': ArrowRightIcon,
  'sign-in': LogInIcon,
  plug: PlugIcon,
  'plug-connected': PlugZapIcon,
  shield: ShieldCheckIcon,
  key: KeyIcon,
  timer: TimerIcon,
  cpu: CpuIcon,
  download: DownloadIcon,
  copy: CopyIcon,
  terminal: TerminalIcon,
  browser: GlobeIcon,
  gauge: GaugeIcon,
  rows: Rows3Icon,
  table: TableIcon,
  camera: CameraIcon,
  cut: ScissorsIcon,
  area: SquareDashedIcon
} satisfies Record<string, Component<any>>;

export type IconName = keyof typeof icons;
