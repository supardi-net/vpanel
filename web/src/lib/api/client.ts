import type {
	AlertChannel,
	ApiToken,
	AuditLogEntry,
	BackupPolicy,
	BackupSnapshot,
	BackupTarget,
	CronJob,
	DeployWebhook,
	DnsRecord,
	DnsZone,
	DockerData,
	DockerSecurityConfig,
	Fail2BanData,
	FileEntry,
	FirewallRule,
	FtpAccount,
	HostingPackage,
	HostingTenant,
	HostSecurityConfig,
	LiveMetrics,
	MailAntiSpamConfig,
	MailDomain,
	MailServerData,
	MailSmtpConfig,
	MariaDbData,
	MariaDbDatabase,
	MariaDbUser,
	NginxData,
	NginxGlobalSecurity,
	NginxSite,
	OsPackageUpdate,
	PanelSettings,
	PanelUser,
	PgBackupSnapshot,
	PgDatabase,
	PgHbaRule,
	PgRole,
	PgTuningConfig,
	PhpRuntimeVersion,
	PhpWordPressData,
	PhpWpSite,
	PostgresData,
	PowerDnsConfig,
	PowerDnsData,
	RedisData,
	S3BackupData,
	SshKey,
	SystemMailerConfig,
	SystemService,
	SystemSummary,
	WebhookDelivery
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

export interface LiveApiMessage {
	ok: boolean;
	message: string;
}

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

/**
 * Resolves the Rust daemon API base URL.
 * - In production SPA builds (`web/build/` embedded inside `vpaneld`), uses same-origin (`""`).
 * - In Vite dev mode, only enables live backend if `VITE_VPANEL_API_URL` is set so standalone mock dev stays 404-free.
 */
export function resolveLiveApiBase(): string | null {
	if (typeof window === 'undefined') return null;
	if ((window as unknown as { __VPANEL_FORCE_MOCK__?: boolean }).__VPANEL_FORCE_MOCK__) {
		return null;
	}
	const configured = (import.meta.env.VITE_VPANEL_API_URL as string | undefined)?.trim();
	if (configured) {
		return configured.replace(/\/+$/, '');
	}
	if (import.meta.env.PROD) {
		return '';
	}
	return null;
}

/**
 * Builds the API prefix for either the local Control Plane (`nodeId` omitted or `'local'`)
 * or a remote headless `vpanel-agent` proxied transparently through `vpaneld`.
 */
export function nodeApiPrefix(base: string, nodeId?: string): string {
	if (!nodeId || nodeId === 'local') {
		return `${base}/api/v1`;
	}
	return `${base}/api/v1/fleet/nodes/${encodeURIComponent(nodeId)}/proxy`;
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

export async function fetchLiveAuthSessions(base: string): Promise<AuthSessionInfo[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/auth/sessions`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as AuthSessionInfo[];
	} catch {
		return null;
	}
}

export async function revokeLiveAuthSession(base: string, id: string): Promise<boolean> {
	try {
		const res = await fetch(`${base}/api/v1/auth/sessions/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function fetchLiveSystemSummary(
	base: string,
	nodeId?: string
): Promise<SystemSummary | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/summary`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemSummary;
	} catch {
		return null;
	}
}

export async function fetchLiveSystemMetrics(
	base: string,
	nodeId?: string
): Promise<LiveMetrics | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/metrics`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveMetrics;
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

// ---------- Auth (Argon2id + TOTP + HttpOnly Cookie) ----------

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

// ---------- Live Linux PTY WebSocket Terminal ----------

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

// ---------- Systemd Services & Journalctl ----------

export async function fetchLiveServices(
	base: string,
	limit = 50,
	nodeId?: string
): Promise<SystemService[] | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/services?limit=${limit}`, {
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
	action: 'start' | 'stop' | 'restart' | 'reload',
	nodeId?: string
): Promise<{ ok: boolean; message: string } | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/services/${encodeURIComponent(unit)}/${encodeURIComponent(action)}`,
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
	lines = 80,
	nodeId?: string
): Promise<string[] | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/services/${encodeURIComponent(unit)}/logs?lines=${lines}`,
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

// ---------- Safe Filesystem CRUD + chmod ----------

export async function fetchLiveFiles(
	base: string,
	path = '',
	nodeId?: string
): Promise<LiveFileListResponse | null> {
	try {
		const query = path ? `?path=${encodeURIComponent(path)}` : '';
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files${query}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveFileListResponse;
	} catch {
		return null;
	}
}

export async function readLiveFile(
	base: string,
	path: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/files/content?path=${encodeURIComponent(path)}`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) {
			return { ok: true, entry: data as FileEntry };
		}
		return { ok: false, message: data.message ?? `Failed to read file (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error reading file' };
	}
}

export async function writeLiveFile(
	base: string,
	path: string,
	content: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/content`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ path, content })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) {
			return { ok: true, entry: data as FileEntry };
		}
		return { ok: false, message: data.message ?? `Failed to save file (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error writing file' };
	}
}

export async function mkdirLive(
	base: string,
	path: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/mkdir`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ path })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) {
			return { ok: true, entry: data as FileEntry };
		}
		return { ok: false, message: data.message ?? `Failed to create folder (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error creating folder' };
	}
}

export async function chmodLive(
	base: string,
	path: string,
	mode: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/chmod`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ path, mode })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) {
			return { ok: true, entry: data as FileEntry };
		}
		return { ok: false, message: data.message ?? `chmod failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error applying chmod' };
	}
}

export async function deleteLiveFile(
	base: string,
	path: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/files?path=${encodeURIComponent(path)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting entry' };
	}
}

// ---------- Firewall CRUD ----------

export async function fetchLiveFirewall(
	base: string,
	nodeId?: string
): Promise<LiveFirewallStatus | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/firewall`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveFirewallStatus;
	} catch {
		return null;
	}
}

export async function addLiveFirewallRule(
	base: string,
	rule: { port: string; protocol: string; action: string; source?: string; comment?: string },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/firewall/rules`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(rule)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Rule applied' : `Firewall rejected (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error applying firewall rule' };
	}
}

export async function deleteLiveFirewallRule(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/firewall/rules/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Rule deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting firewall rule' };
	}
}

// ---------- Cron CRUD ----------

export async function fetchLiveCronJobs(
	base: string,
	nodeId?: string
): Promise<CronJob[] | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/cron`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as CronJob[];
	} catch {
		return null;
	}
}

export async function addLiveCronJob(
	base: string,
	job: { name: string; schedule: string; command: string },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/cron`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(job)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Cron job added' : `Cron failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving cron job' };
	}
}

export async function deleteLiveCronJob(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/cron/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Cron job removed' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting cron job' };
	}
}

// ---------- Multi-Node Fleet Registry & SQLite Audit Logs ----------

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

export async function removeLiveFleetNode(base: string, id: string): Promise<boolean> {
	try {
		const res = await fetch(`${base}/api/v1/fleet/nodes/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function fetchLiveAuditLogs(
	base: string,
	limit = 100
): Promise<AuditLogEntry[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/audit?limit=${limit}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as AuditLogEntry[];
	} catch {
		return null;
	}
}

export async function appendLiveAuditLog(
	base: string,
	entry: { category: string; action: string; target: string; status?: string }
): Promise<void> {
	try {
		await fetch(`${base}/api/v1/audit`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(entry)
		});
	} catch {
		// best-effort background sync
	}
}

// ---------- Phase 3: Real Signed .vpkg Plugin Engine (Local + Remote Agent Proxy) ----------

export async function fetchLivePlugins(
	base: string,
	nodeId?: string
): Promise<LivePluginStatus[] | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins`, {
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
	version?: string,
	nodeId?: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${encodeURIComponent(id)}/install`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(version ? { version } : {})
			}
		);
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function updateLivePlugin(
	base: string,
	id: string,
	approvePermissionDiff = true,
	nodeId?: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${encodeURIComponent(id)}/update`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ approvePermissionDiff })
			}
		);
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function rollbackLivePlugin(
	base: string,
	id: string,
	nodeId?: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${encodeURIComponent(id)}/rollback`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function toggleLivePlugin(
	base: string,
	id: string,
	enabled: boolean,
	nodeId?: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${encodeURIComponent(id)}/toggle`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ enabled })
			}
		);
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function restartLivePlugin(
	base: string,
	id: string,
	nodeId?: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${encodeURIComponent(id)}/restart`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

export async function uninstallLivePlugin(
	base: string,
	id: string,
	nodeId?: string
): Promise<LivePluginActionResponse | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return (await res.json()) as LivePluginActionResponse;
	} catch {
		return null;
	}
}

// ---------- Phase 4: Official Sidecar Plugin Proxy (`vpanel-plugin-nginx`) ----------

export async function fetchLiveNginxState(
	base: string,
	nodeId?: string
): Promise<NginxData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as NginxData;
	} catch {
		return null;
	}
}

export async function createLiveNginxSite(
	base: string,
	payload: {
		domain: string;
		type: NginxSite['type'];
		upstream: string;
		autoSsl: boolean;
		wafEnabled: boolean;
	},
	nodeId?: string
): Promise<{ ok: true; site: NginxSite } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<NginxSite> & { message?: string };
		if (res.ok && data.id) {
			return { ok: true, site: data as NginxSite };
		}
		return { ok: false, message: data.message ?? `Nginx sidecar rejected site (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-nginx sidecar' };
	}
}

export async function updateLiveNginxSite(
	base: string,
	siteId: string,
	patch: Partial<NginxSite>,
	nodeId?: string
): Promise<{ ok: true; site: NginxSite } | { ok: false; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}`,
			{
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<NginxSite> & { message?: string };
		if (res.ok && data.id) {
			return { ok: true, site: data as NginxSite };
		}
		return { ok: false, message: data.message ?? `Nginx update failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-nginx sidecar' };
	}
}

export async function deleteLiveNginxSite(
	base: string,
	siteId: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Removed' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-nginx sidecar' };
	}
}

export async function updateLiveNginxGlobalSecurity(
	base: string,
	sec: NginxGlobalSecurity,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/security`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(sec)
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function verifyLiveNginxTls(
	base: string,
	nodeId?: string
): Promise<NginxData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/tls/check`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as NginxData;
	} catch {
		return null;
	}
}

// ---------- Phase 4 #2: Official Sidecar Plugin Proxy (`vpanel-plugin-docker`) ----------

export async function fetchLiveDockerState(
	base: string,
	nodeId?: string
): Promise<DockerData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as DockerData;
	} catch {
		return null;
	}
}

export async function createLiveDockerContainer(
	base: string,
	payload: {
		name: string;
		image: string;
		ports?: string;
		memoryLimitMb?: number;
		restartPolicy?: string;
		readOnlyRootFs?: boolean;
		nonRootUser?: boolean;
	},
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/containers`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Container deployed' : `Deploy failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-docker sidecar' };
	}
}

export async function controlLiveDockerContainer(
	base: string,
	id: string,
	action: 'start' | 'stop' | 'restart' | 'remove',
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const url =
			action === 'remove'
				? `${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/containers/${encodeURIComponent(id)}`
				: `${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/containers/${encodeURIComponent(id)}/${action}`;
		const res = await fetch(url, {
			method: action === 'remove' ? 'DELETE' : 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `Container ${action}ed` : `Action failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-docker sidecar' };
	}
}

export async function scanLiveDockerImages(
	base: string,
	imageId?: string,
	nodeId?: string
): Promise<DockerData | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/images/scan`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(imageId ? { imageId } : {})
			}
		);
		if (!res.ok) return null;
		return (await res.json()) as DockerData;
	} catch {
		return null;
	}
}

export async function pruneLiveDockerUnused(
	base: string,
	nodeId?: string
): Promise<{ ok: boolean; reclaimedMb?: number; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/prune`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			reclaimedMb?: number;
			message?: string;
		};
		return {
			ok: res.ok && data.ok !== false,
			reclaimedMb: data.reclaimedMb,
			message: data.message ?? 'Pruned unused Docker artifacts'
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-docker sidecar' };
	}
}

export async function updateLiveDockerSecurity(
	base: string,
	sec: DockerSecurityConfig,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/security`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(sec)
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

// ---------- Enterprise Ops: Live Linux Security Audit, Alerts, SMTP Mailer & HMAC Webhooks ----------

export async function fetchLiveSecurityAudit(
	base: string,
	nodeId?: string
): Promise<HostSecurityConfig | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/security/audit`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as HostSecurityConfig;
	} catch {
		return null;
	}
}

export async function updateLiveSecurityPolicy(
	base: string,
	patch: Partial<HostSecurityConfig>,
	nodeId?: string
): Promise<HostSecurityConfig | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/security/policy`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		if (!res.ok) return null;
		return (await res.json()) as HostSecurityConfig;
	} catch {
		return null;
	}
}

export async function applyLiveSecurityBaseline(
	base: string,
	nodeId?: string
): Promise<{ ok: boolean; config: HostSecurityConfig; appliedControls: string[]; message: string } | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/security/baseline`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as {
			ok: boolean;
			config: HostSecurityConfig;
			appliedControls: string[];
			message: string;
		};
	} catch {
		return null;
	}
}

export async function fetchLiveAlertChannels(base: string): Promise<AlertChannel[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/channels`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as AlertChannel[];
	} catch {
		return null;
	}
}

export async function createLiveAlertChannel(
	base: string,
	payload: {
		name: string;
		type: AlertChannel['type'];
		gateway?: AlertChannel['gateway'];
		target: string;
		events: string[];
	}
): Promise<AlertChannel | null> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/channels`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		if (!res.ok) return null;
		return (await res.json()) as AlertChannel;
	} catch {
		return null;
	}
}

export async function toggleLiveAlertChannel(
	base: string,
	id: string,
	enabled?: boolean
): Promise<AlertChannel | null> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/channels/${encodeURIComponent(id)}`, {
			method: 'PATCH',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(enabled === undefined ? {} : { enabled })
		});
		if (!res.ok) return null;
		return (await res.json()) as AlertChannel;
	} catch {
		return null;
	}
}

export async function testLiveAlertChannel(base: string, id: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/channels/${encodeURIComponent(id)}/test`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Alert delivered' : `Test failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error testing alert channel' };
	}
}

export async function deleteLiveAlertChannel(base: string, id: string): Promise<boolean> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/channels/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function fetchLiveSystemMailer(base: string): Promise<SystemMailerConfig | null> {
	try {
		const res = await fetch(`${base}/api/v1/mailer`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemMailerConfig;
	} catch {
		return null;
	}
}

export async function saveLiveSystemMailer(
	base: string,
	cfg: SystemMailerConfig
): Promise<SystemMailerConfig | null> {
	try {
		const res = await fetch(`${base}/api/v1/mailer`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(cfg)
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemMailerConfig;
	} catch {
		return null;
	}
}

export async function testLiveSystemMailer(
	base: string,
	recipient: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/v1/mailer/test`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ recipient })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'SMTP verified' : `SMTP test failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error testing SMTP mailer' };
	}
}

export async function fetchLiveDeployWebhooks(base: string): Promise<DeployWebhook[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/webhooks/deploy`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as DeployWebhook[];
	} catch {
		return null;
	}
}

export async function createLiveDeployWebhook(
	base: string,
	payload: {
		name: string;
		source: DeployWebhook['source'];
		targetType: DeployWebhook['targetType'];
		targetName: string;
		branch: string;
	}
): Promise<{ webhook: DeployWebhook; secret: string } | null> {
	try {
		const res = await fetch(`${base}/api/v1/webhooks/deploy`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		if (!res.ok) return null;
		return (await res.json()) as { webhook: DeployWebhook; secret: string };
	} catch {
		return null;
	}
}

export async function toggleLiveDeployWebhook(base: string, id: string): Promise<boolean> {
	try {
		const res = await fetch(`${base}/api/v1/webhooks/deploy/${encodeURIComponent(id)}`, {
			method: 'PATCH',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({})
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function testLiveDeployWebhook(
	base: string,
	id: string
): Promise<{ ok: boolean; delivery?: WebhookDelivery; message?: string }> {
	try {
		const res = await fetch(`${base}/api/v1/webhooks/deploy/${encodeURIComponent(id)}/test`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<WebhookDelivery> & {
			message?: string;
		};
		if (res.ok && data.id) {
			return { ok: true, delivery: data as WebhookDelivery };
		}
		return { ok: false, message: data.message ?? `Test dispatch failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error testing deploy webhook' };
	}
}

