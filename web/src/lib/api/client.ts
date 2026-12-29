import type {
	CronJob,
	FileEntry,
	FirewallRule,
	LiveMetrics,
	SystemService,
	SystemSummary
} from './types';

export interface BackendHealth {
	status: string;
	server: string;
	role: string;
	version: string;
	uiEmbedded: boolean;
	hostname: string;
	uptimeSeconds: number;
}

export interface AuthSessionInfo {
	id: string;
	username: string;
	role: string;
	createdAt: string;
	lastActive: string;
	method: string;
}

export interface AuthMeResponse {
	authenticated: boolean;
	authRequired: boolean;
	totpEnabled: boolean;
	user: AuthSessionInfo | null;
}

export interface LiveFirewallStatus {
	backend: string;
	active: boolean;
	defaultInbound: string;
	rules: FirewallRule[];
}

export interface LiveFileListResponse {
	root: string;
	path: string;
	entries: FileEntry[];
}

export interface LiveFleetNodeView {
	id: string;
	name: string;
	endpoint: string;
	hasToken: boolean;
	region: string;
	connectionMode: string;
	status: string;
	hostname?: string | null;
	version?: string | null;
	lastChecked: string;
}

/**
 * Resolves the Rust daemon API base URL.
 * - In production SPA builds (`web/build/` embedded inside `vpaneld`), uses same-origin (`""`).
 * - In Vite dev mode, only enables live backend if `VITE_VPANEL_API_URL` is set so standalone mock dev stays 404-free.
 */
export function resolveLiveApiBase(): string | null {
	if (typeof window === 'undefined') return null;
	const configured = (import.meta.env.VITE_VPANEL_API_URL as string | undefined)?.trim();
	if (configured) {
		return configured.replace(/\/+$/, '');
	}
	if (import.meta.env.PROD) {
		return '';
	}
	return null;
}

function buildWsUrl(base: string, path: string): string {
	return base
		? `${base.replace(/^http/i, 'ws')}${path}`
		: `${window.location.protocol === 'https:' ? 'wss:' : 'ws:'}//${window.location.host}${path}`;
}

export async function probeLiveBackend(base: string): Promise<BackendHealth | null> {
	try {
		const res = await fetch(`${base}/api/v1/health`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		const data = (await res.json()) as BackendHealth;
		if (data?.status === 'ok' && typeof data.server === 'string') {
			return data;
		}
		return null;
	} catch {
		return null;
	}
}

export async function fetchLiveSystemSummary(base: string): Promise<SystemSummary | null> {
	try {
		const res = await fetch(`${base}/api/v1/system/summary`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemSummary;
	} catch {
		return null;
	}
}

export function connectLiveMetricsWs(
	base: string,
	onMetrics: (metrics: LiveMetrics) => void,
	onDisconnect?: () => void
): WebSocket | null {
	if (typeof window === 'undefined' || typeof WebSocket === 'undefined') return null;
	try {
		const ws = new WebSocket(buildWsUrl(base, '/ws/v1/system/metrics'));
		ws.onmessage = (event) => {
			try {
				const parsed = JSON.parse(String(event.data)) as LiveMetrics;
				if (parsed && typeof parsed.cpuPercent === 'number') {
					onMetrics(parsed);
				}
			} catch {
				// ignore malformed frame
			}
		};
		ws.onclose = () => onDisconnect?.();
		return ws;
	} catch {
		return null;
	}
}

// ---------- Phase 2B: Real Auth (Argon2id + TOTP + HttpOnly Cookie) ----------

export async function fetchLiveAuthMe(base: string): Promise<AuthMeResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/auth/me`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as AuthMeResponse;
	} catch {
		return null;
	}
}

export async function loginLive(
	base: string,
	username: string,
	password: string,
	totpCode?: string
): Promise<{ ok: true; session: AuthSessionInfo } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/login`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ username, password, totpCode: totpCode || undefined })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<AuthSessionInfo> & {
			message?: string;
		};
		if (res.ok && data.id) {
			return { ok: true, session: data as AuthSessionInfo };
		}
		return { ok: false, message: data.message ?? `Authentication failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Unable to reach vpaneld authentication endpoint' };
	}
}

export async function logoutLive(base: string): Promise<void> {
	try {
		await fetch(`${base}/api/v1/auth/logout`, {
			method: 'POST',
			credentials: 'include'
		});
	} catch {
		// ignore network errors on logout
	}
}

// ---------- Phase 2B: Real Linux PTY WebSocket Terminal ----------

export function connectLiveTerminalWs(
	base: string,
	onOutput: (chunk: string) => void,
	onClose?: () => void
): WebSocket | null {
	if (typeof window === 'undefined' || typeof WebSocket === 'undefined') return null;
	try {
		const ws = new WebSocket(buildWsUrl(base, '/ws/v1/terminal'));
		ws.onmessage = (event) => {
			onOutput(String(event.data));
		};
		ws.onclose = () => onClose?.();
		return ws;
	} catch {
		return null;
	}
}

// ---------- Phase 2B: Systemd, Files, Firewall, Cron, Fleet Proxy ----------

export async function fetchLiveServices(base: string, limit = 50): Promise<SystemService[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/services?limit=${limit}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemService[];
	} catch {
		return null;
	}
}

export async function runLiveServiceAction(
	base: string,
	unit: string,
	action: 'start' | 'stop' | 'restart' | 'reload'
): Promise<{ ok: boolean; message: string } | null> {
	try {
		const res = await fetch(
			`${base}/api/v1/services/${encodeURIComponent(unit)}/${encodeURIComponent(action)}`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return (await res.json()) as { ok: boolean; message: string };
	} catch {
		return null;
	}
}

export async function fetchLiveServiceLogs(
	base: string,
	unit: string,
	lines = 80
): Promise<string[] | null> {
	try {
		const res = await fetch(
			`${base}/api/v1/services/${encodeURIComponent(unit)}/logs?lines=${lines}`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (!res.ok) return null;
		return (await res.json()) as string[];
	} catch {
		return null;
	}
}

export async function fetchLiveFiles(
	base: string,
	path = ''
): Promise<LiveFileListResponse | null> {
	try {
		const query = path ? `?path=${encodeURIComponent(path)}` : '';
		const res = await fetch(`${base}/api/v1/files${query}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveFileListResponse;
	} catch {
		return null;
	}
}

