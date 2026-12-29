import MockIcon from './MockIcon.svelte';

export default new Proxy(
	{},
	{
		get: (_target, prop) => {
			if (prop === '__esModule') return true;
			return MockIcon;
		}
	}
);

export const Archive = MockIcon;
export const ArrowDownLeft = MockIcon;
export const ArrowLeft = MockIcon;
export const ArrowUp = MockIcon;
export const ArrowUpCircle = MockIcon;
export const ArrowUpRight = MockIcon;
export const Activity = MockIcon;
export const AtSign = MockIcon;
export const Box = MockIcon;
export const Check = MockIcon;
export const CheckCircle2 = MockIcon;
export const ChevronRight = MockIcon;
export const Clock = MockIcon;
export const Copy = MockIcon;
export const CornerDownLeft = MockIcon;
export const Cpu = MockIcon;
export const Database = MockIcon;
export const Download = MockIcon;
export const ExternalLink = MockIcon;
export const Eye = MockIcon;
export const EyeOff = MockIcon;
export const FileCode2 = MockIcon;
export const FilePlus2 = MockIcon;
export const FileText = MockIcon;
export const Folder = MockIcon;
export const FolderLock = MockIcon;
export const FolderOpen = MockIcon;
export const FolderPlus = MockIcon;
export const Forward = MockIcon;
export const Globe = MockIcon;
export const HardDrive = MockIcon;
export const Inbox = MockIcon;
export const Info = MockIcon;
export const KeyRound = MockIcon;
export const Languages = MockIcon;
export const Layers = MockIcon;
export const LayoutDashboard = MockIcon;
export const Lock = MockIcon;
export const Mail = MockIcon;
export const MemoryStick = MockIcon;
export const Menu = MockIcon;
export const Monitor = MockIcon;
export const Moon = MockIcon;
export const Network = MockIcon;
export const PackageCheck = MockIcon;
export const Palette = MockIcon;
export const PanelLeftClose = MockIcon;
export const PanelLeftOpen = MockIcon;
export const Play = MockIcon;
export const Plus = MockIcon;
export const Power = MockIcon;
export const Puzzle = MockIcon;
export const RefreshCw = MockIcon;
export const RotateCcw = MockIcon;
export const RotateCw = MockIcon;
export const Save = MockIcon;
export const Search = MockIcon;
export const Server = MockIcon;
export const Settings = MockIcon;
export const Shield = MockIcon;
export const ShieldAlert = MockIcon;
export const ShieldCheck = MockIcon;
export const ShieldOff = MockIcon;
export const SlidersHorizontal = MockIcon;
export const Square = MockIcon;
export const Sun = MockIcon;
export const Terminal = MockIcon;
export const Trash2 = MockIcon;
export const Unlock = MockIcon;
export const UserPlus = MockIcon;
export const Users = MockIcon;
export const X = MockIcon;
export const XCircle = MockIcon;
export const Zap = MockIcon;