export async function rotateLiveDeployWebhookSecret(
	base: string,
	id: string
): Promise<{ ok: boolean; secret?: string; secretPrefix?: string } | null> {
	try {
		const res = await fetch(`${base}/api/v1/webhooks/deploy/${encodeURIComponent(id)}/rotate`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as { ok: boolean; secret?: string; secretPrefix?: string };
	} catch {
		return null;
	}
}

export async function deleteLiveDeployWebhook(base: string, id: string): Promise<boolean> {
	try {
		const res = await fetch(`${base}/api/v1/webhooks/deploy/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return res.ok;
	} catch {
		return false;
	}
}

// ---------- Phase 4: Official Sidecar Plugin #3 (`vpanel-plugin-postgres`) ----------

export async function fetchLivePostgresState(
	base: string,
	nodeId?: string
): Promise<PostgresData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as PostgresData;
	} catch {
		return null;
	}
}

export async function createLivePgDatabase(
	base: string,
	payload: { name: string; owner: string; encoding: string; extensions: string[] },
	nodeId?: string
): Promise<{ ok: true; database: PgDatabase } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/databases`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<PgDatabase> & { message?: string };
		if (res.ok && data.name) {
			return { ok: true, database: data as PgDatabase };
		}
		return { ok: false, message: data.message ?? `PostgreSQL rejected database (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-postgres sidecar' };
	}
}

export async function dropLivePgDatabase(
	base: string,
	name: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/databases/${encodeURIComponent(name)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `Dropped database ${name}` : `Drop failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error dropping PostgreSQL database' };
	}
}

export async function toggleLivePgExtension(
	base: string,
	dbName: string,
	extension: string,
	enabled: boolean,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/databases/${encodeURIComponent(dbName)}/extensions`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ extension, enabled })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `Updated extension ${extension}` : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating PostgreSQL extension' };
	}
}

export async function createLivePgBackup(
	base: string,
	dbName: string,
	format: 'custom' | 'sql.gz',
	nodeId?: string
): Promise<{ ok: true; snapshot: PgBackupSnapshot } | { ok: false; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/databases/${encodeURIComponent(dbName)}/backup`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ format })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<PgBackupSnapshot> & {
			message?: string;
		};
		if (res.ok && data.filename) {
			return { ok: true, snapshot: data as PgBackupSnapshot };
		}
		return { ok: false, message: data.message ?? `pg_dump failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error running pg_dump' };
	}
}

export async function createLivePgRole(
	base: string,
	payload: {
		name: string;
		password?: string;
		createDb: boolean;
		superuser: boolean;
		connectionLimit: number;
	},
	nodeId?: string
): Promise<{ ok: true; role: PgRole } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/roles`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<PgRole> & { message?: string };
		if (res.ok && data.name) {
			return { ok: true, role: data as PgRole };
		}
		return { ok: false, message: data.message ?? `Create role failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-postgres sidecar' };
	}
}

export async function dropLivePgRole(
	base: string,
	name: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/roles/${encodeURIComponent(name)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `Dropped role ${name}` : `Drop failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error dropping PostgreSQL role' };
	}
}

export async function addLivePgHbaRule(
	base: string,
	rule: Omit<PgHbaRule, 'id'>,
	nodeId?: string
): Promise<PgHbaRule | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/hba`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(rule)
		});
		if (!res.ok) return null;
		return (await res.json()) as PgHbaRule;
	} catch {
		return null;
	}
}

export async function deleteLivePgHbaRule(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/hba/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function updateLivePgTuning(
	base: string,
	patch: Partial<PgTuningConfig>,
	nodeId?: string
): Promise<PgTuningConfig | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/tuning`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		if (!res.ok) return null;
		return (await res.json()) as PgTuningConfig;
	} catch {
		return null;
	}
}

// ---------- Phase 4: Official Sidecar Plugin #4 (`vpanel-plugin-backup` / Restic) ----------

export async function fetchLiveBackupState(
	base: string,
	nodeId?: string
): Promise<S3BackupData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as S3BackupData;
	} catch {
		return null;
	}
}

export async function createLiveBackupPolicy(
	base: string,
	input: Omit<BackupPolicy, 'id' | 'enabled' | 'lastRun' | 'lastSizeMb'>,
	nodeId?: string
): Promise<{ ok: true; policy: BackupPolicy } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/policies`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(input)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<BackupPolicy> & {
			message?: string;
		};
		if (res.ok && data.id) {
			return { ok: true, policy: data as BackupPolicy };
		}
		return { ok: false, message: data.message ?? `Create policy failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-backup sidecar' };
	}
}

export async function deleteLiveBackupPolicy(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/policies/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function runLiveBackupPolicy(
	base: string,
	id: string,
	nodeId?: string
): Promise<
	{ ok: true; snapshot: BackupSnapshot; message: string } | { ok: false; message: string }
> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/policies/${encodeURIComponent(id)}/run`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			snapshot?: BackupSnapshot;
			message?: string;
		};
		if (res.ok && data.ok && data.snapshot) {
			return {
				ok: true,
				snapshot: data.snapshot,
				message: data.message ?? `Snapshot ${data.snapshot.shortId} created`
			};
		}
		return { ok: false, message: data.message ?? `Backup run failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-backup sidecar' };
	}
}

export async function restoreLiveBackupSnapshot(
	base: string,
	id: string,
	mode: 'sandbox' | 'original',
	nodeId?: string
): Promise<LiveApiMessage & { destPath?: string; restoredFiles?: number }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/snapshots/${encodeURIComponent(id)}/restore`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ mode })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			destPath?: string;
			restoredFiles?: number;
		};
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Snapshot restored' : `Restore failed (HTTP ${res.status})`),
			destPath: data.destPath,
			restoredFiles: data.restoredFiles
		};
	} catch {
		return { ok: false, message: 'Network error restoring snapshot' };
	}
}

export async function deleteLiveBackupSnapshot(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/snapshots/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Snapshot pruned' : `Prune failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error pruning snapshot' };
	}
}

export async function createLiveBackupTarget(
	base: string,
	input: Omit<BackupTarget, 'id' | 'status' | 'encrypted'> & {
		accessKey?: string;
		secretKey?: string;
	},
	nodeId?: string
): Promise<{ ok: true; target: BackupTarget } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/targets`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(input)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<BackupTarget> & {
			message?: string;
		};
		if (res.ok && data.id) {
			return { ok: true, target: data as BackupTarget };
		}
		return { ok: false, message: data.message ?? `Add target failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-backup sidecar' };
	}
}

export async function deleteLiveBackupTarget(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/targets/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Target removed' : `Remove failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing target' };
	}
}

export async function testLiveBackupTarget(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage & { latencyMs?: number }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/targets/${encodeURIComponent(id)}/test`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			latencyMs?: number;
		};
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Connection OK' : `Test failed (HTTP ${res.status})`),
			latencyMs: data.latencyMs
		};
	} catch {
		return { ok: false, message: 'Network error testing backup target' };
	}
}

export async function fetchLiveBackupRecoveryKey(
	base: string,
	nodeId?: string
): Promise<string | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/vault/recovery-key`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (!res.ok) return null;
		const data = (await res.json()) as { recoveryKey?: string };
		return data.recoveryKey ?? null;
	} catch {
		return null;
	}
}

export async function checkLiveBackupVault(
	base: string,
	nodeId?: string
): Promise<LiveApiMessage & { lastIntegrityCheck?: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/vault/check`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			lastIntegrityCheck?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			message:
				data.message ?? (res.ok ? 'Repository integrity OK' : `Check failed (HTTP ${res.status})`),
			lastIntegrityCheck: data.lastIntegrityCheck
		};
	} catch {
		return { ok: false, message: 'Network error running restic check' };
	}
}

// ---------- Core Self-Update Engine (`vpaneld` & `vpanel-agent`) ----------

export interface CoreUpdateStatus {
	currentVersion: string;
	latestVersion: string;
	latestTag: string;
	updateAvailable: boolean;
	channel: string;
	role: string;
	arch: string;
	runtime: 'systemd' | 'docker' | 'standalone' | string;
	canSelfUpdate: boolean;
	assetName: string;
	assetUrl?: string | null;
	assetSizeBytes?: number | null;
	checksumUrl?: string | null;
	releaseUrl: string;
	releaseNotes: string;
	publishedAt?: string | null;
	checkedAt: string;
	hasRollbackBinary: boolean;
	error?: string | null;
}

export interface CoreUpdateApplyResult {
	ok: boolean;
	dryRun?: boolean;
	previousVersion?: string;
	targetVersion?: string;
	sha256?: string;
	verifiedSha256?: boolean;
	restarting?: boolean;
	updatedBinaries?: string[];
	message: string;
}

export async function checkLiveCoreUpdate(
	base: string,
	nodeId?: string
): Promise<CoreUpdateStatus | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/update/check`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as CoreUpdateStatus;
	} catch {
		return null;
	}
}

export async function applyLiveCoreUpdate(
	base: string,
	options: { targetTag?: string; dryRun?: boolean } = {},
	nodeId?: string
): Promise<CoreUpdateApplyResult> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/update/apply`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(options)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<CoreUpdateApplyResult>;
		return {
			ok: res.ok && data.ok === true,
			dryRun: data.dryRun,
			previousVersion: data.previousVersion,
			targetVersion: data.targetVersion,
			sha256: data.sha256,
			verifiedSha256: data.verifiedSha256,
			restarting: data.restarting,
			updatedBinaries: data.updatedBinaries,
			message:
				data.message ?? (res.ok ? 'Core update completed' : `Core update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error contacting vPanel updater' };
	}
}

export async function rollbackLiveCoreUpdate(
	base: string,
	nodeId?: string
): Promise<CoreUpdateApplyResult> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/update/rollback`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<CoreUpdateApplyResult>;
		return {
			ok: res.ok && data.ok === true,
			restarting: data.restarting,
			message:
				data.message ?? (res.ok ? 'Rollback triggered' : `Rollback failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error triggering rollback' };
	}
}

// ---------- Live Core Users, Scoped API Tokens, SSH Keys, Cron Run/Toggle, Firewall Toggle & OS Updates ----------

export async function fetchLiveUsers(base: string): Promise<PanelUser[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/users`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as PanelUser[];
	} catch {
		return null;
	}
}

export async function createLiveUser(
	base: string,
	input: Omit<PanelUser, 'id' | 'lastLogin' | 'status'> & { password?: string }
): Promise<
	{ ok: true; user: PanelUser; generatedPassword?: string } | { ok: false; message: string }
> {
	try {
		const res = await fetch(`${base}/api/v1/users`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(input)
		});
		const data = (await res.json().catch(() => ({}))) as {
			user?: PanelUser;
			generatedPassword?: string;
			message?: string;
		};
		if (res.ok && data.user) {
			return { ok: true, user: data.user, generatedPassword: data.generatedPassword };
		}
		return { ok: false, message: data.message ?? `Failed creating user (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error creating user' };
	}
}

export async function toggleLiveUserStatus(
	base: string,
	id: string
): Promise<{ ok: true; user: PanelUser } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${base}/api/v1/users/${encodeURIComponent(id)}/toggle-status`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<PanelUser> & { message?: string };
		if (res.ok && data.id) {
			return { ok: true, user: data as PanelUser };
		}
		return { ok: false, message: data.message ?? `Toggle failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error updating user status' };
	}
}

export async function toggleLiveUserTotp(
	base: string,
	id: string
): Promise<
	{ ok: true; user: PanelUser; totpSecret?: string; otpauthUri?: string } | { ok: false; message: string }
> {
	try {
		const res = await fetch(`${base}/api/v1/users/${encodeURIComponent(id)}/toggle-totp`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			user?: PanelUser;
			totpSecret?: string;
			otpauthUri?: string;
			message?: string;
		};
		if (res.ok && data.user) {
			return {
				ok: true,
				user: data.user,
				totpSecret: data.totpSecret,
				otpauthUri: data.otpauthUri
			};
		}
		return { ok: false, message: data.message ?? `2FA update failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error updating 2FA status' };
	}
}

export async function fetchLiveApiTokens(base: string): Promise<ApiToken[] | null> {
	try {
		const res = await fetch(`${base}/api/v1/auth/tokens`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as ApiToken[];
	} catch {
		return null;
	}
}

export async function createLiveApiToken(
	base: string,
	input: { name: string; scopes: string[]; expiresDays: number }
): Promise<{ ok: true; token: ApiToken; secret: string } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/tokens`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(input)
		});
		const data = (await res.json().catch(() => ({}))) as {
			token?: ApiToken;
			secret?: string;
			message?: string;
		};
		if (res.ok && data.token && data.secret) {
			return { ok: true, token: data.token, secret: data.secret };
		}
		return { ok: false, message: data.message ?? `Create token failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error issuing API token' };
	}
}

export async function revokeLiveApiToken(base: string, id: string): Promise<boolean> {
	try {
		const res = await fetch(`${base}/api/v1/auth/tokens/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function fetchLiveSshKeys(base: string, nodeId?: string): Promise<SshKey[] | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/ssh-keys`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as SshKey[];
	} catch {
		return null;
	}
}

export async function addLiveSshKey(
	base: string,
	input: { label: string; username: string; publicKey: string },
	nodeId?: string
): Promise<{ ok: true; key: SshKey } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/ssh-keys`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(input)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<SshKey> & { message?: string };
		if (res.ok && data.id) {
			return { ok: true, key: data as SshKey };
		}
		return { ok: false, message: data.message ?? `Add SSH key failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error adding SSH key' };
	}
}

export async function deleteLiveSshKey(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/ssh-keys/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'SSH key deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting SSH key' };
	}
}

export async function toggleLiveCronJob(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/cron/${encodeURIComponent(id)}/toggle`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Cron toggled' : `Toggle failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error toggling cron job' };
	}
}

export async function runLiveCronJob(
	base: string,
	id: string,
	nodeId?: string
): Promise<{
	ok: boolean;
	exitCode: number;
	output: string;
	ranAt: string;
	durationMs: number;
}> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/cron/${encodeURIComponent(id)}/run`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			exitCode?: number;
			output?: string;
			ranAt?: string;
			durationMs?: number;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			exitCode: data.exitCode ?? (res.ok ? 0 : 1),
			output: data.output ?? data.message ?? `Execution failed (HTTP ${res.status})`,
			ranAt: data.ranAt ?? 'Just now',
			durationMs: data.durationMs ?? 0
		};
	} catch {
		return {
			ok: false,
			exitCode: -1,
			output: 'Network error running cron job',
			ranAt: 'Just now',
			durationMs: 0
		};
	}
}

export async function toggleLiveFirewallGlobal(
	base: string,
	enabled: boolean,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/firewall/toggle`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ enabled })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message:
				data.message ??
				(res.ok ? `Firewall ${enabled ? 'enabled' : 'disabled'}` : `Toggle failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error toggling host firewall' };
	}
}

export async function fetchLiveOsUpdates(
	base: string,
	nodeId?: string
): Promise<OsPackageUpdate[] | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/os-updates`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as OsPackageUpdate[];
	} catch {
		return null;
	}
}

export async function applyLiveOsUpdates(
	base: string,
	securityOnly: boolean,
	nodeId?: string
): Promise<LiveApiMessage & { upgradedCount?: number }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/os-updates/apply`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ securityOnly })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			upgradedCount?: number;
		};
		return {
			ok: res.ok && data.ok === true,
			upgradedCount: data.upgradedCount,
			message:
				data.message ?? (res.ok ? 'OS updates applied' : `OS update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error applying OS updates' };
	}
}

// ---------- Persisted Node Settings & Real SFTP Chroot Accounts ----------

export async function fetchLiveSettings(
	base: string,
	nodeId?: string
): Promise<PanelSettings | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/settings`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as PanelSettings;
	} catch {
		return null;
	}
}

export async function updateLiveSettings(
	base: string,
	patch: Partial<PanelSettings>,
	nodeId?: string
): Promise<{
	ok: boolean;
	settings?: PanelSettings;
	appliedHostActions?: string[];
	message: string;
}> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/settings`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			settings?: PanelSettings;
			appliedHostActions?: string[];
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			settings: data.settings,
			appliedHostActions: data.appliedHostActions,
			message: data.message ?? (res.ok ? 'Settings saved' : `Save failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving node settings' };
	}
}

export async function fetchLiveSftpAccounts(
	base: string,
	nodeId?: string
): Promise<FtpAccount[] | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/sftp-accounts`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as FtpAccount[];
	} catch {
		return null;
	}
}

export async function createLiveSftpAccount(
	base: string,
	payload: {
		username: string;
		protocol: FtpAccount['protocol'];
		rootDirectory: string;
		access: FtpAccount['access'];
		quotaGb: number;
		password?: string;
	},
	nodeId?: string
): Promise<{
	ok: boolean;
	account?: FtpAccount;
	generatedPassword?: string | null;
	sshdConfigWritten?: boolean;
	message: string;
}> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/sftp-accounts`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			account?: FtpAccount;
			generatedPassword?: string | null;
			sshdConfigWritten?: boolean;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			account: data.account,
			generatedPassword: data.generatedPassword,
			sshdConfigWritten: data.sshdConfigWritten,
			message: data.message ?? (res.ok ? 'SFTP account created' : `Create failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error creating SFTP/FTPS account' };
	}
}

export async function toggleLiveSftpAccount(
	base: string,
	id: string,
	nodeId?: string
): Promise<{ ok: boolean; account?: FtpAccount; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/sftp-accounts/${encodeURIComponent(id)}/toggle`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			account?: FtpAccount;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			account: data.account,
			message: data.message ?? (res.ok ? 'Account status updated' : `Toggle failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error toggling SFTP account status' };
	}
}

export async function deleteLiveSftpAccount(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/sftp-accounts/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'SFTP account removed' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting SFTP account' };
	}
}

// ---------- Live Customer Hosting Portal (:2083) & Admin WHM Hosting (:8443) ----------

export interface LivePortalMeResponse {
	authenticated: boolean;
	impersonated: boolean;
	serverHostname: string;
	serverIpv4: string;
	portalPort: number;
	tenant: HostingTenant | null;
	package: HostingPackage | null;
}