export async function fetchLiveFirewall(base: string): Promise<LiveFirewallStatus | null> {
	try {
		const res = await fetch(`${base}/api/v1/firewall`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveFirewallStatus;
	} catch {
		return null;
	}
}

export async function fetchLiveCronJobs(base: string): Promise<CronJob[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/cron`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as CronJob[];
	} catch {
		return null;
	}
}

export async function fetchLiveFleetNodes(base: string): Promise<LiveFleetNodeView[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/fleet/nodes`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveFleetNodeView[];
	} catch {
		return null;
	}
}

export async function registerLiveFleetNode(
	base: string,
	payload: {
		id?: string;
		name: string;
		endpoint: string;
		bearerToken?: string;
		region?: string;
		connectionMode?: string;
	}
): Promise<LiveFleetNodeView | null> {
	try {
		const res = await fetch(`${base}/api/v1/fleet/nodes`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveFleetNodeView;
	} catch {
		return null;
	}
}

// ---------- Phase 3: Real Signed .vpkg Plugin Engine ----------

export interface LivePluginStatus {
	id: string;
	name: string;
	author: string;
	category: string;
	description: string;
	verified: boolean;
	status: 'available' | 'installed';
	enabled: boolean;
	version: string;
	latestVersion: string;
	previousVersion?: string;
	sdkApi: number;
	downloadSizeMb: number;
	installedSizeMb: number;
	uiBundleKb: number;
	sha256Short: string;
	installedAt?: string;
	updateAvailable: boolean;
	uiEntryUrl?: string;
}

export interface LivePluginActionResponse {
	ok: boolean;
	pluginId: string;
	action: string;
	version?: string;
	sha256Short?: string;
	verifiedEd25519: boolean;
	message: string;
}

export async function fetchLivePlugins(base: string): Promise<LivePluginStatus[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/plugins`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LivePluginStatus[];
	} catch {
		return null;
	}
}

export async function installLivePlugin(
	base: string,
	id: string,
	version?: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/plugins/${encodeURIComponent(id)}/install`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(version ? { version } : {})
		});
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function updateLivePlugin(
	base: string,
	id: string,
	approvePermissionDiff = true
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/plugins/${encodeURIComponent(id)}/update`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ approvePermissionDiff })
		});
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function rollbackLivePlugin(
	base: string,
	id: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/plugins/${encodeURIComponent(id)}/rollback`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function toggleLivePlugin(
	base: string,
	id: string,
	enabled: boolean
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/plugins/${encodeURIComponent(id)}/toggle`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ enabled })
		});
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function restartLivePlugin(
	base: string,
	id: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/plugins/${encodeURIComponent(id)}/restart`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function uninstallLivePlugin(
	base: string,
	id: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/plugins/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}