export async function fetchLivePortalMe(base = ''): Promise<LivePortalMeResponse | null> {
	try {
		const res = await fetch(`${base}/api/portal/v1/me`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		const ct = res.headers.get('content-type') ?? '';
		if (!ct.includes('application/json')) return null;
		return (await res.json()) as LivePortalMeResponse;
	} catch {
		return null;
	}
}

export async function loginLivePortal(
	identifier: string,
	password: string,
	base = ''
): Promise<{
	ok: boolean;
	tenant?: HostingTenant;
	package?: HostingPackage | null;
	impersonated?: boolean;
	message: string;
}> {
	try {
		const res = await fetch(`${base}/api/portal/v1/auth/login`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ identifier, password })
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tenant?: HostingTenant;
			package?: HostingPackage | null;
			impersonated?: boolean;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			tenant: data.tenant,
			package: data.package,
			impersonated: data.impersonated,
			message: data.message ?? (res.ok ? 'Signed in' : `Sign-in failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach Customer Hosting Portal server' };
	}
}

export async function exchangeLivePortalSso(
	token: string,
	base = ''
): Promise<{
	ok: boolean;
	tenant?: HostingTenant;
	package?: HostingPackage | null;
	impersonated?: boolean;
	message: string;
}> {
	try {
		const res = await fetch(`${base}/api/portal/v1/auth/sso`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ token })
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tenant?: HostingTenant;
			package?: HostingPackage | null;
			impersonated?: boolean;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			tenant: data.tenant,
			package: data.package,
			impersonated: data.impersonated,
			message: data.message ?? (res.ok ? 'SSO active' : `SSO failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error verifying SSO token' };
	}
}

export async function logoutLivePortal(base = ''): Promise<void> {
	try {
		await fetch(`${base}/api/portal/v1/auth/logout`, {
			method: 'POST',
			credentials: 'include'
		});
	} catch {
		// ignore
	}
}

export async function forgotLivePortalPassword(
	identifier: string,
	base = ''
): Promise<{
	ok: boolean;
	delivery?: 'email' | 'manual-link';
	resetUrl?: string;
	via?: string;
	message: string;
}> {
	try {
		const res = await fetch(`${base}/api/portal/v1/auth/forgot`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ identifier })
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			delivery?: 'email' | 'manual-link';
			resetUrl?: string;
			via?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			delivery: data.delivery,
			resetUrl: data.resetUrl,
			via: data.via,
			message: data.message ?? (res.ok ? 'Reset link issued' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error requesting password reset' };
	}
}

export async function changeLivePortalPassword(
	currentPassword: string,
	newPassword: string,
	base = ''
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/auth/change-password`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ currentPassword, newPassword })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Password updated' : `Update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating password' };
	}
}

export async function addLivePortalDomain(
	domain: string,
	base = ''
): Promise<{ ok: boolean; tenant?: HostingTenant; message: string }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/domains`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ domain })
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tenant?: HostingTenant;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			tenant: data.tenant,
			message: data.message ?? (res.ok ? 'Domain added' : `Add failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error adding addon domain' };
	}
}

export async function removeLivePortalDomain(
	domain: string,
	base = ''
): Promise<{ ok: boolean; tenant?: HostingTenant; message: string }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/domains/${encodeURIComponent(domain)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tenant?: HostingTenant;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			tenant: data.tenant,
			message: data.message ?? (res.ok ? 'Domain removed' : `Remove failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing addon domain' };
	}
}

export async function fetchLiveAdminHostingState(
	base: string
): Promise<{ packages: HostingPackage[]; tenants: HostingTenant[] } | null> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as { packages: HostingPackage[]; tenants: HostingTenant[] };
	} catch {
		return null;
	}
}

export async function createLiveHostingTenant(
	base: string,
	payload: {
		username: string;
		ownerEmail: string;
		primaryDomain: string;
		packageId: string;
		password?: string;
	}
): Promise<{
	ok: boolean;
	tenant?: HostingTenant;
	generatedPassword?: string | null;
	message: string;
}> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/tenants`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tenant?: HostingTenant;
			generatedPassword?: string | null;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			tenant: data.tenant,
			generatedPassword: data.generatedPassword,
			message: data.message ?? (res.ok ? 'Hosting account created' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error provisioning hosting account' };
	}
}

export async function toggleLiveHostingTenantSuspend(
	base: string,
	id: string,
	suspended: boolean,
	reason?: string
): Promise<{ ok: boolean; tenant?: HostingTenant; message: string }> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/tenants/${encodeURIComponent(id)}/suspend`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ suspended, reason })
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tenant?: HostingTenant;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			tenant: data.tenant,
			message: data.message ?? (res.ok ? 'Account status updated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating account status' };
	}
}

export async function deleteLiveHostingTenant(base: string, id: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/tenants/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Account terminated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error terminating account' };
	}
}

export async function issueLiveHostingSsoToken(
	base: string,
	id: string
): Promise<{ ok: boolean; token?: string; portalUrl?: string; message?: string }> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/tenants/${encodeURIComponent(id)}/sso-token`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			token?: string;
			portalUrl?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			token: data.token,
			portalUrl: data.portalUrl,
			message: data.message
		};
	} catch {
		return { ok: false, message: 'Network error issuing SSO token' };
	}
}

export async function createLiveHostingPackage(
	base: string,
	pkg: Omit<HostingPackage, 'id'>
): Promise<HostingPackage | null> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/packages`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(pkg)
		});
		if (!res.ok) return null;
		return (await res.json()) as HostingPackage;
	} catch {
		return null;
	}
}

export async function deleteLiveHostingPackage(base: string, id: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/packages/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Package deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting hosting package' };
	}
}

// ---------- Phase 4: Official Sidecar Plugin #5 (`vpanel-plugin-mail` / Mail Server Suite) ----------

export async function fetchLiveMailState(
	base: string,
	nodeId?: string
): Promise<MailServerData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as MailServerData;
	} catch {
		return null;
	}
}

export interface LiveMailDeliverabilityCheck {
	id: string;
	title: string;
	passed: boolean;
	points: number;
	maxPoints: number;
	detail: string;
	hint: string;
}

export interface LiveMailDeliverabilityReport {
	score: number;
	maxScore: number;
	grade: string;
	dkimMilterActive: boolean;
	headerPrivacyActive: boolean;
	postfixHostname: string;
	checks: LiveMailDeliverabilityCheck[];
	checkedAt: string;
}

export async function fetchLiveMailDeliverability(
	base: string,
	nodeId?: string
): Promise<LiveMailDeliverabilityReport | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/deliverability`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (!res.ok) return null;
		return (await res.json()) as LiveMailDeliverabilityReport;
	} catch {
		return null;
	}
}

export async function createLiveMailDomain(
	base: string,
	payload: {
		domain: string;
		defaultQuotaGb: number;
		maxMailboxes: number;
		catchAll: boolean;
		dkimBits?: 2048 | 4096;
	},
	nodeId?: string
): Promise<{ ok: boolean; domain?: MailDomain; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/domains`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			domain?: MailDomain;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			domain: data.domain,
			message: data.message ?? (res.ok ? 'Mail domain added' : `Add failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-mail sidecar' };
	}
}

export async function deleteLiveMailDomain(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/domains/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Mail domain removed' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing mail domain' };
	}
}

export async function verifyLiveMailDomainDns(
	base: string,
	id: string,
	nodeId?: string
): Promise<{ ok: boolean; domain?: MailDomain; allVerified?: boolean; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/domains/${encodeURIComponent(id)}/verify-dns`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			domain?: MailDomain;
			allVerified?: boolean;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			domain: data.domain,
			allVerified: data.allVerified,
			message: data.message ?? (res.ok ? 'DNS checked' : `Verify failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error verifying mail DNS' };
	}
}

export async function rotateLiveMailDomainDkim(
	base: string,
	id: string,
	bits: 2048 | 4096,
	nodeId?: string
): Promise<{ ok: boolean; domain?: MailDomain; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/domains/${encodeURIComponent(id)}/rotate-dkim`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ bits })
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			domain?: MailDomain;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			domain: data.domain,
			message: data.message ?? (res.ok ? 'DKIM rotated' : `Rotate failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error rotating DKIM key' };
	}
}

export async function updateLiveMailDomainPolicy(
	base: string,
	id: string,
	patch: Partial<Pick<MailDomain, 'defaultQuotaGb' | 'maxMailboxes' | 'rateLimitPerHour' | 'catchAll'>>,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/domains/${encodeURIComponent(id)}/policy`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function createLiveMailMailbox(
	base: string,
	payload: { localPart: string; domain: string; quotaGb: number; password?: string },
	nodeId?: string
): Promise<{
	ok: boolean;
	generatedPassword?: string | null;
	recoveryKey?: string | null;
	encrypted?: boolean;
	message: string;
}> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			generatedPassword?: string | null;
			recoveryKey?: string | null;
			encrypted?: boolean;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			generatedPassword: data.generatedPassword,
			recoveryKey: data.recoveryKey,
			encrypted: data.encrypted,
			message: data.message ?? (res.ok ? 'Mailbox created' : `Create failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error creating mailbox' };
	}
}

export async function toggleLiveMailMailbox(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(id)}/toggle`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function deleteLiveMailMailbox(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function createLiveMailAlias(
	base: string,
	payload: { localPart: string; domain: string; destination: string },
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/aliases`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function deleteLiveMailAlias(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/aliases/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function flushLiveMailQueue(base: string, nodeId?: string): Promise<boolean> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/queue/flush`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function deleteLiveMailQueueItem(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/queue/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function updateLiveMailAntiSpam(
	base: string,
	patch: Partial<MailAntiSpamConfig>,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/antispam`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function updateLiveMailSmtp(
	base: string,
	patch: Partial<MailSmtpConfig>,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/smtp`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		return res.ok;
	} catch {
		return false;
	}
}

export type WebmailFolder = 'inbox' | 'sent' | 'drafts' | 'junk' | 'trash';

export interface WebmailFolderCounts {
	inbox: number;
	inboxUnread: number;
	sent: number;
	drafts: number;
	junk: number;
	trash: number;
}

export interface WebmailAttachmentInfo {
	index: number;
	filename: string;
	contentType: string;
	sizeBytes: number;
}

export interface WebmailMessageSummary {
	id: string;
	folder: WebmailFolder;
	from: string;
	to: string;
	cc: string;
	subject: string;
	date: string;
	timestamp: number;
	snippet: string;
	unread: boolean;
	hasDkim: boolean;
	dkimDomain?: string | null;
	dkimSelector?: string | null;
	attachmentCount?: number;
	sizeBytes: number;
}

export interface WebmailHeader {
	name: string;
	value: string;
}

export interface WebmailMessageDetail {
	id: string;
	folder: WebmailFolder;
	from: string;
	to: string;
	cc: string;
	subject: string;
	date: string;
	timestamp: number;
	messageId: string;
	textBody: string;
	htmlBody?: string | null;
	unread: boolean;
	hasDkim: boolean;
	dkimSignature?: string | null;
	dkimDomain?: string | null;
	dkimSelector?: string | null;
	headers: WebmailHeader[];
	rawHeaders: string;
	attachments?: WebmailAttachmentInfo[];
	sizeBytes: number;
}

export interface WebmailSessionMe {
	authenticated: boolean;
	mailbox?: string;
	domain?: string;
	encrypted?: boolean;
	totpEnabled?: boolean;
	quotaGb?: number;
	usedMb?: number;
}

export async function fetchLiveWebmailMe(base: string): Promise<WebmailSessionMe | null> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/me`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as WebmailSessionMe;
	} catch {
		return null;
	}
}

export async function loginLiveWebmail(
	base: string,
	payload: { email: string; password: string; totpCode?: string }
): Promise<{
	ok: boolean;
	totpRequired?: boolean;
	totpEnabled?: boolean;
	mailbox?: string;
	domain?: string;
	encrypted?: boolean;
	message: string;
}> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/login`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			totpRequired?: boolean;
			totpEnabled?: boolean;
			mailbox?: string;
			domain?: string;
			encrypted?: boolean;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			totpRequired: data.totpRequired === true,
			totpEnabled: data.totpEnabled === true,
			mailbox: data.mailbox,
			domain: data.domain,
			encrypted: data.encrypted,
			message: data.message ?? (res.ok ? 'Signed in to Webmail' : `Sign-in failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach standalone Webmail service' };
	}
}

export async function setupLiveWebmailTotp(
	base: string
): Promise<{ ok: boolean; secret?: string; otpauthUri?: string; message: string }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/totp/setup`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			secret?: string;
			otpauthUri?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			secret: data.secret,
			otpauthUri: data.otpauthUri,
			message: data.message ?? (res.ok ? '2FA secret generated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error setting up 2FA' };
	}
}

export async function verifyLiveWebmailTotp(
	base: string,
	code: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/totp/verify`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ code })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? '2FA enabled' : `Verification failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error verifying 2FA code' };
	}
}

export async function disableLiveWebmailTotp(
	base: string,
	payload: { password: string; code: string }
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/totp/disable`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? '2FA disabled' : `Disable failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error disabling 2FA' };
	}
}

export async function saveLiveWebmailDraft(
	base: string,
	payload: { to?: string; cc?: string; subject?: string; body?: string }
): Promise<{ ok: boolean; counts?: WebmailFolderCounts; message: string }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/drafts`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			counts?: WebmailFolderCounts;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			counts: data.counts,
			message: data.message ?? (res.ok ? 'Draft saved' : `Save failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving draft' };
	}
}

export async function markAllLiveWebmailRead(
	base: string,
	folder: WebmailFolder
): Promise<{ ok: boolean; counts?: WebmailFolderCounts; message: string }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/folders/${encodeURIComponent(folder)}/mark-all-read`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			counts?: WebmailFolderCounts;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			counts: data.counts,
			message: data.message ?? (res.ok ? 'Marked all read' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error marking messages read' };
	}
}

export async function emptyLiveWebmailFolder(
	base: string,
	folder: 'trash' | 'junk'
): Promise<{ ok: boolean; counts?: WebmailFolderCounts; message: string }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/folders/${encodeURIComponent(folder)}/empty`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			counts?: WebmailFolderCounts;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			counts: data.counts,
			message: data.message ?? (res.ok ? `Emptied ${folder}` : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: `Network error emptying ${folder}` };
	}
}

export async function logoutLiveWebmail(base: string): Promise<boolean> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/logout`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		return res.ok;
	} catch {
		return false;
	}
}

export async function changeLiveWebmailPassword(
	base: string,
	payload: { currentPassword: string; newPassword: string }
): Promise<{ ok: boolean; recoveryKey?: string; message: string }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/change-password`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			recoveryKey?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			recoveryKey: data.recoveryKey,
			message: data.message ?? (res.ok ? 'Password rotated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error changing mailbox password' };
	}
}

export async function recoverLiveWebmailWithKey(
	base: string,
	payload: { email: string; recoveryKey: string; newPassword: string }
): Promise<{ ok: boolean; recoveryKey?: string; message: string }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/auth/recover`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			recoveryKey?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			recoveryKey: data.recoveryKey,
			message: data.message ?? (res.ok ? 'Vault recovered' : `Recovery failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error recovering encrypted mailbox' };
	}
}

export async function fetchLiveWebmailSieve(base: string): Promise<{
	ok: boolean;
	autoResponder?: LiveMailAutoResponder;
	rules: LiveMailSieveRule[];
}> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/sieve`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			autoResponder?: LiveMailAutoResponder;
			rules?: LiveMailSieveRule[];
		};
		return {
			ok: res.ok && data.ok === true,
			autoResponder: data.autoResponder,
			rules: data.rules ?? []
		};
	} catch {
		return { ok: false, rules: [] };
	}
}

export async function saveLiveWebmailAutoResponder(
	base: string,
	payload: {
		enabled: boolean;
		subject: string;
		body: string;
		startDate?: string;
		endDate?: string;
	}
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/autoresponder`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Saved Out-of-Office settings' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving Out-of-Office settings' };
	}
}

export async function createLiveWebmailSieveRule(
	base: string,
	payload: {
		name: string;
		matchField: LiveMailSieveRule['matchField'];
		matchValue: string;
		action: LiveMailSieveRule['action'];
		target?: string;
	}
): Promise<{ ok: boolean; rule?: LiveMailSieveRule; message: string }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/sieve-rules`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			rule?: LiveMailSieveRule;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			rule: data.rule,
			message: data.message ?? (res.ok ? 'Filter rule added' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error adding filter rule' };
	}
}

export async function deleteLiveWebmailSieveRule(
	base: string,
	ruleId: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/sieve-rules/${encodeURIComponent(ruleId)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Filter rule removed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing filter rule' };
	}
}

export async function fetchLiveWebmailMessages(
	base: string,
	folder: WebmailFolder,
	query = ''
): Promise<{
	ok: boolean;
	unauthorized?: boolean;
	counts?: WebmailFolderCounts;
	messages?: WebmailMessageSummary[];
	message?: string;
}> {
	try {
		const params = new URLSearchParams({ folder });
		if (query.trim()) params.set('q', query.trim());
		const res = await fetch(`${base}/api/webmail/v1/messages?${params.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (res.status === 401) {
			return { ok: false, unauthorized: true, message: 'Webmail session expired' };
		}
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			counts?: WebmailFolderCounts;
			messages?: WebmailMessageSummary[];
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			counts: data.counts,
			messages: data.messages ?? [],
			message: data.message
		};
	} catch {
		return { ok: false, message: 'Could not reach standalone Webmail service' };
	}
}

export async function fetchLiveWebmailMessage(
	base: string,
	id: string,
	folder: WebmailFolder
): Promise<{
	ok: boolean;
	unauthorized?: boolean;
	counts?: WebmailFolderCounts;
	message?: WebmailMessageDetail;
	error?: string;
}> {
	try {
		const params = new URLSearchParams({ folder });
		const res = await fetch(
			`${base}/api/webmail/v1/messages/${encodeURIComponent(id)}?${params.toString()}`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (res.status === 401) {
			return { ok: false, unauthorized: true, error: 'Webmail session expired' };
		}
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			counts?: WebmailFolderCounts;
			message?: WebmailMessageDetail | string;
		};
		if (res.ok && data.ok === true && typeof data.message === 'object' && data.message !== null) {
			return { ok: true, counts: data.counts, message: data.message };
		}
		return {
			ok: false,
			error: typeof data.message === 'string' ? data.message : `Failed to open message (HTTP ${res.status})`
		};
	} catch {
		return { ok: false, error: 'Network error reading email message' };
	}
}

export async function sendLiveWebmailMessage(
	base: string,
	payload: {
		to: string;
		cc?: string;
		subject: string;
		body: string;
		inReplyTo?: string;
		attachments?: { filename: string; contentType: string; dataBase64: string }[];
	}
): Promise<{
	ok: boolean;
	unauthorized?: boolean;
	deliveryMode?: string;
	counts?: WebmailFolderCounts;
	message: string;
}> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/send`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		if (res.status === 401) {
			return { ok: false, unauthorized: true, message: 'Webmail session expired' };
		}
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			deliveryMode?: string;
			counts?: WebmailFolderCounts;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			deliveryMode: data.deliveryMode,
			counts: data.counts,
			message: data.message ?? (res.ok ? 'Message sent' : `Send failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error sending email' };
	}
}

export async function markLiveWebmailRead(
	base: string,
	id: string,
	folder: WebmailFolder,
	unread: boolean
): Promise<{ ok: boolean; counts?: WebmailFolderCounts }> {
	try {
		const res = await fetch(`${base}/api/webmail/v1/messages/${encodeURIComponent(id)}/read`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ folder, unread })
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			counts?: WebmailFolderCounts;
		};
		return { ok: res.ok && data.ok === true, counts: data.counts };
	} catch {
		return { ok: false };
	}
}

export async function deleteLiveWebmailMessage(
	base: string,
	id: string,
	folder: WebmailFolder
): Promise<{ ok: boolean; counts?: WebmailFolderCounts; message: string }> {
	try {
		const params = new URLSearchParams({ folder });
		const res = await fetch(
			`${base}/api/webmail/v1/messages/${encodeURIComponent(id)}?${params.toString()}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			counts?: WebmailFolderCounts;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			counts: data.counts,
			message: data.message ?? (res.ok ? 'Message deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting message' };
	}
}

// ---------- Phase 4: Official Sidecar Plugin #6 (`vpanel-plugin-dns` / Authoritative DNS) ----------

export async function fetchLiveDnsState(
	base: string,
	nodeId?: string
): Promise<PowerDnsData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as PowerDnsData;
	} catch {
		return null;
	}
}

export async function createLiveDnsZone(
	base: string,
	payload: {
		domain: string;
		template: 'web' | 'web-mail' | 'blank';
		dnssec: boolean;
		serverIp?: string;
	},
	nodeId?: string
): Promise<{ ok: boolean; zone?: DnsZone; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/zones`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			zone?: DnsZone;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			zone: data.zone,
			message: data.message ?? (res.ok ? 'DNS zone created' : `Create failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-dns sidecar' };
	}
}

export async function deleteLiveDnsZone(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/zones/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'DNS zone removed' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing DNS zone' };
	}
}

export async function toggleLiveDnsZoneSec(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/zones/${encodeURIComponent(id)}/dnssec`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function addLiveDnsRecord(
	base: string,
	zoneId: string,
	record: Omit<DnsRecord, 'id'>,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/zones/${encodeURIComponent(zoneId)}/records`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(record)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Record added' : `Add failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error adding DNS record' };
	}
}

export async function deleteLiveDnsRecord(
	base: string,
	zoneId: string,
	recordId: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/zones/${encodeURIComponent(zoneId)}/records/${encodeURIComponent(recordId)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function updateLiveDnsConfig(
	base: string,
	patch: Partial<PowerDnsConfig>,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/config`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'DNS config saved' : `Save failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving DNS config' };
	}
}

// ---------- Phase 4 Daily Ops Essentials (All 6 Official Sidecars) ----------

export async function changeLiveMailMailboxPassword(
	base: string,
	id: string,
	password?: string,
	nodeId?: string
): Promise<{ ok: boolean; generatedPassword?: string | null; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(id)}/password`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(password ? { password } : {})
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			generatedPassword?: string | null;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			generatedPassword: data.generatedPassword,
			message: data.message ?? (res.ok ? 'Mailbox password updated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error changing mailbox password' };
	}
}

export async function updateLiveMailMailboxQuota(
	base: string,
	id: string,
	quotaGb: number,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(id)}`,
			{
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ quotaGb })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Quota updated' : `Update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating mailbox quota' };
	}
}

export async function toggleLiveMailAlias(
	base: string,
	id: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/aliases/${encodeURIComponent(id)}/toggle`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function updateLivePgRole(
	base: string,
	name: string,
	patch: { password?: string; connectionLimit?: number; createDb?: boolean },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/roles/${encodeURIComponent(name)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Role updated' : `Update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating PostgreSQL role' };
	}
}

export async function restoreLivePgBackup(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/backups/${encodeURIComponent(id)}/restore`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Database restored' : `Restore failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error restoring PostgreSQL backup' };
	}
}

export async function deleteLivePgBackup(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/postgres-db/proxy/backups/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Backup deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting PostgreSQL backup' };
	}
}

export async function updateLiveDnsRecord(
	base: string,
	zoneId: string,
	recordId: string,
	record: Omit<DnsRecord, 'id'>,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/zones/${encodeURIComponent(zoneId)}/records/${encodeURIComponent(recordId)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(record)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'DNS record updated' : `Update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating DNS record' };
	}
}

export async function exportLiveDnsZone(
	base: string,
	zoneId: string,
	nodeId?: string
): Promise<{ ok: boolean; filename?: string; content?: string; message?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/zones/${encodeURIComponent(zoneId)}/export`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			filename?: string;
			content?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			filename: data.filename,
			content: data.content,
			message: data.message
		};
	} catch {
		return { ok: false, message: 'Network error exporting DNS zone' };
	}
}

export async function queryLiveDnsRecord(
	base: string,
	domain: string,
	type: string,
	nodeId?: string
): Promise<{ ok: boolean; server?: string; answers: string[]; message?: string }> {
	try {
		const params = new URLSearchParams({ domain, type });
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/powerdns/proxy/query?${params.toString()}`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			server?: string;
			answers?: string[];
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			server: data.server,
			answers: data.answers ?? [],
			message: data.message
		};
	} catch {
		return { ok: false, answers: [], message: 'Network error running live dig query' };
	}
}

export async function fetchLiveNginxSiteConfig(
	base: string,
	siteId: string,
	nodeId?: string
): Promise<{ ok: boolean; path?: string; config?: string; message?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}/config`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			path?: string;
			config?: string;
			message?: string;
		};
		return {
			ok: res.ok && typeof data.config === 'string',
			path: data.path,
			config: data.config,
			message: data.message
		};
	} catch {
		return { ok: false, message: 'Network error loading Nginx vhost config' };
	}
}

export async function saveLiveNginxSiteConfig(
	base: string,
	siteId: string,
	config: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}/config`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ config })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Nginx config saved' : `Save failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving Nginx config' };
	}
}

export async function fetchLiveNginxSiteLogs(
	base: string,
	siteId: string,
	nodeId?: string
): Promise<{ ok: boolean; accessLines: string[]; errorLines: string[] }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}/logs`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			accessLines?: string[];
			errorLines?: string[];
		};
		return {
			ok: res.ok && data.ok === true,
			accessLines: data.accessLines ?? [],
			errorLines: data.errorLines ?? []
		};
	} catch {
		return { ok: false, accessLines: [], errorLines: [] };
	}
}

export async function reloadLiveNginx(base: string, nodeId?: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/reload`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'nginx -t passed & reloaded' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-nginx' };
	}
}

export interface LiveDockerContainerInspect {
	id: string;
	name: string;
	image: string;
	user: string;
	restartPolicy: string;
	env: { key: string; value: string; redacted: boolean }[];
	mounts: { type: string; source: string; destination: string; rw: boolean }[];
	networks: string[];
}

export async function fetchLiveDockerContainerLogs(
	base: string,
	containerId: string,
	nodeId?: string
): Promise<string[]> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/containers/${encodeURIComponent(containerId)}/logs`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (!res.ok) return [];
		const data = (await res.json()) as unknown;
		return Array.isArray(data) ? data.map(String) : [];
	} catch {
		return [];
	}
}

export async function inspectLiveDockerContainer(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveDockerContainerInspect | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/containers/${encodeURIComponent(id)}/inspect`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (!res.ok) return null;
		const data = (await res.json()) as LiveDockerContainerInspect & { ok?: boolean };
		return data.ok ? data : null;
	} catch {
		return null;
	}
}

export async function pullLiveDockerImage(
	base: string,
	image: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/images/pull`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ image })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? `Pulled ${image}` : `Pull failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error pulling Docker image' };
	}
}

export async function deleteLiveDockerImage(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/images/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Image deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting Docker image' };
	}
}

export async function deleteLiveDockerVolume(
	base: string,
	name: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/volumes/${encodeURIComponent(name)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Volume deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting Docker volume' };
	}
}

export async function updateLiveBackupPolicy(
	base: string,
	id: string,
	patch: {
		name?: string;
		sources?: string;
		schedule?: string;
		retentionDaily?: number;
		retentionWeekly?: number;
		enabled?: boolean;
	},
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/policies/${encodeURIComponent(id)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Policy updated' : `Update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating backup policy' };
	}
}

export async function updateLiveBackupTarget(
	base: string,
	id: string,
	patch: {
		name?: string;
		endpoint?: string;
		bucket?: string;
		accessKey?: string;
		secretKey?: string;
	},
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/targets/${encodeURIComponent(id)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Target updated' : `Update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating backup target' };
	}
}

export async function listLiveBackupSnapshotFiles(
	base: string,
	id: string,
	nodeId?: string
): Promise<{ ok: boolean; files: string[]; message?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/s3-backup/proxy/snapshots/${encodeURIComponent(id)}/files`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			files?: string[];
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			files: data.files ?? [],
			message: data.message
		};
	} catch {
		return { ok: false, files: [], message: 'Network error listing snapshot files' };
	}
}

// ---------- Advanced Tier: Mail OOO/Sieve/Attachments, Nginx Auth/Redirects/ACME, Docker Stacks ----------

export function webmailAttachmentDownloadUrl(
	base: string,
	messageId: string,
	attachmentIndex: number,
	folder: WebmailFolder
): string {
	const params = new URLSearchParams({ folder });
	return `${base}/api/webmail/v1/messages/${encodeURIComponent(messageId)}/attachments/${attachmentIndex}?${params.toString()}`;
}

export interface LiveMailAutoResponder {
	mailbox: string;
	enabled: boolean;
	subject: string;
	body: string;
	startDate?: string | null;
	endDate?: string | null;
}

export interface LiveMailSieveRule {
	id: string;
	mailbox: string;
	name: string;
	enabled: boolean;
	matchField: 'from' | 'to' | 'subject' | 'header';
	matchValue: string;
	action: 'move' | 'flag' | 'discard' | 'redirect';
	target: string;
}

export async function fetchLiveMailboxSieve(
	base: string,
	mailboxId: string,
	nodeId?: string
): Promise<{
	ok: boolean;
	autoResponder?: LiveMailAutoResponder;
	rules: LiveMailSieveRule[];
	sieveScript: string;
}> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(mailboxId)}/sieve`,
			{ headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			autoResponder?: LiveMailAutoResponder;
			rules?: LiveMailSieveRule[];
			sieveScript?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			autoResponder: data.autoResponder,
			rules: data.rules ?? [],
			sieveScript: data.sieveScript ?? ''
		};
	} catch {
		return { ok: false, rules: [], sieveScript: '' };
	}
}

export async function saveLiveMailboxAutoResponder(
	base: string,
	mailboxId: string,
	payload: {
		enabled: boolean;
		subject: string;
		body: string;
		startDate?: string;
		endDate?: string;
	},
	nodeId?: string
): Promise<{ ok: boolean; sieveScript?: string; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(mailboxId)}/autoresponder`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			sieveScript?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			sieveScript: data.sieveScript,
			message: data.message ?? (res.ok ? 'Auto-responder saved' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving auto-responder' };
	}
}

export async function createLiveMailboxSieveRule(
	base: string,
	mailboxId: string,
	payload: {
		name: string;
		matchField: LiveMailSieveRule['matchField'];
		matchValue: string;
		action: LiveMailSieveRule['action'];
		target?: string;
	},
	nodeId?: string
): Promise<{ ok: boolean; rule?: LiveMailSieveRule; sieveScript?: string; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(mailboxId)}/sieve-rules`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			rule?: LiveMailSieveRule;
			sieveScript?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			rule: data.rule,
			sieveScript: data.sieveScript,
			message: data.message ?? (res.ok ? 'Sieve rule added' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error adding Sieve rule' };
	}
}

export async function deleteLiveMailboxSieveRule(
	base: string,
	mailboxId: string,
	ruleId: string,
	nodeId?: string
): Promise<{ ok: boolean; sieveScript?: string; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/mailboxes/${encodeURIComponent(mailboxId)}/sieve-rules/${encodeURIComponent(ruleId)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			sieveScript?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			sieveScript: data.sieveScript,
			message: data.message ?? (res.ok ? 'Sieve rule removed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing Sieve rule' };
	}
}

export async function addLiveNginxBasicAuth(
	base: string,
	siteId: string,
	payload: { path: string; realm?: string; username: string; password: string },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}/basic-auth`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'HTTP Basic Auth added & reloaded' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error adding HTTP Basic Auth' };
	}
}

export async function deleteLiveNginxBasicAuth(
	base: string,
	siteId: string,
	ruleId: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}/basic-auth/${encodeURIComponent(ruleId)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function addLiveNginxRedirect(
	base: string,
	siteId: string,
	payload: { fromPath: string; toUrl: string; statusCode: number; preserveQuery: boolean },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}/redirects`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Redirect rule saved & reloaded' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error adding redirect rule' };
	}
}

export async function deleteLiveNginxRedirect(
	base: string,
	siteId: string,
	ruleId: string,
	nodeId?: string
): Promise<boolean> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/sites/${encodeURIComponent(siteId)}/redirects/${encodeURIComponent(ruleId)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		return res.ok;
	} catch {
		return false;
	}
}

export async function issueLiveNginxAcmeWildcard(
	base: string,
	payload: {
		domain: string;
		provider: 'cloudflare' | 'powerdns-local' | 'manual';
		email?: string;
		apiToken?: string;
		staging?: boolean;
	},
	nodeId?: string
): Promise<{
	ok: boolean;
	wildcard?: string;
	mode?: string;
	certPath?: string;
	dnsChallengeTxt?: string;
	message: string;
}> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/tls/acme-wildcard`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			wildcard?: string;
			mode?: string;
			certPath?: string;
			dnsChallengeTxt?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			wildcard: data.wildcard,
			mode: data.mode,
			certPath: data.certPath,
			dnsChallengeTxt: data.dnsChallengeTxt,
			message: data.message ?? (res.ok ? 'Wildcard cert issued' : `ACME failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error issuing ACME DNS-01 wildcard' };
	}
}

export async function deployLiveDockerStack(
	base: string,
	payload: { name: string; composeYaml: string },
	nodeId?: string
): Promise<LiveApiMessage & { composeExecuted?: boolean }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/stacks`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			composeExecuted?: boolean;
		};
		return {
			ok: res.ok && data.ok === true,
			composeExecuted: data.composeExecuted,
			message: data.message ?? (res.ok ? 'Stack deployed' : `Deploy failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deploying Compose stack' };
	}
}

export async function updateLiveDockerStack(
	base: string,
	id: string,
	payload: { composeYaml: string; redeploy: boolean },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/stacks/${encodeURIComponent(id)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Stack updated' : `Update failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating Compose stack' };
	}
}

export async function fetchLiveDockerStackEnv(
	base: string,
	id: string,
	nodeId?: string
): Promise<{ ok: boolean; envPath?: string; exists?: boolean; envContent: string; message?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/stacks/${encodeURIComponent(id)}/env`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json()) as {
			ok?: boolean;
			envPath?: string;
			exists?: boolean;
			envContent?: string;
			message?: string;
		};
		return {
			ok: res.ok && Boolean(data.ok),
			envPath: data.envPath,
			exists: data.exists,
			envContent: data.envContent ?? '',
			message: data.message
		};
	} catch (e) {
		return { ok: false, envContent: '', message: e instanceof Error ? e.message : 'Network error' };
	}
}

export async function saveLiveDockerStackEnv(
	base: string,
	id: string,
	payload: { envContent: string; redeploy: boolean },
	nodeId?: string
): Promise<{ ok: boolean; message: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/stacks/${encodeURIComponent(id)}/env`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json()) as { ok?: boolean; message?: string };
		return {
			ok: res.ok && Boolean(data.ok),
			message: data.message ?? (res.ok ? 'Saved .env' : 'Failed saving .env')
		};
	} catch (e) {
		return { ok: false, message: e instanceof Error ? e.message : 'Network error' };
	}
}

export async function controlLiveDockerStack(
	base: string,
	id: string,
	action: 'up' | 'down',
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/stacks/${encodeURIComponent(id)}/action`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ action })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? `Stack ${action}` : `Action failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error controlling Compose stack' };
	}
}

export async function deleteLiveDockerStack(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/docker-engine/proxy/stacks/${encodeURIComponent(id)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Stack deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing Compose stack' };
	}
}

// ---------- Official Sidecar #7 & #8: Fail2Ban Shield (`fail2ban-shield`) & Redis Cache (`redis-cache`) ----------

export async function fetchLiveRedisState(
	base: string,
	nodeId?: string
): Promise<RedisData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/redis-cache/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as RedisData;
	} catch {
		return null;
	}
}

export async function updateLiveRedisConfig(
	base: string,
	patch: Partial<
		Pick<
			RedisData,
			'maxMemoryMb' | 'evictionPolicy' | 'persistenceMode' | 'disableDefaultUser' | 'bindLocalhostOnly'
		>
	>,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/redis-cache/proxy/config`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Redis config applied' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating Redis config' };
	}
}

export async function createLiveRedisAclUser(
	base: string,
	payload: { username: string; keyPattern: string; permissions: string; password?: string },
	nodeId?: string
): Promise<{ ok: boolean; password?: string; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/redis-cache/proxy/acl`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			password?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			password: data.password,
			message: data.message ?? (res.ok ? 'ACL user created' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error creating Redis ACL user' };
	}
}

export async function deleteLiveRedisAclUser(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/redis-cache/proxy/acl/${encodeURIComponent(id)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'ACL user removed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing Redis ACL user' };
	}
}

export async function triggerLiveRedisBgSave(
	base: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/redis-cache/proxy/bgsave`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'BGSAVE started' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error triggering Redis BGSAVE' };
	}
}

export async function flushLiveRedisCache(base: string, nodeId?: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/redis-cache/proxy/flush`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Redis flushed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error flushing Redis cache' };
	}
}

export async function fetchLiveFail2BanState(
	base: string,
	nodeId?: string
): Promise<Fail2BanData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/fail2ban-shield/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as Fail2BanData;
	} catch {
		return null;
	}
}

export async function applyLiveFail2BanPreset(
	base: string,
	preset: Fail2BanData['preset'],
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/fail2ban-shield/proxy/preset`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ preset })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Preset applied' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error applying Fail2Ban preset' };
	}
}

export async function toggleLiveFail2BanJail(
	base: string,
	jailId: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/fail2ban-shield/proxy/jails/${encodeURIComponent(jailId)}/toggle`,
			{ method: 'POST', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Jail toggled' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error toggling Fail2Ban jail' };
	}
}

export async function updateLiveFail2BanJail(
	base: string,
	jailId: string,
	patch: { maxRetry: number; findTimeMins: number; banTimeMins: number },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/fail2ban-shield/proxy/jails/${encodeURIComponent(jailId)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Jail updated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating Fail2Ban jail' };
	}
}

export async function banLiveFail2BanIp(
	base: string,
	payload: { ip: string; jail: string; expiresIn: string },
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/fail2ban-shield/proxy/bans`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'IP banned' : `Ban failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error banning IP' };
	}
}

export async function unbanLiveFail2BanIp(
	base: string,
	banId: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/fail2ban-shield/proxy/bans/${encodeURIComponent(banId)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'IP unbanned' : `Unban failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error unbanning IP' };
	}
}

export async function updateLiveFail2BanIgnoreIps(
	base: string,
	ignoreIps: string[],
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/fail2ban-shield/proxy/allowlist`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ ignoreIps })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Allowlist updated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating Fail2Ban allowlist' };
	}
}

// ---------- Official Sidecar Plugin #9: MariaDB / MySQL Studio (vpanel-plugin-mariadb) ----------

export async function fetchLiveMariaDbState(
	base: string,
	nodeId?: string
): Promise<MariaDbData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mariadb-db/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as MariaDbData;
	} catch {
		return null;
	}
}

export async function createLiveMariaDbDatabase(
	base: string,
	payload: { name: string; username?: string; charset?: string },
	nodeId?: string
): Promise<
	LiveApiMessage & {
		database?: MariaDbDatabase;
		user?: MariaDbUser;
		password?: string;
	}
> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mariadb-db/proxy/databases`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			database?: MariaDbDatabase;
			user?: MariaDbUser;
			password?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			database: data.database,
			user: data.user,
			password: data.password,
			message: data.message ?? (res.ok ? 'MariaDB database created' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error creating MariaDB database' };
	}
}

export async function dropLiveMariaDbDatabase(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mariadb-db/proxy/databases/${encodeURIComponent(id)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'MariaDB database dropped' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error dropping MariaDB database' };
	}
}

export async function dumpLiveMariaDbDatabase(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage & { filename?: string; lastBackup?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mariadb-db/proxy/databases/${encodeURIComponent(id)}/dump`,
			{ method: 'POST', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			filename?: string;
			lastBackup?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			filename: data.filename,
			lastBackup: data.lastBackup,
			message: data.message ?? (res.ok ? 'SQL dump created' : `Dump failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error creating MariaDB dump' };
	}
}

export async function createLiveMariaDbUser(
	base: string,
	payload: Omit<MariaDbUser, 'id'> & { password?: string },
	nodeId?: string
): Promise<LiveApiMessage & { user?: MariaDbUser; password?: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mariadb-db/proxy/users`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			user?: MariaDbUser;
			password?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			user: data.user,
			password: data.password,
			message: data.message ?? (res.ok ? 'MariaDB user created' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error creating MariaDB user' };
	}
}

export async function dropLiveMariaDbUser(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/mariadb-db/proxy/users/${encodeURIComponent(id)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'MariaDB user dropped' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error dropping MariaDB user' };
	}
}

export async function updateLiveMariaDbConfig(
	base: string,
	patch: Partial<
		Pick<MariaDbData, 'bindLocalhostOnly' | 'requireTls' | 'innodbBufferPoolMb' | 'preset'>
	>,
	nodeId?: string
): Promise<LiveApiMessage & { config?: MariaDbData }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mariadb-db/proxy/config`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			config?: MariaDbData;
		};
		return {
			ok: res.ok && data.ok === true,
			config: data.config,
			message: data.message ?? (res.ok ? 'MariaDB config updated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating MariaDB config' };
	}
}

// ---------- Official Sidecar Plugin #10: PHP & WordPress Toolkit (vpanel-plugin-php) ----------

export async function fetchLivePhpWpState(
	base: string,
	nodeId?: string
): Promise<PhpWordPressData | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as PhpWordPressData;
	} catch {
		return null;
	}
}

export async function createLivePhpWpSite(
	base: string,
	payload: {
		domain: string;
		type: PhpWpSite['type'];
		phpVersion: PhpWpSite['phpVersion'];
		cacheMode: PhpWpSite['cacheMode'];
	},
	nodeId?: string
): Promise<
	LiveApiMessage & {
		site?: PhpWpSite;
		installerMode?: string;
		installerNote?: string;
		dbProvisioned?: boolean;
		dbName?: string;
		dbUser?: string;
		dbPassword?: string;
	}
> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/sites`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			site?: PhpWpSite;
			installerMode?: string;
			installerNote?: string;
			dbProvisioned?: boolean;
			dbName?: string;
			dbUser?: string;
			dbPassword?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			site: data.site,
			installerMode: data.installerMode,
			installerNote: data.installerNote,
			dbProvisioned: data.dbProvisioned,
			dbName: data.dbName,
			dbUser: data.dbUser,
			dbPassword: data.dbPassword,
			message: data.message ?? (res.ok ? 'PHP/WordPress site deployed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error provisioning PHP/WordPress site' };
	}
}

export async function updateLivePhpWpSite(
	base: string,
	id: string,
	patch: Partial<PhpWpSite>,
	nodeId?: string
): Promise<LiveApiMessage & { site?: PhpWpSite }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/sites/${encodeURIComponent(id)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			site?: PhpWpSite;
		};
		return {
			ok: res.ok && data.ok === true,
			site: data.site,
			message: data.message ?? (res.ok ? 'Site updated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating PHP/WordPress site' };
	}
}

export async function deleteLivePhpWpSite(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/sites/${encodeURIComponent(id)}`,
			{ method: 'DELETE', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Site removed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing PHP/WordPress site' };
	}
}

export async function createLiveWpStaging(
	base: string,
	siteId: string,
	nodeId?: string
): Promise<LiveApiMessage & { stagingDomain?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/sites/${encodeURIComponent(siteId)}/staging`,
			{ method: 'POST', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			stagingDomain?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			stagingDomain: data.stagingDomain,
			message: data.message ?? (res.ok ? 'Staging cloned' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error cloning staging environment' };
	}
}

export async function pushLiveWpStaging(
	base: string,
	siteId: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/sites/${encodeURIComponent(siteId)}/staging/push`,
			{ method: 'POST', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Staging pushed to production' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error pushing staging to production' };
	}
}

export async function flushLivePhpWpSiteCache(
	base: string,
	siteId: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/sites/${encodeURIComponent(siteId)}/flush-cache`,
			{ method: 'POST', headers: { Accept: 'application/json' }, credentials: 'include' }
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Cache flushed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error flushing PHP/OPcache' };
	}
}

export async function updateLivePhpRuntime(
	base: string,
	version: PhpRuntimeVersion['version'],
	patch: Partial<PhpRuntimeVersion>,
	nodeId?: string
): Promise<LiveApiMessage & { runtime?: PhpRuntimeVersion }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/php-wordpress/proxy/runtimes/${encodeURIComponent(version)}`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			runtime?: PhpRuntimeVersion;
		};
		return {
			ok: res.ok && data.ok === true,
			runtime: data.runtime,
			message: data.message ?? (res.ok ? `PHP ${version} updated` : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error updating PHP runtime config' };
	}
}

// ---------- Customer Portal (:2083) Scoped Self-Service APIs (DBs & Sandboxed Files) ----------

export interface LivePortalDatabase {
	name: string;
	username: string;
	host: string;
	sizeMb: number;
	tablesCount: number;
}

export interface LivePortalFileItem {
	name: string;
	path: string;
	isDir: boolean;
	sizeBytes: number;
}

export async function fetchLivePortalResources(base: string): Promise<{
	ok: boolean;
	tenant?: HostingTenant;
	package?: HostingPackage | null;
	databases: LivePortalDatabase[];
	domains: string[];
} | null> {
	try {
		const res = await fetch(`${base}/api/portal/v1/resources`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as {
			ok: boolean;
			tenant?: HostingTenant;
			package?: HostingPackage | null;
			databases: LivePortalDatabase[];
			domains: string[];
		};
	} catch {
		return null;
	}
}

export async function createLivePortalDatabase(
	name: string,
	base: string
): Promise<LiveApiMessage & { database?: LivePortalDatabase; password?: string }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/databases`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ name })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage> & {
			database?: LivePortalDatabase;
			password?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			database: data.database,
			password: data.password,
			message: data.message ?? (res.ok ? 'Database created' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error creating database' };
	}
}

export async function dropLivePortalDatabase(name: string, base: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/databases/${encodeURIComponent(name)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Database dropped' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error dropping database' };
	}
}

export async function fetchLivePortalFiles(
	domain: string,
	path: string,
	base: string
): Promise<{ ok: boolean; entries: LivePortalFileItem[] } | null> {
	try {
		const qs = new URLSearchParams({ domain, path });
		const res = await fetch(`${base}/api/portal/v1/files?${qs.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as { ok: boolean; entries: LivePortalFileItem[] };
	} catch {
		return null;
	}
}

export async function readLivePortalFile(
	domain: string,
	path: string,
	base: string
): Promise<{ ok: boolean; content?: string; message?: string }> {
	try {
		const qs = new URLSearchParams({ domain, path });
		const res = await fetch(`${base}/api/portal/v1/files/content?${qs.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			content?: string;
			message?: string;
		};
		return {
			ok: res.ok && data.ok === true,
			content: data.content,
			message: data.message
		};
	} catch {
		return { ok: false, message: 'Network error reading file' };
	}
}

export async function writeLivePortalFile(
	domain: string,
	path: string,
	content: string,
	base: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/files/content`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ domain, path, content })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'File saved' : `Save failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error saving file' };
	}
}

export async function deleteLivePortalFile(
	domain: string,
	path: string,
	base: string
): Promise<LiveApiMessage> {
	try {
		const qs = new URLSearchParams({ domain, path });
		const res = await fetch(`${base}/api/portal/v1/files?${qs.toString()}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'File deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting file' };
	}
}

export interface LivePortalAppEntry {
	domain: string;
	appType: string;
	version?: string | null;
	docRoot: string;
	url: string;
	databaseName?: string | null;
	stagingAvailable: boolean;
}

export interface LivePortalMailboxEntry {
	id: string;
	email: string;
	domain: string;
	quotaGb: number;
	usedMb?: number;
	active?: boolean;
	mailCryptEnabled?: boolean;
}

export interface LivePortalSshKeyEntry {
	id: string;
	keyType: string;
	comment: string;
	fingerprint: string;
	preview: string;
}

export interface LivePortalSftpState {
	ok: boolean;
	sshAllowed: boolean;
	enabled: boolean;
	username: string;
	host: string;
	port: number;
	chrootDir: string;
	sshdAvailable: boolean;
	configPath: string;
	keys: LivePortalSshKeyEntry[];
}

export async function fetchLivePortalApps(
	base: string
): Promise<{ ok: boolean; apps: LivePortalAppEntry[]; domains: string[] } | null> {
	try {
		const res = await fetch(`${base}/api/portal/v1/apps`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as { ok: boolean; apps: LivePortalAppEntry[]; domains: string[] };
	} catch {
		return null;
	}
}

export async function installLivePortalApp(
	payload: { domain: string; appType: 'wordpress' | 'laravel'; dbSuffix?: string },
	base: string
): Promise<
	LiveApiMessage & {
		app?: LivePortalAppEntry;
		installerMode?: string;
		installerNote?: string | null;
		database?: { name: string; username: string; password: string; host: string };
	}
> {
	try {
		const res = await fetch(`${base}/api/portal/v1/apps/install`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & {
				app?: LivePortalAppEntry;
				installerMode?: string;
				installerNote?: string | null;
				database?: { name: string; username: string; password: string; host: string };
			}
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Application installed' : `Install failed (HTTP ${res.status})`),
			app: data.app,
			installerMode: data.installerMode,
			installerNote: data.installerNote,
			database: data.database
		};
	} catch {
		return { ok: false, message: 'Network error installing application' };
	}
}

export async function fetchLivePortalMailboxes(base: string): Promise<{
	ok: boolean;
	mailServerAvailable: boolean;
	mailboxes: LivePortalMailboxEntry[];
	domains: string[];
	limit: number;
	webmailUrl: string;
	message?: string;
} | null> {
	try {
		const res = await fetch(`${base}/api/portal/v1/mailboxes`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as {
			ok: boolean;
			mailServerAvailable: boolean;
			mailboxes: LivePortalMailboxEntry[];
			domains: string[];
			limit: number;
			webmailUrl: string;
			message?: string;
		};
	} catch {
		return null;
	}
}

export async function createLivePortalMailbox(
	payload: { localPart: string; domain: string; quotaGb?: number; password?: string },
	base: string
): Promise<LiveApiMessage & { password?: string; recoveryKey?: string }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/mailboxes`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { password?: string; recoveryKey?: string }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Mailbox created' : `Create mailbox failed (HTTP ${res.status})`),
			password: data.password,
			recoveryKey: data.recoveryKey
		};
	} catch {
		return { ok: false, message: 'Network error creating mailbox' };
	}
}

export async function changeLivePortalMailboxPassword(
	id: string,
	password: string | undefined,
	base: string
): Promise<LiveApiMessage & { generatedPassword?: string }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/mailboxes/${encodeURIComponent(id)}/password`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ password: password || null })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { generatedPassword?: string }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Password updated' : `Update failed (HTTP ${res.status})`),
			generatedPassword: data.generatedPassword
		};
	} catch {
		return { ok: false, message: 'Network error updating mailbox password' };
	}
}

export async function deleteLivePortalMailbox(id: string, base: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/mailboxes/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Mailbox deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting mailbox' };
	}
}

export async function fetchLivePortalSftp(base: string): Promise<LivePortalSftpState | null> {
	try {
		const res = await fetch(`${base}/api/portal/v1/sftp`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LivePortalSftpState;
	} catch {
		return null;
	}
}

export async function toggleLivePortalSftp(enabled: boolean, base: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/sftp/toggle`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ enabled })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'SFTP setting updated' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error toggling SFTP' };
	}
}

export async function addLivePortalSshKey(
	publicKey: string,
	label: string | undefined,
	base: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/sftp/keys`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ publicKey, label: label || null })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'SSH key added' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error adding SSH key' };
	}
}

export async function deleteLivePortalSshKey(id: string, base: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/sftp/keys/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'SSH key removed' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error removing SSH key' };
	}
}

export interface LiveBillingConfig {
	apiKeyPrefix: string;
	webhookUrl: string;
	cgroupIsolationDefault: boolean;
	updatedAt: string;
}

export interface LiveBillingLog {
	id: string;
	timestamp: string;
	provider: string;
	action: string;
	account: string;
	status: string;
	detail: string;
}

export interface LiveBillingState {
	ok: boolean;
	config: LiveBillingConfig;
	logs: LiveBillingLog[];
	cgroupV2Supported: boolean;
	endpoints: Record<string, string>;
}

export async function fetchLiveHostingBilling(base: string): Promise<LiveBillingState | null> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/billing`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveBillingState;
	} catch {
		return null;
	}
}

export async function updateLiveHostingBilling(
	payload: { webhookUrl?: string; cgroupIsolationDefault?: boolean },
	base: string
): Promise<LiveApiMessage & { config?: LiveBillingConfig }> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/billing`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { config?: LiveBillingConfig }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Billing config saved' : `Failed (HTTP ${res.status})`),
			config: data.config
		};
	} catch {
		return { ok: false, message: 'Network error updating billing config' };
	}
}

export async function rotateLiveHostingBillingKey(
	base: string
): Promise<LiveApiMessage & { apiKey?: string; apiKeyPrefix?: string }> {
	try {
		const res = await fetch(`${base}/api/v1/hosting/billing/rotate-key`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { apiKey?: string; apiKeyPrefix?: string }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Key rotated' : `Failed (HTTP ${res.status})`),
			apiKey: data.apiKey,
			apiKeyPrefix: data.apiKeyPrefix
		};
	} catch {
		return { ok: false, message: 'Network error rotating billing key' };
	}
}

export interface LivePortalBackupEntry {
	id: string;
	username: string;
	filename: string;
	createdAt: string;
	sizeBytes: number;
	sizeMb: number;
	sha256: string;
	domains: string[];
	databases: string[];
	note: string;
}

export async function fetchLivePortalBackups(base: string): Promise<{
	ok: boolean;
	backups: LivePortalBackupEntry[];
	stagingAllowed: boolean;
	domains: string[];
} | null> {
	try {
		const res = await fetch(`${base}/api/portal/v1/backups`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as {
			ok: boolean;
			backups: LivePortalBackupEntry[];
			stagingAllowed: boolean;
			domains: string[];
		};
	} catch {
		return null;
	}
}

export async function createLivePortalBackup(
	note: string | undefined,
	base: string
): Promise<LiveApiMessage & { backup?: LivePortalBackupEntry }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/backups`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ note: note || null })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { backup?: LivePortalBackupEntry }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Backup created' : `Backup failed (HTTP ${res.status})`),
			backup: data.backup
		};
	} catch {
		return { ok: false, message: 'Network error creating backup' };
	}
}

export async function restoreLivePortalBackup(id: string, base: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/backups/${encodeURIComponent(id)}/restore`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Backup restored' : `Restore failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error restoring backup' };
	}
}

export async function deleteLivePortalBackup(id: string, base: string): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/backups/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Backup deleted' : `Delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error deleting backup' };
	}
}

export async function cloneLivePortalStaging(
	sourceDomain: string,
	base: string
): Promise<LiveApiMessage & { stagingDomain?: string; stagingUrl?: string; tenant?: HostingTenant }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/staging/clone`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ sourceDomain })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { stagingDomain?: string; stagingUrl?: string; tenant?: HostingTenant }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Staging cloned' : `Clone failed (HTTP ${res.status})`),
			stagingDomain: data.stagingDomain,
			stagingUrl: data.stagingUrl,
			tenant: data.tenant
		};
	} catch {
		return { ok: false, message: 'Network error cloning staging' };
	}
}

export async function pushLivePortalStaging(
	stagingDomain: string,
	base: string
): Promise<LiveApiMessage & { prePushBackupId?: string | null }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/staging/push`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ stagingDomain })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { prePushBackupId?: string | null }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Staging pushed live' : `Push failed (HTTP ${res.status})`),
			prePushBackupId: data.prePushBackupId
		};
	} catch {
		return { ok: false, message: 'Network error pushing staging to live' };
	}
}

export interface LiveAlertWatchdogPolicy {
	enabled: boolean;
	cpuThresholdPct: number;
	ramThresholdPct: number;
	diskThresholdPct: number;
	sslExpiryDays: number;
	cooldownMins: number;
	checkIntervalSecs: number;
	updatedAt: string;
}

export interface LiveAlertIncident {
	id: string;
	timestamp: string;
	event: string;
	severity: string;
	title: string;
	message: string;
	channelsNotified: number;
	status: string;
}

export interface LiveAlertWatchdogState {
	ok: boolean;
	policy: LiveAlertWatchdogPolicy;
	readings: {
		cpuPct: number;
		ramPct: number;
		diskPct: number;
		hostname: string;
		expiringCerts: { file: string; daysRemaining: number }[];
	};
	incidents: LiveAlertIncident[];
}

export async function fetchLiveAlertWatchdog(base: string): Promise<LiveAlertWatchdogState | null> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/watchdog`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveAlertWatchdogState;
	} catch {
		return null;
	}
}

export async function updateLiveAlertWatchdog(
	payload: Partial<LiveAlertWatchdogPolicy>,
	base: string
): Promise<LiveApiMessage & { policy?: LiveAlertWatchdogPolicy }> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/watchdog`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { policy?: LiveAlertWatchdogPolicy }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Watchdog saved' : `Save failed (HTTP ${res.status})`),
			policy: data.policy
		};
	} catch {
		return { ok: false, message: 'Network error saving alert watchdog policy' };
	}
}

export async function evaluateLiveAlertWatchdog(
	base: string
): Promise<LiveApiMessage & { triggeredCount?: number }> {
	try {
		const res = await fetch(`${base}/api/v1/alerts/watchdog/evaluate`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { triggeredCount?: number }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Watchdog check completed' : `Failed (HTTP ${res.status})`),
			triggeredCount: data.triggeredCount
		};
	} catch {
		return { ok: false, message: 'Network error running watchdog check' };
	}
}

// ---------- Batch 2: File Manager (Binary Upload/Download, Archives, Search, Disk Usage) & Live Logs / Processes ----------

export interface LiveDiskUsageItem {
	name: string;
	path: string;
	entryType: 'file' | 'dir';
	sizeBytes: number;
	sizeMb: number;
	percent: number;
	itemsCount: number;
}

export interface LiveDiskUsageResponse {
	ok: boolean;
	path: string;
	totalBytes: number;
	totalMb: number;
	entries: LiveDiskUsageItem[];
}

export interface LiveLogSourceInfo {
	id: string;
	label: string;
	path: string;
	available: boolean;
}

export interface LiveSystemLogResponse {
	ok: boolean;
	source: string;
	path: string;
	totalLines: number;
	lines: string[];
	sources: LiveLogSourceInfo[];
}

export interface LiveProcessEntry {
	pid: number;
	name: string;
	cpuPct: number;
	memoryMb: number;
	status: string;
	cmd: string;
	protected: boolean;
}

export async function uploadLiveFileBase64(
	base: string,
	path: string,
	contentBase64: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/upload`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ path, contentBase64 })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) {
			return { ok: true, entry: data as FileEntry };
		}
		return { ok: false, message: data.message ?? `Upload failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error uploading file' };
	}
}

export function liveFileDownloadUrl(base: string, path: string, nodeId?: string): string {
	return `${nodeApiPrefix(base, nodeId)}/files/download?path=${encodeURIComponent(path)}`;
}

export async function compressLiveFile(
	base: string,
	path: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/compress`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ path })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) {
			return { ok: true, entry: data as FileEntry };
		}
		return { ok: false, message: data.message ?? `Compression failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error compressing file' };
	}
}

export async function extractLiveArchive(
	base: string,
	path: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/extract`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ path })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Archive extracted' : `Extraction failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error extracting archive' };
	}
}

export async function renameLiveFile(
	base: string,
	from: string,
	to: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/rename`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ from, to })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) return { ok: true, entry: data as FileEntry };
		return { ok: false, message: data.message ?? `Rename/Move failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error renaming/moving file' };
	}
}

export async function copyLiveFile(
	base: string,
	from: string,
	to: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/copy`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ from, to })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) return { ok: true, entry: data as FileEntry };
		return { ok: false, message: data.message ?? `Copy failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error copying file' };
	}
}

export async function bulkDeleteLiveFiles(
	base: string,
	paths: string[],
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/bulk-delete`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ paths })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `Deleted ${paths.length} item(s)` : `Bulk delete failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error during bulk delete' };
	}
}

export async function bulkCompressLiveFiles(
	base: string,
	paths: string[],
	archiveName: string,
	nodeId?: string
): Promise<{ ok: true; entry: FileEntry } | { ok: false; message: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/bulk-compress`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ paths, archiveName })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<FileEntry> & { message?: string };
		if (res.ok && data.path) return { ok: true, entry: data as FileEntry };
		return { ok: false, message: data.message ?? `Bulk compress failed (HTTP ${res.status})` };
	} catch {
		return { ok: false, message: 'Network error during bulk compression' };
	}
}

export async function searchLiveFiles(
	base: string,
	path: string,
	query: string,
	nodeId?: string
): Promise<FileEntry[] | null> {
	try {
		const params = new URLSearchParams({ path, q: query });
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/search?${params.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		const data = (await res.json()) as { entries?: FileEntry[] };
		return data.entries ?? [];
	} catch {
		return null;
	}
}

export async function fetchLiveDiskUsage(
	base: string,
	path: string,
	nodeId?: string
): Promise<LiveDiskUsageResponse | null> {
	try {
		const params = new URLSearchParams();
		if (path) params.set('path', path);
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/files/disk-usage?${params.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveDiskUsageResponse;
	} catch {
		return null;
	}
}

export async function fetchLiveSystemLogs(
	base: string,
	source: string,
	lines = 150,
	query = '',
	nodeId?: string
): Promise<LiveSystemLogResponse | null> {
	try {
		const params = new URLSearchParams({ source, lines: String(lines) });
		if (query.trim()) params.set('q', query.trim());
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/logs?${params.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveSystemLogResponse;
	} catch {
		return null;
	}
}

export async function fetchLiveProcesses(
	base: string,
	sort: 'cpu' | 'mem' = 'cpu',
	limit = 40,
	nodeId?: string
): Promise<LiveProcessEntry[] | null> {
	try {
		const params = new URLSearchParams({ sort, limit: String(limit) });
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/processes?${params.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		const data = (await res.json()) as { processes?: LiveProcessEntry[] };
		return data.processes ?? [];
	} catch {
		return null;
	}
}

export async function signalLiveProcess(
	base: string,
	pid: number,
	signal: 'TERM' | 'KILL' | 'HUP',
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/system/processes/${pid}/signal`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ signal })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `Sent SIG${signal} to PID ${pid}` : `Signal rejected (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Network error signaling process' };
	}
}

// ---------- Batch 3: Production ACME v2 Auto-SSL Engine (`vpanel-plugin-nginx`) ----------

export interface LiveNginxAcmeConfig {
	email: string;
	staging: boolean;
	preferredChallenge: 'http-01' | 'dns-01-cloudflare';
	autoRenewEnabled: boolean;
	renewBeforeDays: number;
	syncMailTls: boolean;
	lastRenewRunAt?: string | null;
	lastRenewSummary?: string | null;
	hasCloudflareToken: boolean;
	acmeWebroot: string;
	certbotAvailable: boolean;
	acmeShAvailable: boolean;
	dueDomains: string[];
}

export async function fetchLiveNginxAcmeConfig(
	base: string,
	nodeId?: string
): Promise<LiveNginxAcmeConfig | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/acme/config`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveNginxAcmeConfig;
	} catch {
		return null;
	}
}

export async function updateLiveNginxAcmeConfig(
	base: string,
	payload: {
		email?: string;
		staging?: boolean;
		preferredChallenge?: 'http-01' | 'dns-01-cloudflare';
		autoRenewEnabled?: boolean;
		renewBeforeDays?: number;
		syncMailTls?: boolean;
		cloudflareApiToken?: string;
		clearCloudflareToken?: boolean;
	},
	nodeId?: string
): Promise<LiveApiMessage & { config?: LiveNginxAcmeConfig }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/acme/config`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { config?: LiveNginxAcmeConfig }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'ACME policy saved' : `Save failed (HTTP ${res.status})`),
			config: data.config
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-nginx sidecar' };
	}
}

export async function issueLiveNginxAcmeCert(
	base: string,
	payload: {
		domain: string;
		challenge?: 'http-01' | 'dns-01-cloudflare' | 'local-pki';
		wildcard?: boolean;
		staging?: boolean;
		email?: string;
		cloudflareApiToken?: string;
	},
	nodeId?: string
): Promise<LiveApiMessage & { domain?: string; mode?: string; certPath?: string }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/acme/issue`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { domain?: string; mode?: string; certPath?: string }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Certificate issued' : `ACME issue failed (HTTP ${res.status})`),
			domain: data.domain,
			mode: data.mode,
			certPath: data.certPath
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-nginx sidecar' };
	}
}

export async function renewDueLiveNginxAcmeCerts(
	base: string,
	payload: { domain?: string; force?: boolean } = {},
	nodeId?: string
): Promise<
	LiveApiMessage & {
		renewed?: string[];
		skipped?: string[];
		failed?: string[];
		summary?: string;
		state?: NginxData;
	}
> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/nginx-proxy/proxy/acme/renew-due`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & {
				renewed?: string[];
				skipped?: string[];
				failed?: string[];
				summary?: string;
				state?: NginxData;
			}
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Auto-renew complete' : `Auto-renew failed (HTTP ${res.status})`),
			renewed: data.renewed,
			skipped: data.skipped,
			failed: data.failed,
			summary: data.summary,
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-nginx sidecar' };
	}
}

// ---------- Historical Resource Metrics, Bandwidth & Tenant Quota SQLite Time-Series (24h / 7d / 30d) ----------

export type TimeSeriesRange = '24h' | '7d' | '30d';

export interface LiveMetricsHistoryPoint {
	ts: number;
	label: string;
	cpuPct: number;
	cpuPeakPct: number;
	ramPct: number;
	ramPeakPct: number;
	diskPct: number;
	load1m: number;
	netInMbps: number;
	netOutMbps: number;
	ramUsedGb: number;
	diskUsedGb: number;
}

export interface LiveMetricsHistorySummary {
	avgCpuPct: number;
	peakCpuPct: number;
	avgRamPct: number;
	peakRamPct: number;
	avgDiskPct: number;
	peakDiskPct: number;
	avgNetInMbps: number;
	avgNetOutMbps: number;
	peakNetMbps: number;
	estimatedTransferGb: number;
}

export interface LiveMetricsHistoryResponse {
	ok: boolean;
	range: TimeSeriesRange;
	resolutionSecs: number;
	retentionDays: number;
	sampleCount: number;
	storageKb: number;
	summary: LiveMetricsHistorySummary;
	points: LiveMetricsHistoryPoint[];
}

export interface LiveTenantUsagePoint {
	ts: number;
	label: string;
	diskUsedMb: number;
	inodesUsed: number;
	bandwidthGb: number;
}

export interface LiveTenantUsageSeriesView {
	tenantId: string;
	username: string;
	primaryDomain: string;
	packageName: string;
	status: string;
	diskUsedMb: number;
	diskQuotaMb: number;
	deltaDiskMb: number;
	inodesUsed: number;
	maxInodes: number;
	bandwidthUsedGb: number;
	bandwidthQuotaGb: number;
	points: LiveTenantUsagePoint[];
}

export interface LiveTenantUsageHistoryResponse {
	ok: boolean;
	range: TimeSeriesRange;
	retentionDays: number;
	tenants: LiveTenantUsageSeriesView[];
}

export async function fetchLiveMetricsHistory(
	base: string,
	range: TimeSeriesRange = '24h'
): Promise<LiveMetricsHistoryResponse | null> {
	try {
		const res = await fetch(`${base}/api/v1/metrics/history?range=${encodeURIComponent(range)}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveMetricsHistoryResponse;
	} catch {
		return null;
	}
}

export async function triggerLiveMetricsSample(
	base: string
): Promise<LiveApiMessage & { tenantsSampled?: number }> {
	try {
		const res = await fetch(`${base}/api/v1/metrics/history/sample`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { tenantsSampled?: number }
		>;
		return {
			ok: res.ok && data.ok === true,
			message: data.message ?? (res.ok ? 'Snapshot recorded' : `Failed (HTTP ${res.status})`),
			tenantsSampled: data.tenantsSampled
		};
	} catch {
		return { ok: false, message: 'Network error recording metrics snapshot' };
	}
}

export async function fetchLiveTenantUsageHistory(
	base: string,
	range: TimeSeriesRange = '24h',
	tenantId?: string
): Promise<LiveTenantUsageHistoryResponse | null> {
	try {
		const params = new URLSearchParams({ range });
		if (tenantId) params.set('tenantId', tenantId);
		const res = await fetch(`${base}/api/v1/hosting/usage-history?${params.toString()}`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveTenantUsageHistoryResponse;
	} catch {
		return null;
	}
}

// ---------- Official Sidecar #11: Uptime & Endpoint Monitor (`uptime-monitor`) ----------

export interface UptimeCheckSample {
	ts: number;
	label: string;
	ok: boolean;
	latencyMs: number;
	statusCode?: number;
	error?: string;
}

export interface UptimeMonitor {
	id: string;
	name: string;
	kind: 'http' | 'tcp';
	target: string;
	method: 'GET' | 'HEAD';
	expectedStatus: number;
	keyword: string;
	intervalSecs: number;
	timeoutSecs: number;
	maxRetries: number;
	ignoreTlsErrors: boolean;
	enabled: boolean;
	status: 'up' | 'down' | 'pending' | 'paused';
	consecutiveFailures: number;
	lastLatencyMs: number;
	lastStatusCode?: number;
	lastError?: string;
	lastCheckedTs: number;
	lastCheckedAt?: string;
	lastStatusChangedAt?: string;
	uptime24hPct: number;
	uptime7dPct: number;
	uptime30dPct: number;
	avgLatencyMs: number;
	checks: UptimeCheckSample[];
}

export interface UptimeIncident {
	id: string;
	monitorId: string;
	monitorName: string;
	target: string;
	event: 'down' | 'recovered';
	message: string;
	timestamp: string;
	notified: boolean;
}

export interface UptimeAlertConfig {
	enabled: boolean;
	channelType: 'telegram' | 'discord' | 'slack' | 'webhook';
	notifyOnDown: boolean;
	notifyOnRecovery: boolean;
	hasTarget: boolean;
	targetPreview?: string;
}

export interface UptimeState {
	monitors: UptimeMonitor[];
	incidents: UptimeIncident[];
	alertConfig: UptimeAlertConfig;
	summary: {
		total: number;
		up: number;
		down: number;
		paused: number;
		overallUptime24h: number;
		avgLatencyMs: number;
	};
}

export async function fetchLiveUptimeState(
	base: string,
	nodeId?: string
): Promise<UptimeState | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as UptimeState;
	} catch {
		return null;
	}
}

export async function createLiveUptimeMonitor(
	base: string,
	payload: {
		name: string;
		kind: 'http' | 'tcp';
		target: string;
		method?: 'GET' | 'HEAD';
		expectedStatus?: number;
		keyword?: string;
		intervalSecs?: number;
		timeoutSecs?: number;
		maxRetries?: number;
		ignoreTlsErrors?: boolean;
	},
	nodeId?: string
): Promise<LiveApiMessage & { monitor?: UptimeMonitor; state?: UptimeState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/monitors`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(payload)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { monitor?: UptimeMonitor; state?: UptimeState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Monitor added' : `Failed (HTTP ${res.status})`),
			monitor: data.monitor,
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-uptime sidecar' };
	}
}

export async function updateLiveUptimeMonitor(
	base: string,
	id: string,
	patch: Partial<{
		name: string;
		target: string;
		method: 'GET' | 'HEAD';
		expectedStatus: number;
		keyword: string;
		intervalSecs: number;
		timeoutSecs: number;
		maxRetries: number;
		ignoreTlsErrors: boolean;
		enabled: boolean;
	}>,
	nodeId?: string
): Promise<LiveApiMessage & { monitor?: UptimeMonitor; state?: UptimeState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/monitors/${encodeURIComponent(id)}`,
			{
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { monitor?: UptimeMonitor; state?: UptimeState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Monitor updated' : `Update failed (HTTP ${res.status})`),
			monitor: data.monitor,
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-uptime sidecar' };
	}
}

export async function deleteLiveUptimeMonitor(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage & { state?: UptimeState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/monitors/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { state?: UptimeState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Monitor removed' : `Delete failed (HTTP ${res.status})`),
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-uptime sidecar' };
	}
}

export async function checkLiveUptimeMonitor(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage & { monitor?: UptimeMonitor; state?: UptimeState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/monitors/${encodeURIComponent(id)}/check`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { monitor?: UptimeMonitor; state?: UptimeState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Probe completed' : `Probe failed (HTTP ${res.status})`),
			monitor: data.monitor,
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-uptime sidecar' };
	}
}

export async function checkAllLiveUptimeMonitors(
	base: string,
	nodeId?: string
): Promise<LiveApiMessage & { state?: UptimeState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/check-all`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { state?: UptimeState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'All monitors probed' : `Failed (HTTP ${res.status})`),
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-uptime sidecar' };
	}
}

export async function updateLiveUptimeAlerts(
	base: string,
	payload: {
		enabled?: boolean;
		channelType?: 'telegram' | 'discord' | 'slack' | 'webhook';
		target?: string;
		notifyOnDown?: boolean;
		notifyOnRecovery?: boolean;
	},
	nodeId?: string
): Promise<LiveApiMessage & { state?: UptimeState }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/alerts`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { state?: UptimeState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Alert settings saved' : `Failed (HTTP ${res.status})`),
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-uptime sidecar' };
	}
}

export async function testLiveUptimeAlerts(
	base: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/uptime-monitor/proxy/alerts/test`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Test alert delivered' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-uptime sidecar' };
	}
}

// ---------- Official Sidecar #12: Git Deploy & App Manager (`git-apps`) ----------

export type GitAppRuntime = 'nodejs' | 'nextjs' | 'sveltekit' | 'python' | 'go' | 'static';

export interface GitAppDeployLog {
	id: string;
	timestamp: string;
	trigger: 'manual' | 'webhook';
	commitSha: string;
	status: 'ok' | 'failed';
	durationMs: number;
	lines: string[];
}

export interface GitAppRecord {
	id: string;
	slug: string;
	name: string;
	runtime: GitAppRuntime;
	repoUrl: string;
	branch: string;
	domain: string;
	port: number;
	buildCmd: string;
	startCmd: string;
	staticDir: string;
	autoSsl: boolean;
	autoDeploy: boolean;
	webhookPrefix: string;
	webhookUrl: string;
	appDir: string;
	systemdUnit: string;
	nginxConfPath: string;
	status: 'running' | 'stopped' | 'building' | 'failed' | 'pending';
	pid?: number;
	lastCommitSha?: string;
	lastDeployedAt?: string;
	envKeysCount: number;
	deployments: GitAppDeployLog[];
}

export interface GitDeployKeyInfo {
	fingerprint: string;
	publicKey: string;
	keyPath: string;
}

export interface GitAppsState {
	apps: GitAppRecord[];
	deployKey: GitDeployKeyInfo;
	runtimes: Record<string, boolean>;
}

export async function fetchLiveGitAppsState(
	base: string,
	nodeId?: string
): Promise<GitAppsState | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/state`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as GitAppsState;
	} catch {
		return null;
	}
}

export async function createLiveGitApp(
	base: string,
	payload: {
		name: string;
		runtime: GitAppRuntime;
		repoUrl: string;
		branch: string;
		domain: string;
		port?: number;
		buildCmd?: string;
		startCmd?: string;
		staticDir?: string;
		autoSsl?: boolean;
		autoDeploy?: boolean;
		envContent?: string;
		deployNow?: boolean;
	},
	nodeId?: string
): Promise<
	LiveApiMessage & { app?: GitAppRecord; webhookSecret?: string; state?: GitAppsState }
> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { app?: GitAppRecord; webhookSecret?: string; state?: GitAppsState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Git app created' : `Create failed (HTTP ${res.status})`),
			app: data.app,
			webhookSecret: data.webhookSecret,
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

export async function updateLiveGitApp(
	base: string,
	id: string,
	patch: Partial<{
		branch: string;
		buildCmd: string;
		startCmd: string;
		autoSsl: boolean;
		autoDeploy: boolean;
	}>,
	nodeId?: string
): Promise<LiveApiMessage & { app?: GitAppRecord; state?: GitAppsState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps/${encodeURIComponent(id)}`,
			{
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify(patch)
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { app?: GitAppRecord; state?: GitAppsState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'App updated' : `Update failed (HTTP ${res.status})`),
			app: data.app,
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

export async function deleteLiveGitApp(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage & { state?: GitAppsState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps/${encodeURIComponent(id)}`,
			{
				method: 'DELETE',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { state?: GitAppsState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'App deleted' : `Delete failed (HTTP ${res.status})`),
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

export async function deployLiveGitApp(
	base: string,
	id: string,
	nodeId?: string
): Promise<
	LiveApiMessage & { app?: GitAppRecord; deployment?: GitAppDeployLog; state?: GitAppsState }
> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps/${encodeURIComponent(id)}/deploy`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { app?: GitAppRecord; deployment?: GitAppDeployLog; state?: GitAppsState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Deploy finished' : `Deploy failed (HTTP ${res.status})`),
			app: data.app,
			deployment: data.deployment,
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

export async function controlLiveGitApp(
	base: string,
	id: string,
	action: 'start' | 'stop' | 'restart',
	nodeId?: string
): Promise<LiveApiMessage & { state?: GitAppsState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps/${encodeURIComponent(id)}/control/${action}`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { state?: GitAppsState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `App ${action}ed` : `Failed (HTTP ${res.status})`),
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

export async function fetchLiveGitAppEnv(
	base: string,
	id: string,
	nodeId?: string
): Promise<{ ok: boolean; content: string; path: string } | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps/${encodeURIComponent(id)}/env`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (!res.ok) return null;
		return (await res.json()) as { ok: boolean; content: string; path: string };
	} catch {
		return null;
	}
}

export async function updateLiveGitAppEnv(
	base: string,
	id: string,
	content: string,
	nodeId?: string
): Promise<LiveApiMessage & { state?: GitAppsState }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps/${encodeURIComponent(id)}/env`,
			{
				method: 'PUT',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ content })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { state?: GitAppsState }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? '.env saved' : `Failed (HTTP ${res.status})`),
			state: data.state
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

export async function rotateLiveGitAppWebhook(
	base: string,
	id: string,
	nodeId?: string
): Promise<LiveApiMessage & { webhookSecret?: string; webhookPrefix?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/apps/${encodeURIComponent(id)}/webhook/rotate`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { webhookSecret?: string; webhookPrefix?: string }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Secret rotated' : `Failed (HTTP ${res.status})`),
			webhookSecret: data.webhookSecret,
			webhookPrefix: data.webhookPrefix
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

export async function rotateLiveGitDeployKey(
	base: string,
	nodeId?: string
): Promise<LiveApiMessage & { deployKey?: GitDeployKeyInfo }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/git-apps/proxy/keys/rotate`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { deployKey?: GitDeployKeyInfo }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Deploy key rotated' : `Failed (HTTP ${res.status})`),
			deployKey: data.deployKey
		};
	} catch {
		return { ok: false, message: 'Could not reach vpanel-plugin-git-apps sidecar' };
	}
}

// ---------- Adminer-Lite Database Table Browser, Schema Inspector, SQL Runner & .sql Import ----------

export type DbBrowserPluginId = 'mariadb-db' | 'postgres-db';

export interface DbTableInfo {
	name: string;
	engine: string;
	rowsEstimate: number;
	sizeKb: number;
	collation: string;
}

export interface DbColumnInfo {
	name: string;
	dataType: string;
	nullable: boolean;
	key: string;
	defaultVal: string;
	extra: string;
}

export interface DbIndexInfo {
	name: string;
	column: string;
	unique: boolean;
	indexType: string;
}

export interface DbTableSchemaResponse {
	ok: boolean;
	database: string;
	table: string;
	columns: DbColumnInfo[];
	indexes: DbIndexInfo[];
	message?: string;
}

export interface DbTableRowsResponse {
	ok: boolean;
	database: string;
	table: string;
	totalRows: number;
	limit: number;
	offset: number;
	columns: string[];
	rows: string[][];
	message?: string;
}

export interface DbSqlQueryResponse {
	ok: boolean;
	database: string;
	durationMs: number;
	columns: string[];
	rows: string[][];
	rowCount: number;
	message: string;
}

export interface DbSqlImportResponse {
	ok: boolean;
	database: string;
	filename: string;
	bytes: number;
	durationMs: number;
	message: string;
}

export async function fetchLiveDbTables(
	pluginId: DbBrowserPluginId,
	base: string,
	db: string,
	nodeId?: string
): Promise<{ ok: boolean; tables: DbTableInfo[]; message?: string }> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${pluginId}/proxy/databases/${encodeURIComponent(db)}/tables`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tables?: DbTableInfo[];
			message?: string;
		};
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				tables: [],
				message: data.message ?? `Failed loading tables (HTTP ${res.status})`
			};
		}
		return { ok: true, tables: data.tables ?? [] };
	} catch {
		return { ok: false, tables: [], message: `Could not reach ${pluginId} sidecar` };
	}
}

export async function fetchLiveDbTableSchema(
	pluginId: DbBrowserPluginId,
	base: string,
	db: string,
	table: string,
	nodeId?: string
): Promise<DbTableSchemaResponse> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${pluginId}/proxy/databases/${encodeURIComponent(db)}/tables/${encodeURIComponent(table)}/schema`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<DbTableSchemaResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				table,
				columns: [],
				indexes: [],
				message: data.message ?? `Failed loading schema (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			table: data.table ?? table,
			columns: data.columns ?? [],
			indexes: data.indexes ?? []
		};
	} catch {
		return {
			ok: false,
			database: db,
			table,
			columns: [],
			indexes: [],
			message: `Could not reach ${pluginId} sidecar`
		};
	}
}

export async function fetchLiveDbTableRows(
	pluginId: DbBrowserPluginId,
	base: string,
	db: string,
	table: string,
	limit = 50,
	offset = 0,
	nodeId?: string
): Promise<DbTableRowsResponse> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${pluginId}/proxy/databases/${encodeURIComponent(db)}/tables/${encodeURIComponent(table)}/rows?limit=${limit}&offset=${offset}`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<DbTableRowsResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				table,
				totalRows: 0,
				limit,
				offset,
				columns: [],
				rows: [],
				message: data.message ?? `Failed loading rows (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			table: data.table ?? table,
			totalRows: data.totalRows ?? 0,
			limit: data.limit ?? limit,
			offset: data.offset ?? offset,
			columns: data.columns ?? [],
			rows: data.rows ?? []
		};
	} catch {
		return {
			ok: false,
			database: db,
			table,
			totalRows: 0,
			limit,
			offset,
			columns: [],
			rows: [],
			message: `Could not reach ${pluginId} sidecar`
		};
	}
}

export async function runLiveDbSqlQuery(
	pluginId: DbBrowserPluginId,
	base: string,
	db: string,
	sql: string,
	nodeId?: string
): Promise<DbSqlQueryResponse> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${pluginId}/proxy/databases/${encodeURIComponent(db)}/query`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ sql })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<DbSqlQueryResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				durationMs: 0,
				columns: [],
				rows: [],
				rowCount: 0,
				message: data.message ?? `Query failed (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			durationMs: data.durationMs ?? 0,
			columns: data.columns ?? [],
			rows: data.rows ?? [],
			rowCount: data.rowCount ?? 0,
			message: data.message ?? 'Query executed'
		};
	} catch {
		return {
			ok: false,
			database: db,
			durationMs: 0,
			columns: [],
			rows: [],
			rowCount: 0,
			message: `Could not reach ${pluginId} sidecar`
		};
	}
}

export async function importLiveDbSql(
	pluginId: DbBrowserPluginId,
	base: string,
	db: string,
	sql: string,
	filename = 'import.sql',
	nodeId?: string
): Promise<DbSqlImportResponse> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${pluginId}/proxy/databases/${encodeURIComponent(db)}/import`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ sql, filename })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<DbSqlImportResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				filename,
				bytes: sql.length,
				durationMs: 0,
				message: data.message ?? `SQL import failed (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			filename: data.filename ?? filename,
			bytes: data.bytes ?? sql.length,
			durationMs: data.durationMs ?? 0,
			message: data.message ?? `Imported ${filename}`
		};
	} catch {
		return {
			ok: false,
			database: db,
			filename,
			bytes: sql.length,
			durationMs: 0,
			message: `Could not reach ${pluginId} sidecar`
		};
	}
}

// ---------- Customer Portal (:2083) Live Feature Parity (Scoped DB Browser, Files, Per-Domain SSL) ----------

export interface LivePortalDomainSslEntry {
	domain: string;
	isPrimary: boolean;
	httpsEnabled: boolean;
	status: 'valid' | 'expiring' | 'expired' | 'san-mismatch' | 'missing-cert' | 'disabled' | string;
	provider: string;
	issuer?: string | null;
	expiresDays?: number | null;
	matchedSan?: string | null;
	warning?: string | null;
}

export async function fetchLivePortalDbTables(
	base: string,
	db: string
): Promise<{ ok: boolean; tables: DbTableInfo[]; message?: string }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/databases/${encodeURIComponent(db)}/tables`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			tables?: DbTableInfo[];
			message?: string;
		};
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				tables: [],
				message: data.message ?? `Failed loading tables (HTTP ${res.status})`
			};
		}
		return { ok: true, tables: data.tables ?? [] };
	} catch {
		return { ok: false, tables: [], message: 'Could not reach Customer Portal DB API' };
	}
}

export async function fetchLivePortalDbTableSchema(
	base: string,
	db: string,
	table: string
): Promise<DbTableSchemaResponse> {
	try {
		const res = await fetch(
			`${base}/api/portal/v1/databases/${encodeURIComponent(db)}/tables/${encodeURIComponent(table)}/schema`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<DbTableSchemaResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				table,
				columns: [],
				indexes: [],
				message: data.message ?? `Failed loading schema (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			table: data.table ?? table,
			columns: data.columns ?? [],
			indexes: data.indexes ?? []
		};
	} catch {
		return {
			ok: false,
			database: db,
			table,
			columns: [],
			indexes: [],
			message: 'Could not reach Customer Portal DB API'
		};
	}
}

export async function fetchLivePortalDbTableRows(
	base: string,
	db: string,
	table: string,
	limit = 50,
	offset = 0
): Promise<DbTableRowsResponse> {
	try {
		const res = await fetch(
			`${base}/api/portal/v1/databases/${encodeURIComponent(db)}/tables/${encodeURIComponent(table)}/rows?limit=${limit}&offset=${offset}`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<DbTableRowsResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				table,
				totalRows: 0,
				limit,
				offset,
				columns: [],
				rows: [],
				message: data.message ?? `Failed loading rows (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			table: data.table ?? table,
			totalRows: data.totalRows ?? 0,
			limit: data.limit ?? limit,
			offset: data.offset ?? offset,
			columns: data.columns ?? [],
			rows: data.rows ?? []
		};
	} catch {
		return {
			ok: false,
			database: db,
			table,
			totalRows: 0,
			limit,
			offset,
			columns: [],
			rows: [],
			message: 'Could not reach Customer Portal DB API'
		};
	}
}

export async function runLivePortalDbSqlQuery(
	base: string,
	db: string,
	sql: string
): Promise<DbSqlQueryResponse> {
	try {
		const res = await fetch(`${base}/api/portal/v1/databases/${encodeURIComponent(db)}/query`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ sql })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<DbSqlQueryResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				durationMs: 0,
				columns: [],
				rows: [],
				rowCount: 0,
				message: data.message ?? `Query failed (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			durationMs: data.durationMs ?? 0,
			columns: data.columns ?? [],
			rows: data.rows ?? [],
			rowCount: data.rowCount ?? 0,
			message: data.message ?? 'Query executed'
		};
	} catch {
		return {
			ok: false,
			database: db,
			durationMs: 0,
			columns: [],
			rows: [],
			rowCount: 0,
			message: 'Could not reach Customer Portal DB API'
		};
	}
}

export async function importLivePortalDbSql(
	base: string,
	db: string,
	sql: string,
	filename = 'import.sql'
): Promise<DbSqlImportResponse> {
	try {
		const res = await fetch(`${base}/api/portal/v1/databases/${encodeURIComponent(db)}/import`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ sql, filename })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<DbSqlImportResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				database: db,
				filename,
				bytes: sql.length,
				durationMs: 0,
				message: data.message ?? `SQL import failed (HTTP ${res.status})`
			};
		}
		return {
			ok: true,
			database: data.database ?? db,
			filename: data.filename ?? filename,
			bytes: data.bytes ?? sql.length,
			durationMs: data.durationMs ?? 0,
			message: data.message ?? `Imported ${filename}`
		};
	} catch {
		return {
			ok: false,
			database: db,
			filename,
			bytes: sql.length,
			durationMs: 0,
			message: 'Could not reach Customer Portal DB API'
		};
	}
}

export async function mkdirLivePortalFile(
	base: string,
	domain: string,
	path: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/files/mkdir`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ domain, path })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Directory created' : `Failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach Customer Portal Files API' };
	}
}

export async function renameLivePortalFile(
	base: string,
	domain: string,
	from: string,
	to: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/files/rename`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ domain, from, to })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Renamed' : `Rename failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach Customer Portal Files API' };
	}
}

export async function uploadLivePortalFile(
	base: string,
	domain: string,
	dir: string,
	filename: string,
	contentBase64: string
): Promise<LiveApiMessage & { path?: string; bytes?: number }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/files/upload`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ domain, dir, filename, contentBase64 })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { path?: string; bytes?: number }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? `Uploaded ${filename}` : `Upload failed (HTTP ${res.status})`),
			path: data.path,
			bytes: data.bytes
		};
	} catch {
		return { ok: false, message: 'Could not reach Customer Portal Files API' };
	}
}

export async function extractLivePortalFile(
	base: string,
	domain: string,
	path: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/portal/v1/files/extract`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ domain, path })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Archive extracted' : `Extract failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach Customer Portal Files API' };
	}
}

export async function fetchLivePortalDomainsSsl(
	base: string
): Promise<{ ok: boolean; domains: LivePortalDomainSslEntry[] }> {
	try {
		const res = await fetch(`${base}/api/portal/v1/domains/ssl`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			domains?: LivePortalDomainSslEntry[];
		};
		if (!res.ok || data.ok === false) {
			return { ok: false, domains: [] };
		}
		return { ok: true, domains: data.domains ?? [] };
	} catch {
		return { ok: false, domains: [] };
	}
}

export async function issueLivePortalDomainSsl(
	base: string,
	domain: string
): Promise<LiveApiMessage & { mode?: string }> {
	try {
		const res = await fetch(
			`${base}/api/portal/v1/domains/${encodeURIComponent(domain)}/ssl/issue`,
			{
				method: 'POST',
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage & { mode?: string }>;
		return {
			ok: res.ok && data.ok !== false,
			message:
				data.message ?? (res.ok ? `Auto-SSL updated for ${domain}` : `Auto-SSL failed (HTTP ${res.status})`),
			mode: data.mode
		};
	} catch {
		return { ok: false, message: 'Could not reach Customer Portal SSL API' };
	}
}

// ---------- Phase 5: Multi-Node Fleet 1-Click Join & Internal mTLS CA ----------

export interface FleetJoinTokenView {
	id: string;
	label: string;
	region: string;
	controlUrl: string;
	createdAt: string;
	expiresAt: string;
	consumed: boolean;
	consumedBy?: string | null;
}

export interface FleetCaInfo {
	ready: boolean;
	subject: string;
	fingerprintSha256: string;
	expiresAt: string;
	mtlsClientReady: boolean;
	caCertPem: string;
	caCertPath: string;
	activeJoinTokens: FleetJoinTokenView[];
}

export interface IssuedJoinTokenResponse {
	ok: boolean;
	tokenId?: string;
	token?: string;
	label?: string;
	region?: string;
	controlUrl?: string;
	ttlMinutes?: number;
	expiresAt?: string;
	installCommand?: string;
	message?: string;
}

export async function fetchLiveFleetCa(base: string): Promise<FleetCaInfo | null> {
	try {
		const res = await fetch(`${base}/api/v1/fleet/ca`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as FleetCaInfo;
	} catch {
		return null;
	}
}

export async function createLiveFleetJoinToken(
	base: string,
	payload: { label?: string; region?: string; controlUrl?: string; ttlMinutes?: number }
): Promise<IssuedJoinTokenResponse> {
	try {
		const res = await fetch(`${base}/api/v1/fleet/join-tokens`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as Partial<IssuedJoinTokenResponse>;
		if (!res.ok || data.ok === false) {
			return {
				ok: false,
				message: data.message ?? `Failed generating join token (HTTP ${res.status})`
			};
		}
		return { ok: true, ...data };
	} catch {
		return { ok: false, message: 'Could not reach vpaneld Fleet CA API' };
	}
}

export async function revokeLiveFleetJoinToken(
	base: string,
	id: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(`${base}/api/v1/fleet/join-tokens/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Join token revoked' : `Revoke failed (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpaneld Fleet CA API' };
	}
}

// ---------- Phase 5: Panel Self-Update Engine (Verified SHA-256 + Atomic Rollback) ----------

export interface SystemUpdateHistoryEntry {
	id: string;
	timestamp: string;
	action: 'check' | 'dry-run' | 'apply' | 'rollback' | string;
	fromVersion: string;
	toVersion: string;
	sha256Prefix: string;
	status: 'ok' | 'failed' | 'rolled-back' | string;
	message: string;
}

export interface SystemUpdateStatus {
	ok: boolean;
	currentVersion: string;
	targetBinary: string;
	arch: string;
	binaryPath: string;
	systemdAvailable: boolean;
	repo: string;
	channel: 'stable' | 'prerelease' | string;
	autoCheckEnabled: boolean;
	lastCheckedAt?: string | null;
	latestVersion?: string | null;
	updateAvailable: boolean;
	releaseNotes?: string | null;
	releaseUrl?: string | null;
	publishedAt?: string | null;
	downloadUrl?: string | null;
	checksumUrl?: string | null;
	backupAvailable: boolean;
	backupVersion?: string | null;
	history: SystemUpdateHistoryEntry[];
}

export async function fetchLiveSystemUpdateStatus(
	base: string
): Promise<SystemUpdateStatus | null> {
	try {
		const res = await fetch(`${base}/api/v1/panel-updates/status`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemUpdateStatus;
	} catch {
		return null;
	}
}

export async function checkLiveSystemUpdates(
	base: string,
	channel?: 'stable' | 'prerelease'
): Promise<{ ok: boolean; message: string; status?: SystemUpdateStatus }> {
	try {
		const res = await fetch(`${base}/api/v1/panel-updates/check`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(channel ? { channel } : {})
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			message?: string;
			status?: SystemUpdateStatus;
		};
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Checked for updates' : `Update check failed (HTTP ${res.status})`),
			status: data.status
		};
	} catch {
		return { ok: false, message: 'Could not reach vpaneld updater API' };
	}
}

export async function applyLiveSystemUpdate(
	base: string,
	payload: {
		targetVersion?: string;
		downloadUrl?: string;
		checksumUrl?: string;
		expectedSha256?: string;
		dryRun?: boolean;
	}
): Promise<{
	ok: boolean;
	message: string;
	dryRun?: boolean;
	verifiedSha256?: string;
	status?: SystemUpdateStatus;
}> {
	try {
		const res = await fetch(`${base}/api/v1/panel-updates/apply`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload)
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			message?: string;
			dryRun?: boolean;
			verifiedSha256?: string;
			status?: SystemUpdateStatus;
		};
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Update applied' : `Update failed (HTTP ${res.status})`),
			dryRun: data.dryRun,
			verifiedSha256: data.verifiedSha256,
			status: data.status
		};
	} catch {
		return { ok: false, message: 'Could not reach vpaneld updater API' };
	}
}

export async function rollbackLiveSystemUpdate(
	base: string
): Promise<{ ok: boolean; message: string; status?: SystemUpdateStatus }> {
	try {
		const res = await fetch(`${base}/api/v1/panel-updates/rollback`, {
			method: 'POST',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json().catch(() => ({}))) as {
			ok?: boolean;
			message?: string;
			status?: SystemUpdateStatus;
		};
		return {
			ok: res.ok && data.ok !== false,
			message: data.message ?? (res.ok ? 'Rolled back binary' : `Rollback failed (HTTP ${res.status})`),
			status: data.status
		};
	} catch {
		return { ok: false, message: 'Could not reach vpaneld updater API' };
	}
}

export async function updateLiveSystemUpdateConfig(
	base: string,
	patch: { channel?: 'stable' | 'prerelease'; autoCheckEnabled?: boolean; repo?: string }
): Promise<SystemUpdateStatus | null> {
	try {
		const res = await fetch(`${base}/api/v1/panel-updates/config`, {
			method: 'PUT',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(patch)
		});
		if (!res.ok) return null;
		return (await res.json()) as SystemUpdateStatus;
	} catch {
		return null;
	}
}

// ---------- Live 2FA TOTP Verification & Safe Anti-Lockout SSH Port Hardening ----------

export async function verifyLiveUserTotp(
	base: string,
	userId: string,
	code: string,
	nodeId?: string
): Promise<LiveApiMessage> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/users/${encodeURIComponent(userId)}/totp/verify`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
				credentials: 'include',
				body: JSON.stringify({ code })
			}
		);
		const data = (await res.json().catch(() => ({}))) as Partial<LiveApiMessage>;
		return {
			ok: res.ok && data.ok !== false,
			message:
				data.message ?? (res.ok ? '2FA TOTP code verified!' : `Invalid 6-digit code (HTTP ${res.status})`)
		};
	} catch {
		return { ok: false, message: 'Could not reach vpaneld 2FA verification endpoint' };
	}
}

export async function changeLiveSshPort(
	base: string,
	port: number,
	nodeId?: string
): Promise<
	LiveApiMessage & {
		previousPort?: number;
		newPort?: number;
		firewallOpened?: boolean;
		sshdReloaded?: boolean;
		config?: HostSecurityConfig;
	}
> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/security/ssh-port`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ port })
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & {
				previousPort?: number;
				newPort?: number;
				firewallOpened?: boolean;
				sshdReloaded?: boolean;
				config?: HostSecurityConfig;
			}
		>;
		return {
			ok: res.ok && data.ok !== false,
			message:
				data.message ?? (res.ok ? `SSH port changed to ${port}` : `SSH port update failed (HTTP ${res.status})`),
			previousPort: data.previousPort,
			newPort: data.newPort,
			firewallOpened: data.firewallOpened,
			sshdReloaded: data.sshdReloaded,
			config: data.config
		};
	} catch {
		return { ok: false, message: 'Could not reach vpaneld SSH hardening endpoint' };
	}
}

// ---------- Remote Signed Plugin Registry ----------

export interface LivePluginRegistryStatus {
	registryUrl: string;
	channel: string;
	source: 'remote-verified' | 'remote-unsigned' | 'remote-cached' | 'embedded-local' | string;
	lastSyncedAt?: string | null;
	pluginCount: number;
	signatureVerified: boolean;
	publicKeyFingerprint: string;
	lastError?: string | null;
}

export async function fetchLivePluginRegistryStatus(
	base: string,
	nodeId?: string
): Promise<LivePluginRegistryStatus | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/registry`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LivePluginRegistryStatus;
	} catch {
		return null;
	}
}

export async function syncLivePluginRegistry(
	base: string,
	payload?: { registryUrl?: string; channel?: string },
	nodeId?: string
): Promise<LiveApiMessage & { status?: LivePluginRegistryStatus }> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/registry/sync`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify(payload ?? {})
		});
		const data = (await res.json().catch(() => ({}))) as Partial<
			LiveApiMessage & { status?: LivePluginRegistryStatus }
		>;
		return {
			ok: res.ok && data.ok !== false,
			message:
				data.message ??
				(res.ok ? 'Plugin registry synced' : `Registry sync failed (HTTP ${res.status})`),
			status: data.status
		};
	} catch {
		return { ok: false, message: 'Could not reach vpaneld plugin registry endpoint' };
	}
}

export interface LiveMailHealth {
	ok: boolean;
	postfixInstalled: boolean;
	dovecotInstalled: boolean;
	opendkimInstalled: boolean;
	dkimMilterActive: boolean;
	smtpSubmissionActive?: boolean;
	smtpPort25Active?: boolean;
	imapActive?: boolean;
	rspamdInstalled: boolean;
	radicaleInstalled?: boolean;
	caldavActive?: boolean;
}

export async function fetchLivePluginHealth(
	base: string,
	pluginId: string,
	nodeId?: string
): Promise<Record<string, unknown> | null> {
	try {
		const res = await fetch(
			`${nodeApiPrefix(base, nodeId)}/plugins/${encodeURIComponent(pluginId)}/proxy/health`,
			{
				headers: { Accept: 'application/json' },
				credentials: 'include'
			}
		);
		if (!res.ok) return null;
		return (await res.json()) as Record<string, unknown>;
	} catch {
		return null;
	}
}

export async function fetchLiveMailHealth(
	base: string,
	nodeId?: string
): Promise<LiveMailHealth | null> {
	try {
		const res = await fetch(`${nodeApiPrefix(base, nodeId)}/plugins/mail-suite/proxy/health`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return null;
		return (await res.json()) as LiveMailHealth;
	} catch {
		return null;
	}
}

// ============================================================================
// WebAuthn / Passkey Admin Authentication
// ============================================================================

export interface LiveAdminPasskey {
	id: string;
	username: string;
	name: string;
	rpId: string;
	createdAt: string;
	lastUsedAt?: string | null;
}

export async function updateLiveFleetNode(
	base: string,
	nodeId: string,
	version?: string
): Promise<{
	ok: boolean;
	message: string;
	previousVersion?: string;
	targetVersion?: string;
	sidecarsUpdated?: number;
}> {
	try {
		const res = await fetch(`${base}/api/v1/fleet/nodes/${encodeURIComponent(nodeId)}/update`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ version: version ?? 'latest' })
		});
		const data = (await res.json()) as {
			ok?: boolean;
			message?: string;
			previousVersion?: string;
			targetVersion?: string;
			sidecarsUpdated?: number;
		};
		return {
			ok: res.ok && Boolean(data.ok),
			message: data.message ?? (res.ok ? 'Agent updated' : `Update failed (HTTP ${res.status})`),
			previousVersion: data.previousVersion,
			targetVersion: data.targetVersion,
			sidecarsUpdated: data.sidecarsUpdated
		};
	} catch (e) {
		return { ok: false, message: e instanceof Error ? e.message : 'Network error' };
	}
}

export async function fetchLivePasskeyStatus(
	base: string
): Promise<{ available: boolean; registeredCount: number }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/passkey/status`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return { available: false, registeredCount: 0 };
		const data = (await res.json()) as { available?: boolean; registeredCount?: number };
		return {
			available: Boolean(data.available),
			registeredCount: Number(data.registeredCount ?? 0)
		};
	} catch {
		return { available: false, registeredCount: 0 };
	}
}

export async function fetchLiveAdminPasskeys(base: string): Promise<LiveAdminPasskey[]> {
	try {
		const res = await fetch(`${base}/api/v1/auth/passkeys`, {
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		if (!res.ok) return [];
		const data = (await res.json()) as { passkeys?: LiveAdminPasskey[] };
		return Array.isArray(data.passkeys) ? data.passkeys : [];
	} catch {
		return [];
	}
}

export async function startLivePasskeyRegister(
	base: string,
	name: string
): Promise<{ ok: boolean; challengeId?: string; options?: Record<string, unknown>; message?: string }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/passkey/register/start`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ name })
		});
		const data = (await res.json()) as {
			ok?: boolean;
			challengeId?: string;
			options?: Record<string, unknown>;
			message?: string;
		};
		return {
			ok: res.ok && Boolean(data.ok),
			challengeId: data.challengeId,
			options: data.options,
			message: data.message
		};
	} catch (e) {
		return { ok: false, message: e instanceof Error ? e.message : 'Network error' };
	}
}

export async function finishLivePasskeyRegister(
	base: string,
	challengeId: string,
	credential: Record<string, unknown>
): Promise<{ ok: boolean; message: string; passkey?: LiveAdminPasskey }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/passkey/register/finish`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ challengeId, credential })
		});
		const data = (await res.json()) as {
			ok?: boolean;
			message?: string;
			passkey?: LiveAdminPasskey;
		};
		return {
			ok: res.ok && Boolean(data.ok),
			message: data.message ?? (res.ok ? 'Passkey registered' : 'Passkey registration failed'),
			passkey: data.passkey
		};
	} catch (e) {
		return { ok: false, message: e instanceof Error ? e.message : 'Network error' };
	}
}

export async function deleteLiveAdminPasskey(
	base: string,
	id: string
): Promise<{ ok: boolean; message: string }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/passkeys/${encodeURIComponent(id)}`, {
			method: 'DELETE',
			headers: { Accept: 'application/json' },
			credentials: 'include'
		});
		const data = (await res.json()) as { ok?: boolean; message?: string };
		return {
			ok: res.ok && Boolean(data.ok),
			message: data.message ?? (res.ok ? 'Passkey removed' : 'Failed to remove passkey')
		};
	} catch (e) {
		return { ok: false, message: e instanceof Error ? e.message : 'Network error' };
	}
}

export async function startLivePasskeyLogin(
	base: string
): Promise<{ ok: boolean; challengeId?: string; options?: Record<string, unknown>; message?: string }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/passkey/login/start`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: '{}'
		});
		const data = (await res.json()) as {
			ok?: boolean;
			challengeId?: string;
			options?: Record<string, unknown>;
			message?: string;
		};
		return {
			ok: res.ok && Boolean(data.ok),
			challengeId: data.challengeId,
			options: data.options,
			message: data.message
		};
	} catch (e) {
		return { ok: false, message: e instanceof Error ? e.message : 'Network error' };
	}
}

export async function finishLivePasskeyLogin(
	base: string,
	challengeId: string,
	credential: Record<string, unknown>
): Promise<{ ok: boolean; message: string; session?: { username: string } }> {
	try {
		const res = await fetch(`${base}/api/v1/auth/passkey/login/finish`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
			credentials: 'include',
			body: JSON.stringify({ challengeId, credential })
		});
		const data = (await res.json()) as {
			ok?: boolean;
			message?: string;
			session?: { username: string };
		};
		return {
			ok: res.ok && Boolean(data.ok),
			message: data.message ?? (res.ok ? 'Signed in' : 'Passkey authentication failed'),
			session: data.session
		};
	} catch (e) {
		return { ok: false, message: e instanceof Error ? e.message : 'Network error' };
	}
}
