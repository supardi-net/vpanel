import {
	addLiveCronJob,
	addLiveDnsRecord,
	addLiveFirewallRule,
	addLivePgHbaRule,
	addLiveSshKey,
	appendLiveAuditLog,
	applyLiveFail2BanPreset,
	applyLiveOsUpdates,
	applyLiveSecurityBaseline,
	banLiveFail2BanIp,
	changeLiveSshPort,
	checkLiveBackupVault,
	connectLiveMetricsWs,
	controlLiveDockerContainer,
	createLiveAlertChannel,
	createLiveApiToken,
	createLiveBackupPolicy,
	createLiveBackupTarget,
	createLiveDeployWebhook,
	createLiveDnsZone,
	createLiveDockerContainer,
	createLiveHostingPackage,
	createLiveHostingTenant,
	createLiveMailAlias,
	createLiveMailDomain,
	createLiveMailMailbox,
	createLiveMariaDbDatabase,
	createLiveMariaDbUser,
	createLiveNginxSite,
	createLivePgBackup,
	createLivePgDatabase,
	createLivePgRole,
	createLivePhpWpSite,
	createLiveRedisAclUser,
	createLiveSftpAccount,
	createLiveUser,
	createLiveWpStaging,
	deleteLiveAlertChannel,
	deleteLiveBackupPolicy,
	deleteLiveBackupSnapshot,
	deleteLiveBackupTarget,
	deleteLiveCronJob,
	deleteLiveDeployWebhook,
	deleteLiveDnsRecord,
	deleteLiveDnsZone,
	deleteLiveFirewallRule,
	deleteLiveHostingPackage,
	deleteLiveHostingTenant,
	deleteLiveMailAlias,
	deleteLiveMailDomain,
	deleteLiveMailMailbox,
	deleteLiveMailQueueItem,
	deleteLiveNginxSite,
	deleteLivePgHbaRule,
	deleteLivePhpWpSite,
	deleteLiveRedisAclUser,
	deleteLiveSftpAccount,
	deleteLiveSshKey,
	dropLiveMariaDbDatabase,
	dropLiveMariaDbUser,
	dropLivePgDatabase,
	dropLivePgRole,
	dumpLiveMariaDbDatabase,
	fetchLiveAdminHostingState,
	fetchLiveAlertChannels,
	fetchLiveApiTokens,
	fetchLiveAuditLogs,
	fetchLiveAuthMe,
	fetchLiveAuthSessions,
	fetchLiveBackupRecoveryKey,
	fetchLiveBackupState,
	fetchLiveCronJobs,
	fetchLiveDeployWebhooks,
	fetchLiveDnsState,
	fetchLiveDockerState,
	fetchLiveFail2BanState,
	fetchLiveFirewall,
	fetchLiveFleetNodes,
	fetchLiveMailState,
	fetchLiveMariaDbState,
	fetchLiveNginxState,
	fetchLiveOsUpdates,
	fetchLivePhpWpState,
	fetchLivePlugins,
	fetchLivePostgresState,
	fetchLiveRedisState,
	fetchLiveSecurityAudit,
	fetchLiveServiceLogs,
	fetchLiveServices,
	fetchLiveSettings,
	fetchLiveSftpAccounts,
	fetchLiveSshKeys,
	fetchLiveSystemMailer,
	fetchLiveSystemMetrics,
	fetchLiveSystemSummary,
	fetchLiveUsers,
	flushLiveMailQueue,
	flushLivePhpWpSiteCache,
	flushLiveRedisCache,
	installLivePlugin,
	issueLiveHostingSsoToken,
	logoutLive,
	probeLiveBackend,
	pruneLiveDockerUnused,
	pushLiveWpStaging,
	registerLiveFleetNode,
	removeLiveFleetNode,
	renewDueLiveNginxAcmeCerts,
	resolveLiveApiBase,
	restartLivePlugin,
	restoreLiveBackupSnapshot,
	revokeLiveApiToken,
	revokeLiveAuthSession,
	rollbackLivePlugin,
	rotateLiveDeployWebhookSecret,
	rotateLiveMailDomainDkim,
	runLiveBackupPolicy,
	runLiveCronJob,
	runLiveServiceAction,
	saveLiveSystemMailer,
	scanLiveDockerImages,
	testLiveAlertChannel,
	testLiveBackupTarget,
	testLiveDeployWebhook,
	testLiveSystemMailer,
	toggleLiveAlertChannel,
	toggleLiveCronJob,
	toggleLiveDeployWebhook,
	toggleLiveDnsZoneSec,
	toggleLiveFail2BanJail,
	toggleLiveFirewallGlobal,
	toggleLiveHostingTenantSuspend,
	toggleLiveMailMailbox,
	toggleLivePgExtension,
	toggleLivePlugin,
	toggleLiveSftpAccount,
	toggleLiveUserStatus,
	toggleLiveUserTotp,
	triggerLiveRedisBgSave,
	unbanLiveFail2BanIp,
	verifyLiveUserTotp,
	uninstallLivePlugin,
	updateLiveDnsConfig,
	updateLiveDockerSecurity,
	updateLiveFail2BanIgnoreIps,
	updateLiveFail2BanJail,
	updateLiveMailAntiSpam,
	updateLiveMailDomainPolicy,
	updateLiveMailSmtp,
	updateLiveMariaDbConfig,
	updateLiveNginxGlobalSecurity,
	updateLiveNginxSite,
	updateLivePgTuning,
	updateLivePhpRuntime,
	updateLivePhpWpSite,
	updateLivePlugin,
	updateLiveRedisConfig,
	updateLiveSecurityPolicy,
	updateLiveSettings,
	verifyLiveMailDomainDns,
	verifyLiveNginxTls,
	type LivePluginStatus
} from '#lib/api/client';
import {
	createBlankServerNode,
	createInitialPersistedState,
	INITIAL_PLUGINS
} from '#lib/api/mock-data';
import type {
	ActivityEvent,
	AlertChannel,
	ApiToken,
	AuditLogEntry,
	BackupPolicy,
	BackupTarget,
	CronJob,
	DeployWebhook,
	DnsRecord,
	DnsZone,
	DockerContainer,
	DockerData,
	DockerSecurityConfig,
	DockerStack,
	Fail2BanData,
	Fail2BanJail,
	FileEntry,
	FirewallRule,
	FtpAccount,
	HostSecurityConfig,
	HostingPackage,
	HostingTenant,
	HostingTenantsData,
	LiveMetrics,
	MailAlias,
	MailAntiSpamConfig,
	MailDomain,
	MailMailbox,
	MailServerData,
	MailSmtpConfig,
	MariaDbData,
	MariaDbDatabase,
	MariaDbUser,
	NginxData,
	NginxGlobalSecurity,
	NginxSite,
	OsPackageUpdate,
	PanelSession,
	PanelSettings,
	PanelUser,
	PersistedPanelState,
	PgBackupSnapshot,
	PgDatabase,
	PgHbaRule,
	PgRole,
	PgTuningConfig,
	PhpRuntimeVersion,
	PhpWordPressData,
	PhpWpSite,
	PluginManifest,
	PostgresData,
	PowerDnsConfig,
	PowerDnsData,
	RedisAclUser,
	RedisData,
	S3BackupData,
	SecurityAuditCheck,
	ServerConnectionMode,
	ServerNodeState,
	SshKey,
	SystemMailerConfig,
	SystemService,
	SystemSummary
} from '#lib/api/types';
import { toastStore } from './toast.svelte';

const STORAGE_KEY = 'vpanel:mock-state:v17';

function nowHHMM(): string {
	const d = new Date();
	return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

function nowFull(): string {
	const d = new Date();
	const y = d.getFullYear();
	const m = String(d.getMonth() + 1).padStart(2, '0');
	const day = String(d.getDate()).padStart(2, '0');
	return `${y}-${m}-${day} ${nowHHMM()}`;
}

function clamp(v: number, min: number, max: number): number {
	return Math.max(min, Math.min(max, v));
}

function sanitizeTransientPlugins(plugins: PluginManifest[]): PluginManifest[] {
	const cleaned = plugins.map((p) => {
		if (p.status === 'downloading' || p.status === 'installing') {
			return { ...p, status: 'available' as const, progress: 0, statusText: undefined };
		}
		if (p.status === 'updating' || p.status === 'uninstalling') {
			return { ...p, status: 'installed' as const, progress: 100, statusText: undefined };
		}
		return p;
	});
	// Automatically backfill newly added official catalog plugins into older persisted localStorage states
	const existingIds = new Set(cleaned.map((p) => p.id));
	for (const catalogPlugin of INITIAL_PLUGINS) {
		if (!existingIds.has(catalogPlugin.id)) {
			cleaned.push({
				...structuredClone(catalogPlugin),
				status: 'available',
				enabled: false,
				progress: 0,
				installedAt: undefined
			});
		}
	}
	return cleaned;
}

function loadState(): PersistedPanelState {
	const fallback = createInitialPersistedState();
	if (typeof window === 'undefined') return fallback;
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (!raw) return fallback;
		const parsed = JSON.parse(raw) as Partial<PersistedPanelState>;
		if (!Array.isArray(parsed.servers) || parsed.servers.length === 0) return fallback;
		const servers = parsed.servers.map((srv) => ({
			...srv,
			plugins: sanitizeTransientPlugins(srv.plugins ?? [])
		}));
		const activeServerId = servers.some((s) => s.id === parsed.activeServerId)
			? (parsed.activeServerId as string)
			: servers[0].id;
		return { activeServerId, servers };
	} catch {
		return fallback;
	}
}

export type FetchSectionKey =
	| 'summary'
	| 'plugins'
	| 'services'
	| 'firewall'
	| 'cron'
	| 'security'
	| 'osUpdates'
	| 'audit'
	| 'users'
	| 'fleet'
	| 'settings'
	| 'alerts'
	| 'webhooks'
	| 'hosting';

function createSectionLoadingMap(initial = false): Record<FetchSectionKey, boolean> {
	return {
		summary: initial,
		plugins: initial,
		services: initial,
		firewall: initial,
		cron: initial,
		security: initial,
		osUpdates: initial,
		audit: initial,
		users: initial,
		fleet: initial,
		settings: initial,
		alerts: initial,
		webhooks: initial,
		hosting: initial
	};
}

export interface RouteDataRequirements {
	sections: FetchSectionKey[];
	pluginId?: string;
	includeAllActivePlugins?: boolean;
}

const LIVE_SIDECAR_PLUGIN_IDS = new Set([
	'nginx-proxy',
	'docker-engine',
	'postgres-db',
	's3-backup',
	'mail-suite',
	'powerdns',
	'redis-cache',
	'fail2ban-shield',
	'mariadb-db',
	'php-wordpress',
	'uptime-monitor',
	'git-apps'
]);

const SECTION_CACHE_TTL_MS = 30_000;

export function resolveRouteRequirements(pathname: string): RouteDataRequirements {
	const path = pathname.replace(/\/+$/, '') || '/';
	if (path === '/') {
		return {
			sections: ['summary', 'plugins', 'security', 'osUpdates', 'services', 'firewall', 'audit']
		};
	}
	if (path === '/servers' || path.startsWith('/servers/')) {
		return { sections: ['summary', 'plugins', 'fleet'] };
	}
	if (path === '/plugins') {
		return { sections: ['summary', 'plugins', 'settings'] };
	}
	if (path === '/plugins/hosting-tenants' || path.startsWith('/plugins/hosting-tenants/')) {
		return { sections: ['summary', 'plugins', 'hosting'] };
	}
	if (path.startsWith('/plugins/')) {
		const pluginId = path.split('/')[2];
		return { sections: ['summary', 'plugins'], pluginId };
	}
	if (path === '/services' || path.startsWith('/services/')) {
		return { sections: ['summary', 'plugins', 'services', 'osUpdates'] };
	}
	if (path === '/firewall' || path.startsWith('/firewall/')) {
		return { sections: ['summary', 'plugins', 'firewall', 'settings'] };
	}
	if (path === '/cron' || path.startsWith('/cron/')) {
		return { sections: ['summary', 'plugins', 'cron'] };
	}
	if (path === '/users' || path.startsWith('/users/')) {
		return { sections: ['summary', 'plugins', 'users'] };
	}
	if (path === '/security' || path.startsWith('/security/')) {
		return {
			sections: ['summary', 'plugins', 'security', 'firewall', 'osUpdates'],
			includeAllActivePlugins: true
		};
	}
	if (path === '/audit' || path.startsWith('/audit/')) {
		return { sections: ['summary', 'plugins', 'audit'] };
	}
	if (path === '/settings/notifications' || path.startsWith('/settings/notifications/')) {
		return { sections: ['summary', 'plugins', 'settings', 'alerts'] };
	}
	if (path === '/settings/webhooks' || path.startsWith('/settings/webhooks/')) {
		return { sections: ['summary', 'plugins', 'settings', 'webhooks'] };
	}
	if (path === '/settings' || path.startsWith('/settings/')) {
		return { sections: ['summary', 'plugins', 'settings'] };
	}
	// /files, /terminal, and other self-contained routes only need shell basics
	return { sections: ['summary', 'plugins'] };
}

class PanelStore {
	servers = $state<ServerNodeState[]>(createInitialPersistedState().servers);
	activeServerId = $state<string>(createInitialPersistedState().activeServerId);
	isLoadingNode = $state(false);
	isHydratingLive = $state(false);
	sectionLoading = $state<Record<FetchSectionKey, boolean>>(createSectionLoadingMap(false));
	pluginLoading = $state<Record<string, boolean>>({});
	restartingPluginId = $state<string | null>(null);
	backendMode = $state<'mock' | 'live'>('mock');
	liveBackendVersion = $state<string | null>(null);
	liveApiBase = $state<string | null>(null);
	liveTotpEnabled = $state<boolean>(false);
	authChecking = $state<boolean>(false);
	authRequired = $state<boolean>(false);
	authenticated = $state<boolean>(false);
	currentAdminUser = $state<string>('supardi');
	currentSessionId = $state<string | null>(null);

	isLoadingPlugins = $derived(
		this.isLoadingNode || this.isHydratingLive || this.sectionLoading.plugins
	);

	private initialized = false;
	private hydrationEpoch = 0;
	private currentRoutePath = '/';
	private sectionFetchedAt = new Map<string, number>();
	private sectionInFlight = new Map<string, Promise<void>>();
	private pluginFetchedAt = new Map<string, number>();
	private pluginInFlight = new Map<string, Promise<void>>();
	private metricTimer: ReturnType<typeof setInterval> | null = null;
	private switchTimer: ReturnType<typeof setTimeout> | null = null;
	private liveWs: WebSocket | null = null;

	isSectionLoading(section: FetchSectionKey): boolean {
		return this.isLoadingNode || this.sectionLoading[section];
	}

	isPluginDataLoading(pluginId: string): boolean {
		return (
			this.isLoadingNode ||
			this.sectionLoading.plugins ||
			Boolean(this.pluginLoading[pluginId])
		);
	}

	private setSectionLoading(section: FetchSectionKey, loading: boolean, epoch?: number) {
		if (epoch !== undefined && epoch !== this.hydrationEpoch) return;
		this.sectionLoading = { ...this.sectionLoading, [section]: loading };
	}

	private setPluginLoading(pluginId: string, loading: boolean, epoch?: number) {
		if (epoch !== undefined && epoch !== this.hydrationEpoch) return;
		this.pluginLoading = { ...this.pluginLoading, [pluginId]: loading };
	}

	private clearAllLoadingFlags() {
		this.isHydratingLive = false;
		this.sectionLoading = createSectionLoadingMap(false);
		this.pluginLoading = {};
		this.sectionFetchedAt.clear();
		this.sectionInFlight.clear();
		this.pluginFetchedAt.clear();
		this.pluginInFlight.clear();
	}

	activeServer = $derived<ServerNodeState>(
		this.servers.find((s) => s.id === this.activeServerId) ?? this.servers[0]
	);

	// Per-active-server reactive projections (keeps all existing views seamlessly multi-server!)
	system = $derived<SystemSummary>(this.activeServer.system);
	metrics = $derived<LiveMetrics>(this.activeServer.metrics);
	plugins = $derived<PluginManifest[]>(this.activeServer.plugins);
	mail = $derived<MailServerData>(this.activeServer.mail);
	nginx = $derived<NginxData>(this.activeServer.nginx);
	postgres = $derived<PostgresData>(this.activeServer.postgres);
	docker = $derived<DockerData>(this.activeServer.docker);
	powerdns = $derived<PowerDnsData>(this.activeServer.powerdns);
	backup = $derived<S3BackupData>(this.activeServer.backup);
	redis = $derived<RedisData>(this.activeServer.redis);
	fail2ban = $derived<Fail2BanData>(this.activeServer.fail2ban);
	mariadb = $derived<MariaDbData>(this.activeServer.mariadb);
	phpWp = $derived<PhpWordPressData>(this.activeServer.phpWp);
	hosting = $derived<HostingTenantsData>(this.activeServer.hosting);
	services = $derived<SystemService[]>(this.activeServer.services);
	files = $derived<FileEntry[]>(this.activeServer.files);
	cronJobs = $derived<CronJob[]>(this.activeServer.cronJobs);
	users = $derived<PanelUser[]>(this.activeServer.users);
	sshKeys = $derived<SshKey[]>(this.activeServer.sshKeys);
	firewallRules = $derived<FirewallRule[]>(this.activeServer.firewallRules);
	settings = $derived<PanelSettings>(this.activeServer.settings);
	activities = $derived<ActivityEvent[]>(this.activeServer.activities);
	security = $derived<HostSecurityConfig>(this.activeServer.security);
	sessions = $derived<PanelSession[]>(this.activeServer.sessions);
	apiTokens = $derived<ApiToken[]>(this.activeServer.apiTokens);
	auditLogs = $derived<AuditLogEntry[]>(this.activeServer.auditLogs);
	osUpdates = $derived<OsPackageUpdate[]>(this.activeServer.osUpdates);
	alertChannels = $derived<AlertChannel[]>(this.activeServer.alertChannels);
	mailer = $derived<SystemMailerConfig>(this.activeServer.mailer);
	ftpAccounts = $derived<FtpAccount[]>(this.activeServer.ftpAccounts);
	deployWebhooks = $derived<DeployWebhook[]>(this.activeServer.deployWebhooks);
	pendingSecurityOsUpdatesCount = $derived(
		this.activeServer.osUpdates.filter((u) => u.isSecurityCve).length
	);

	securityAudit = $derived.by(() => {
		const srv = this.activeServer;
		const sec = srv.security;
		const isPluginActive = (id: string) =>
			srv.plugins.some((p) => p.id === id && p.status === 'installed' && p.enabled);

		const checks: SecurityAuditCheck[] = [
			{
				id: 'ssh-password',
				category: 'os-ssh',
				standard: 'CIS 5.2.15',
				title: 'Disable SSH Password Authentication (Key-Only)',
				description:
					'Prevents automated credential stuffing & brute-force attacks by requiring Ed25519/RSA SSH keys.',
				severity: 'critical',
				passed: sec.sshPasswordAuthDisabled,
				fixLabel: 'Enforce SSH Keys Only',
				autoFixable: true
			},
			{
				id: 'ssh-root',
				category: 'os-ssh',
				standard: 'CIS 5.2.10',
				title: 'Disable Direct Root SSH Login',
				description:
					'Forces operators to authenticate as a non-root sudo user (PermitRootLogin no) for full auditability.',
				severity: 'high',
				passed: sec.sshRootLoginDisabled,
				fixLabel: 'Disable Root SSH',
				autoFixable: true
			},
			{
				id: 'ssh-port',
				category: 'os-ssh',
				standard: 'CIS 5.2 / Hardening',
				title: 'Change Default SSH Port (Avoid Port 22 Bot Scans)',
				description:
					sec.sshPort === 22
						? 'SSH is currently listening on default port 22. Moving to a high port (e.g. 2222) cuts automated bot brute-force noise by over 95%.'
						: `SSH is configured on non-default port ${sec.sshPort}, reducing automated port-22 scanner noise.`,
				severity: 'medium',
				passed: sec.sshPort !== 22,
				fixLabel: 'Change SSH Port',
				fixHref: '#ssh-port-hardening',
				autoFixable: false
			},
			{
				id: 'unattended-upgrades',
				category: 'os-ssh',
				standard: 'CIS 1.9',
				title: 'Automatic OS Security CVE Patches',
				description:
					'Enables unattended-upgrades for kernel, OpenSSL, and OpenSSH security advisories without breaking major app versions.',
				severity: 'high',
				passed: sec.unattendedSecurityUpdates,
				fixLabel: 'Enable Auto Patches',
				autoFixable: true
			},
			{
				id: 'kernel-sysctl',
				category: 'os-ssh',
				standard: 'CIS 3.2 / 3.3',
				title: 'Linux Kernel sysctl Network Hardening',
				description:
					'Enables TCP SYN cookies, reverse path filtering, ASLR, and disables ICMP redirects.',
				severity: 'medium',
				passed: sec.kernelSysctlHardened,
				fixLabel: 'Apply sysctl Profile',
				autoFixable: true
			},
			{
				id: 'panel-2fa',
				category: 'panel-auth',
				standard: 'OWASP ASVS 2.8',
				title: 'Enforce 2FA / Passkey for Panel Administrators',
				description:
					'Protects vPanel control plane logins with TOTP or WebAuthn hardware passkeys.',
				severity: 'critical',
				passed: sec.panelTwoFactorRequired,
				fixLabel: 'Enforce 2FA',
				autoFixable: true
			},
			{
				id: 'plugin-signature',
				category: 'panel-auth',
				standard: 'Supply Chain / TUF',
				title: 'Verify Ed25519 Plugin Signatures',
				description:
					'Blocks unsigned or tampered .vpkg plugin archives before extraction or execution.',
				severity: 'critical',
				passed: srv.settings.autoVerifySignatures,
				fixLabel: 'Require Signatures',
				autoFixable: true
			},
			{
				id: 'firewall-enabled',
				category: 'network',
				standard: 'CIS 3.5',
				title: 'Host Firewall Active (Default-Deny Inbound)',
				description:
					'Drops unsolicited inbound traffic via nftables/UFW and only exposes approved ports.',
				severity: 'critical',
				passed: srv.settings.firewallEnabled && srv.settings.defaultInboundPolicy === 'deny',
				fixLabel: 'Enable Firewall',
				fixHref: '/firewall',
				autoFixable: true
			},
			{
				id: 'fail2ban-shield',
				category: 'network',
				standard: 'CIS 4.2 / IPS',
				title: 'Fail2Ban Intrusion Shield Active',
				description:
					'Automatically bans brute-force IPs targeting SSH, Nginx, and Mail daemons at kernel firewall level.',
				severity: 'high',
				passed:
					isPluginActive('fail2ban-shield') && srv.fail2ban.jails.some((j) => j.enabled),
				fixLabel: isPluginActive('fail2ban-shield') ? 'Enable Jails' : 'Install Fail2Ban',
				fixHref: isPluginActive('fail2ban-shield') ? '/plugins/fail2ban-shield' : '/plugins',
				autoFixable: isPluginActive('fail2ban-shield')
			},
			{
				id: 'offsite-backup',
				category: 'backup',
				standard: '3-2-1 Anti-Ransomware',
				title: 'Encrypted Off-Site Backup Policy Configured',
				description:
					'Maintains client-side AES-256 encrypted snapshots on S3/R2 so compromised nodes can be restored cleanly.',
				severity: 'high',
				passed: isPluginActive('s3-backup') && srv.backup.policies.length > 0,
				fixLabel: isPluginActive('s3-backup') ? 'Add Policy' : 'Install S3 Backup',
				fixHref: isPluginActive('s3-backup') ? '/plugins/s3-backup' : '/plugins',
				autoFixable: false
			}
		];

		// Dynamic checks for each active plugin!
		if (isPluginActive('nginx-proxy')) {
			checks.push({
				id: 'plugin-nginx',
				category: 'plugins',
				standard: 'OWASP Web Hardening',
				title: 'Nginx TLS 1.3 / Hide Server Tokens & Site WAF',
				description:
					'Hides Nginx version banners (server_tokens off) and ensures sites have WAF enabled.',
				severity: 'medium',
				passed:
					srv.nginx.globalSecurity.serverTokensOff &&
					srv.nginx.sites.every((s) => s.security.wafEnabled),
				fixLabel: 'Harden Nginx',
				fixHref: '/plugins/nginx-proxy/security',
				autoFixable: true
			});

			const brokenTlsSites = srv.nginx.sites.filter(
				(s) =>
					s.ssl.enabled &&
					(s.ssl.tlsStatus === 'san-mismatch' ||
						s.ssl.tlsStatus === 'expired' ||
						s.ssl.tlsStatus === 'missing-cert')
			);
			if (brokenTlsSites.length > 0) {
				checks.push({
					id: 'plugin-nginx-tls',
					category: 'plugins',
					standard: 'RFC 6125 / X.509 TLS',
					title: 'All Active Nginx Sites Have Valid Matching TLS Certificates',
					description: `${brokenTlsSites.length} site(s) have TLS errors (${brokenTlsSites.map((s) => `${s.domain}: ${s.ssl.tlsStatus}`).join(', ')}). Inspect SSL Certificates to fix SAN mismatch or renew.`,
					severity: 'high',
					passed: false,
					fixLabel: 'Inspect TLS Errors',
					fixHref: '/plugins/nginx-proxy/ssl',
					autoFixable: false
				});
			}
		}

		if (isPluginActive('postgres-db')) {
			checks.push({
				id: 'plugin-postgres',
				category: 'plugins',
				standard: 'CIS PostgreSQL',
				title: 'PostgreSQL Localhost-Only & Enforce TLS',
				description:
					'Prevents port 5432 from being exposed to the public internet and requires SSL/SCRAM-SHA-256.',
				severity: 'critical',
				passed:
					srv.postgres.tuning.listenAddress === '127.0.0.1' && srv.postgres.tuning.sslRequired,
				fixLabel: 'Lock to 127.0.0.1 + TLS',
				fixHref: '/plugins/postgres-db/tuning',
				autoFixable: true
			});
		}

		if (isPluginActive('redis-cache')) {
			checks.push({
				id: 'plugin-redis',
				category: 'plugins',
				standard: 'Redis Security Guide',
				title: 'Redis Localhost Binding & Disable Legacy Default User',
				description:
					'Locks port 6379 to 127.0.0.1 and enforces Redis 7 per-app ACL credentials.',
				severity: 'critical',
				passed: srv.redis.bindLocalhostOnly && srv.redis.disableDefaultUser,
				fixLabel: 'Lock Redis & ACL',
				fixHref: '/plugins/redis-cache',
				autoFixable: true
			});
		}

		if (isPluginActive('docker-engine')) {
			checks.push({
				id: 'plugin-docker',
				category: 'plugins',
				standard: 'CIS Docker 5.4',
				title: 'Docker Block Privileged & No-New-Privileges',
				description:
					'Prevents container breakout attacks by blocking --privileged flags and privilege escalation.',
				severity: 'high',
				passed:
					srv.docker.security.blockPrivileged && srv.docker.security.noNewPrivilegesDefault,
				fixLabel: 'Harden Docker Daemon',
				fixHref: '/plugins/docker-engine/security',
				autoFixable: true
			});

			const vulnerableActiveImages = srv.docker.images.filter(
				(img) => img.inUse && img.scan && (img.scan.critical > 0 || img.scan.leakedSecrets > 0)
			);
			checks.push({
				id: 'plugin-docker-images',
				category: 'plugins',
				standard: 'Trivy Image CVE Audit',
				title: 'Zero Critical CVEs or Leaked Secrets in Active Docker Images',
				description:
					vulnerableActiveImages.length > 0
						? `${vulnerableActiveImages.length} running image(s) (${vulnerableActiveImages.map((i) => `${i.repository}:${i.tag}`).join(', ')}) contain Critical CVEs. Pull patched tags or inspect details.`
						: 'All active container images passed Trivy vulnerability and secret scans with 0 Critical CVEs.',
				severity: 'critical',
				passed: vulnerableActiveImages.length === 0,
				fixLabel: 'Inspect Images & Patch',
				fixHref: '/plugins/docker-engine/images',
				autoFixable: false
			});
		}

		if (isPluginActive('mail-suite')) {
			const allVerified =
				srv.mail.domains.length > 0 &&
				srv.mail.domains.every(
					(d) => d.dnsVerified.mx && d.dnsVerified.spf && d.dnsVerified.dkim && d.dnsVerified.dmarc
				);
			checks.push({
				id: 'plugin-mail',
				category: 'plugins',
				standard: 'RFC 7489 / DMARC',
				title: 'Mail Domains SPF/DKIM/DMARC & Rspamd Active',
				description:
					'Ensures outbound email cannot be spoofed and inbound spam is filtered by Rspamd.',
				severity: 'high',
				passed: allVerified && srv.mail.antiSpam.rspamdEnabled,
				fixLabel: 'Open Mail Server',
				fixHref: '/plugins/mail-suite',
				autoFixable: false
			});
		}

		if (isPluginActive('powerdns')) {
			const allSigned =
				srv.powerdns.zones.length > 0 && srv.powerdns.zones.every((z) => z.dnssecEnabled);
			checks.push({
				id: 'plugin-powerdns',
				category: 'plugins',
				standard: 'DNSSEC / RFC 4033',
				title: 'All Authoritative DNS Zones Signed with DNSSEC',
				description:
					'Cryptographically signs DNS records with ECDSA P-256 against cache poisoning.',
				severity: 'medium',
				passed: allSigned,
				fixLabel: 'Sign All Zones',
				fixHref: '/plugins/powerdns/dnssec',
				autoFixable: srv.powerdns.zones.length > 0
			});
		}

		if (isPluginActive('mariadb-db')) {
			checks.push({
				id: 'plugin-mariadb',
				category: 'plugins',
				standard: 'CIS MySQL / MariaDB',
				title: 'MariaDB Localhost-Only & Enforce TLS',
				description:
					'Locks port 3306 to 127.0.0.1 and enforces TLS encryption for all MariaDB client connections.',
				severity: 'critical',
				passed: srv.mariadb.bindLocalhostOnly && srv.mariadb.requireTls,
				fixLabel: 'Lock MariaDB to 127.0.0.1',
				fixHref: '/plugins/mariadb-db/tuning',
				autoFixable: true
			});
		}

		if (isPluginActive('php-wordpress')) {
			const allHardened = srv.phpWp.sites.every(
				(s) =>
					s.hardened.xmlRpcDisabled &&
					s.hardened.fileEditDisabled &&
					s.hardened.blockPhpInUploads
			);
			checks.push({
				id: 'plugin-wordpress',
				category: 'plugins',
				standard: 'WordPress Hardening Guide',
				title: 'WordPress Sites Hardened (XML-RPC & Uploads Execution Blocked)',
				description:
					'Disables XML-RPC brute-force vectors, blocks PHP execution inside /wp-content/uploads, and disables theme file editor.',
				severity: 'high',
				passed: allHardened,
				fixLabel: 'Harden All WP Sites',
				fixHref: '/plugins/php-wordpress',
				autoFixable: true
			});
		}

		const weight = (s: SecurityAuditCheck['severity']) =>
			s === 'critical' ? 15 : s === 'high' ? 10 : 5;
		const totalWeight = checks.reduce((sum, c) => sum + weight(c.severity), 0);
		const passedWeight = checks.reduce((sum, c) => sum + (c.passed ? weight(c.severity) : 0), 0);
		const score = totalWeight > 0 ? Math.round((passedWeight / totalWeight) * 100) : 100;
		const grade: 'A+' | 'A' | 'B' | 'C' | 'D' | 'F' =
			score >= 95
				? 'A+'
				: score >= 85
					? 'A'
					: score >= 75
						? 'B'
						: score >= 60
							? 'C'
							: score >= 45
								? 'D'
								: 'F';

		const failedCount = checks.filter((c) => !c.passed).length;
		const criticalCount = checks.filter((c) => !c.passed && c.severity === 'critical').length;
		const passedCount = checks.filter((c) => c.passed).length;

		return { checks, score, grade, failedCount, criticalCount, passedCount };
	});

	installedPlugins = $derived(
		this.plugins.filter(
			(p) => p.status === 'installed' || p.status === 'updating' || p.status === 'uninstalling'
		)
	);

	activePlugins = $derived(
		this.plugins.filter((p) => (p.status === 'installed' || p.status === 'updating') && p.enabled)
	);

	updatesAvailableCount = $derived(
		this.plugins.filter((p) => p.status === 'installed' && p.version !== p.latestVersion).length
	);

	totalPluginDiskMb = $derived(
		this.installedPlugins.reduce((sum, p) => sum + p.installedSizeMb, 0)
	);

	totalPluginMemoryMb = $derived(
		this.activePlugins.reduce((sum, p) => sum + p.memoryFootprintMb, 0)
	);

	totalFleetActivePlugins = $derived(
		this.servers.reduce(
			(acc, srv) =>
				acc + srv.plugins.filter((p) => p.status === 'installed' && p.enabled).length,
			0
		)
	);

	init() {
		if (this.initialized) return;
		this.initialized = true;

		const initial = loadState();
		this.servers = initial.servers;
		this.activeServerId = initial.activeServerId;

		this.startMetricsTicker();
		if (resolveLiveApiBase() !== null) {
			this.authChecking = true;
			this.sectionLoading = {
				...createSectionLoadingMap(false),
				summary: true,
				plugins: true
			};
		}
		void this.connectLiveDaemonIfAvailable();
	}

	private async connectLiveDaemonIfAvailable() {
		const base = resolveLiveApiBase();
		if (base === null) {
			this.authChecking = false;
			this.clearAllLoadingFlags();
			return;
		}

		try {
			const health = await probeLiveBackend(base);
			if (!health) {
				this.authChecking = false;
				this.clearAllLoadingFlags();
				return;
			}

			this.backendMode = 'live';
			this.liveBackendVersion = health.version;
			this.liveApiBase = base;

			const authMe = await fetchLiveAuthMe(base);
			if (authMe) {
				this.authRequired = authMe.authRequired;
				this.authenticated = authMe.authenticated;
				this.liveTotpEnabled = authMe.totpEnabled;
				if (authMe.user?.username) {
					this.currentAdminUser = authMe.user.username;
				}
				this.currentSessionId = authMe.user?.id ?? null;
			}

			this.authChecking = false;

			// If backend enforces authentication and user has no valid HttpOnly session cookie yet,
			// stop before requesting protected endpoints or opening WebSockets.
			if (this.authRequired && !this.authenticated) {
				this.clearAllLoadingFlags();
				return;
			}

			await this.hydrateLiveDaemon(base, health.version);
		} catch {
			this.authChecking = false;
			this.clearAllLoadingFlags();
		}
	}

	async refreshLiveDataAfterLogin(username: string) {
		this.authenticated = true;
		this.currentAdminUser = username;
		this.authChecking = false;
		if (this.liveApiBase !== null) {
			await this.hydrateLiveDaemon(this.liveApiBase, this.liveBackendVersion ?? '0.2.0');
		}
	}

	liveNodeId(serverId = this.activeServerId): string | undefined {
		const srv = this.servers.find((s) => s.id === serverId);
		if (!srv || srv.connectionMode === 'local') return undefined;
		return srv.id;
	}

	private mergeLivePlugins(
		basePlugins: PluginManifest[],
		livePlugins: LivePluginStatus[] | null
	): PluginManifest[] {
		const withCatalog = sanitizeTransientPlugins(basePlugins);
		if (!livePlugins || livePlugins.length === 0) return withCatalog;
		const map = new Map(livePlugins.map((p) => [p.id, p]));
		const seen = new Set<string>();
		const merged = withCatalog.map((p) => {
			seen.add(p.id);
			const lp = map.get(p.id);
			if (!lp) return p;
			return {
				...p,
				status: lp.status,
				enabled: lp.enabled,
				version: lp.version,
				latestVersion: lp.latestVersion,
				previousVersion: lp.previousVersion,
				installedAt: lp.installedAt,
				progress: lp.status === 'installed' ? 100 : 0,
				verified: lp.verified
			};
		});
		// Also surface any live plugin returned by the daemon that isn't in static mock-data yet
		for (const lp of livePlugins) {
			if (seen.has(lp.id)) continue;
			merged.push({
				id: lp.id,
				name: lp.name,
				shortName: lp.name.split(' ')[0] || lp.id,
				tagline: lp.description,
				description: lp.description,
				version: lp.version,
				latestVersion: lp.latestVersion,
				previousVersion: lp.previousVersion,
				author: lp.author,
				verified: lp.verified,
				category: (lp.category as PluginManifest['category']) || 'network',
				icon: 'activity',
				downloadSizeMb: lp.downloadSizeMb,
				installedSizeMb: lp.installedSizeMb,
				memoryFootprintMb: 18,
				status: lp.status,
				enabled: lp.enabled,
				progress: lp.status === 'installed' ? 100 : 0,
				installedAt: lp.installedAt,
				permissions: {
					filesystem: [],
					systemdUnits: [],
					networkPorts: [],
					osPackages: [],
					requireRootHelper: false
				},
				widget: {
					title: lp.name,
					primaryValue: lp.enabled ? 'Active' : 'Stopped',
					primaryLabel: 'Plugin sidecar',
					secondaryValue: `v${lp.version}`,
					secondaryLabel: lp.author,
					status: lp.enabled ? 'healthy' : 'idle'
				},
				workspace: {
					summaryStats: [],
					resourceTitle: lp.name,
					addLabel: 'Add',
					addPlaceholder: '',
					addFieldKey: 'name',
					columns: [],
					rows: [],
					quickConfig: []
				}
			});
		}
		return merged;
	}

	private isLiveReady(): boolean {
		return (
			this.backendMode === 'live' &&
			this.liveApiBase !== null &&
			(!this.authRequired || this.authenticated)
		);
	}

	private isCacheFresh(map: Map<string, number>, key: string): boolean {
		const ts = map.get(key);
		return ts !== undefined && Date.now() - ts < SECTION_CACHE_TTL_MS;
	}

	async ensureSection(
		section: FetchSectionKey,
		options: { serverId?: string; force?: boolean } = {}
	): Promise<void> {
		if (!this.isLiveReady() || this.liveApiBase === null) return;
		const serverId = options.serverId ?? this.activeServerId;
		const cacheKey = `${serverId}:${section}`;

		const existing = this.sectionInFlight.get(cacheKey);
		if (existing) return existing;

		if (!options.force && this.isCacheFresh(this.sectionFetchedAt, cacheKey)) {
			return;
		}

		const base = this.liveApiBase;
		const nodeId = this.liveNodeId(serverId);
		const version = this.liveBackendVersion ?? '0.5.2';
		const epoch = this.hydrationEpoch;
		const isFirstLoad = !this.sectionFetchedAt.has(cacheKey);

		if (isFirstLoad && serverId === this.activeServerId) {
			this.setSectionLoading(section, true, epoch);
		}

		const task = (async () => {
			try {
				switch (section) {
					case 'summary': {
						const [summary, metrics] = await Promise.all([
							fetchLiveSystemSummary(base, nodeId),
							nodeId ? fetchLiveSystemMetrics(base, nodeId) : Promise.resolve(null)
						]);
						if (epoch !== this.hydrationEpoch) return;
						if (summary || metrics) {
							this.updateServer(serverId, (srv) => ({
								...srv,
								...(summary
									? {
											name: nodeId ? srv.name : summary.region || 'Control Plane',
											status: 'online' as const,
											agentVersion: version,
											system: summary,
											settings: {
												...srv.settings,
												hostname: srv.settings.hostname || summary.hostname
											}
										}
									: {}),
								...(metrics ? { metrics } : {})
							}));
						}
						break;
					}
					case 'plugins': {
						const livePlugins = await fetchLivePlugins(base, nodeId);
						if (epoch !== this.hydrationEpoch) return;
						const current = this.servers.find((s) => s.id === serverId);
						if (current && livePlugins) {
							const merged = this.mergeLivePlugins(current.plugins, livePlugins);
							this.updateServer(serverId, (srv) => ({ ...srv, plugins: merged }));
						}
						break;
					}
					case 'services': {
						const liveServices = await fetchLiveServices(base, 40, nodeId);
						if (epoch !== this.hydrationEpoch) return;
						if (liveServices && liveServices.length > 0) {
							this.updateServer(serverId, (srv) => ({ ...srv, services: liveServices }));
						}
						break;
					}
					case 'firewall': {
						const liveFirewall = await fetchLiveFirewall(base, nodeId);
						if (epoch !== this.hydrationEpoch) return;
						if (liveFirewall) {
							this.updateServer(serverId, (srv) => ({
								...srv,
								firewallRules: liveFirewall.rules,
								settings: {
									...srv.settings,
									firewallEnabled: liveFirewall.active,
									firewallBackend: liveFirewall.backend,
									defaultInboundPolicy:
										liveFirewall.defaultInbound === 'allow' ? 'allow' : 'deny'
								}
							}));
						}
						break;
					}
					case 'cron': {
						const liveCron = await fetchLiveCronJobs(base, nodeId);
						if (epoch !== this.hydrationEpoch) return;
						if (liveCron) {
							this.updateServer(serverId, (srv) => ({ ...srv, cronJobs: liveCron }));
						}
						break;
					}
					case 'security': {
						const liveSecurity = await fetchLiveSecurityAudit(base, nodeId);
						if (epoch !== this.hydrationEpoch) return;
						if (liveSecurity) {
							this.updateServer(serverId, (srv) => ({ ...srv, security: liveSecurity }));
						}
						break;
					}
					case 'osUpdates': {
						const liveOsUpdates = await fetchLiveOsUpdates(base, nodeId);
						if (epoch !== this.hydrationEpoch) return;
						if (liveOsUpdates) {
							this.updateServer(serverId, (srv) => ({ ...srv, osUpdates: liveOsUpdates }));
						}
						break;
					}
					case 'audit': {
						const auditLogs = await fetchLiveAuditLogs(base, 100);
						if (epoch !== this.hydrationEpoch) return;
						if (auditLogs && auditLogs.length > 0) {
							this.updateServer(serverId, (srv) => ({ ...srv, auditLogs }));
						}
						break;
					}
					case 'users': {
						const [liveSessions, liveUsers, liveApiTokens, liveSshKeys, liveSftpAccounts] =
							await Promise.all([
								nodeId ? Promise.resolve(null) : fetchLiveAuthSessions(base),
								nodeId ? Promise.resolve(null) : fetchLiveUsers(base),
								nodeId ? Promise.resolve(null) : fetchLiveApiTokens(base),
								fetchLiveSshKeys(base, nodeId),
								fetchLiveSftpAccounts(base, nodeId)
							]);
						if (epoch !== this.hydrationEpoch) return;
						const mappedSessions: PanelSession[] | null = liveSessions
							? liveSessions.map((s) => ({
									id: s.id,
									username: s.username,
									ip: 'Verified Session',
									location: s.role,
									device: `vPanel (${s.method})`,
									createdAt: s.createdAt,
									lastActive: s.lastActive,
									current: s.id === this.currentSessionId
								}))
							: null;
						this.updateServer(serverId, (srv) => ({
							...srv,
							...(mappedSessions ? { sessions: mappedSessions } : {}),
							...(liveUsers ? { users: liveUsers } : {}),
							...(liveApiTokens ? { apiTokens: liveApiTokens } : {}),
							...(liveSshKeys ? { sshKeys: liveSshKeys } : {}),
							...(liveSftpAccounts ? { ftpAccounts: liveSftpAccounts } : {})
						}));
						break;
					}
					case 'settings': {
						const liveSettings = await fetchLiveSettings(base, nodeId);
						if (epoch !== this.hydrationEpoch) return;
						if (liveSettings) {
							this.updateServer(serverId, (srv) => ({
								...srv,
								settings: {
									...srv.settings,
									...liveSettings,
									hostname: liveSettings.hostname || srv.system.hostname
								}
							}));
						}
						break;
					}
					case 'alerts': {
						const [liveAlerts, liveMailer] = await Promise.all([
							fetchLiveAlertChannels(base),
							fetchLiveSystemMailer(base)
						]);
						if (epoch !== this.hydrationEpoch) return;
						this.updateServer(serverId, (srv) => ({
							...srv,
							...(liveAlerts ? { alertChannels: liveAlerts } : {}),
							...(liveMailer ? { mailer: liveMailer } : {})
						}));
						break;
					}
					case 'webhooks': {
						const liveWebhooks = await fetchLiveDeployWebhooks(base);
						if (epoch !== this.hydrationEpoch) return;
						if (liveWebhooks) {
							this.updateServer(serverId, (srv) => ({ ...srv, deployWebhooks: liveWebhooks }));
						}
						break;
					}
					case 'hosting': {
						const liveHostingState = await fetchLiveAdminHostingState(base);
						if (epoch !== this.hydrationEpoch) return;
						if (liveHostingState) {
							this.updateServer(serverId, (srv) => ({
								...srv,
								hosting: {
									...srv.hosting,
									packages: liveHostingState.packages,
									tenants: liveHostingState.tenants
								}
							}));
						}
						break;
					}
					case 'fleet': {
						const fleetNodes = await fetchLiveFleetNodes(base);
						if (epoch !== this.hydrationEpoch) return;
						const nodes = fleetNodes ?? [];
						const localId = 'srv-jkt-01';
						const localCurrent =
							this.servers.find((s) => s.id === localId) ??
							this.servers[0] ??
							createInitialPersistedState().servers[0];
						const skeletonRemotes = nodes.map((fn) => {
							const prev = this.servers.find((s) => s.id === fn.id);
							if (prev) {
								return {
									...prev,
									name: fn.name,
									status: fn.status === 'online' ? ('online' as const) : ('offline' as const),
									agentVersion: fn.version ?? version
								};
							}
							const baseRemote = createBlankServerNode({
								id: fn.id,
								name: fn.name,
								hostname: fn.hostname ?? fn.id,
								ipv4: fn.endpoint.replace(/^https?:\/\//, ''),
								region: fn.region,
								os: 'Linux (Headless Agent)',
								connectionMode:
									fn.connectionMode === 'ssh-tunnel' ? 'ssh-tunnel' : 'mtls-agent'
							});
							return {
								...baseRemote,
								status: fn.status === 'online' ? ('online' as const) : ('offline' as const),
								agentVersion: fn.version ?? version
							};
						});
						this.servers = [localCurrent, ...skeletonRemotes];

						// Hydrate each remote node's card metrics asynchronously without blocking
						for (const fn of nodes) {
							void Promise.all([
								fetchLiveSystemSummary(base, fn.id),
								fetchLiveSystemMetrics(base, fn.id),
								fetchLivePlugins(base, fn.id)
							])
								.then(([rSum, rMet, rPlug]) => {
									if (epoch !== this.hydrationEpoch) return;
									this.updateServer(fn.id, (srv) => ({
										...srv,
										...(rSum ? { system: rSum } : {}),
										...(rMet ? { metrics: rMet } : {}),
										plugins: this.mergeLivePlugins(srv.plugins, rPlug)
									}));
								})
								.catch(() => {});
						}
						break;
					}
				}
				if (epoch === this.hydrationEpoch) {
					this.sectionFetchedAt.set(cacheKey, Date.now());
				}
			} catch {
				// Keep existing/fallback state on transient fetch error
			} finally {
				this.sectionInFlight.delete(cacheKey);
				if (serverId === this.activeServerId) {
					this.setSectionLoading(section, false, epoch);
				}
			}
		})();

		this.sectionInFlight.set(cacheKey, task);
		return task;
	}

	async ensurePluginData(
		pluginId: string,
		options: { serverId?: string; force?: boolean } = {}
	): Promise<void> {
		if (!this.isLiveReady() || this.liveApiBase === null) return;
		if (!LIVE_SIDECAR_PLUGIN_IDS.has(pluginId)) return;

		const serverId = options.serverId ?? this.activeServerId;
		// Ensure plugin registry has been loaded at least once so we know if this sidecar is active
		if (!this.sectionFetchedAt.has(`${serverId}:plugins`)) {
			await this.ensureSection('plugins', { serverId });
		}

		const srv = this.servers.find((s) => s.id === serverId);
		const isActive = srv?.plugins.some(
			(p) => p.id === pluginId && p.status === 'installed' && p.enabled
		);
		if (!isActive) {
			if (serverId === this.activeServerId) {
				this.setPluginLoading(pluginId, false, this.hydrationEpoch);
			}
			return;
		}

		const cacheKey = `${serverId}:${pluginId}`;
		const existing = this.pluginInFlight.get(cacheKey);
		if (existing) return existing;

		if (!options.force && this.isCacheFresh(this.pluginFetchedAt, cacheKey)) {
			return;
		}

		const base = this.liveApiBase;
		const nodeId = this.liveNodeId(serverId);
		const epoch = this.hydrationEpoch;
		const isFirstLoad = !this.pluginFetchedAt.has(cacheKey);

		if (isFirstLoad && serverId === this.activeServerId) {
			this.setPluginLoading(pluginId, true, epoch);
		}

		const task = (async () => {
			try {
				switch (pluginId) {
					case 'nginx-proxy': {
						const data = await fetchLiveNginxState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, nginx: data }));
						}
						break;
					}
					case 'docker-engine': {
						const data = await fetchLiveDockerState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, docker: data }));
						}
						break;
					}
					case 'postgres-db': {
						const data = await fetchLivePostgresState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, postgres: data }));
						}
						break;
					}
					case 's3-backup': {
						const data = await fetchLiveBackupState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, backup: data }));
						}
						break;
					}
					case 'mail-suite': {
						const data = await fetchLiveMailState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, mail: data }));
						}
						break;
					}
					case 'powerdns': {
						const data = await fetchLiveDnsState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, powerdns: data }));
						}
						break;
					}
					case 'redis-cache': {
						const data = await fetchLiveRedisState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, redis: data }));
						}
						break;
					}
					case 'fail2ban-shield': {
						const data = await fetchLiveFail2BanState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, fail2ban: data }));
						}
						break;
					}
					case 'mariadb-db': {
						const data = await fetchLiveMariaDbState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, mariadb: data }));
						}
						break;
					}
					case 'php-wordpress': {
						const data = await fetchLivePhpWpState(base, nodeId);
						if (data && epoch === this.hydrationEpoch) {
							this.updateServer(serverId, (s) => ({ ...s, phpWp: data }));
						}
						break;
					}
				}
				if (epoch === this.hydrationEpoch) {
					this.pluginFetchedAt.set(cacheKey, Date.now());
				}
			} catch {
				// Keep fallback state if sidecar is restarting
			} finally {
				this.pluginInFlight.delete(cacheKey);
				if (serverId === this.activeServerId) {
					this.setPluginLoading(pluginId, false, epoch);
				}
			}
		})();

		this.pluginInFlight.set(cacheKey, task);
		return task;
	}

	async ensureRouteData(
		pathname: string,
		options: { serverId?: string; force?: boolean } = {}
	): Promise<void> {
		this.currentRoutePath = pathname;
		if (!this.isLiveReady()) return;

		const serverId = options.serverId ?? this.activeServerId;
		const req = resolveRouteRequirements(pathname);

		const tasks: Promise<void>[] = [];
		for (const section of req.sections) {
			tasks.push(this.ensureSection(section, { serverId, force: options.force }));
		}

		if (req.pluginId) {
			void this.ensurePluginData(req.pluginId, { serverId, force: options.force });
		}

		if (req.includeAllActivePlugins) {
			void this.ensureSection('plugins', { serverId, force: options.force }).then(() => {
				const srv = this.servers.find((s) => s.id === serverId);
				if (!srv) return;
				for (const p of srv.plugins) {
					if (p.status === 'installed' && p.enabled && LIVE_SIDECAR_PLUGIN_IDS.has(p.id)) {
						void this.ensurePluginData(p.id, { serverId, force: options.force });
					}
				}
			});
		}

		// Wait only for the fast summary task if requested, never stall on slow sections/sidecars
		if (tasks.length > 0) {
			await tasks[0];
		}
	}

	private async hydrateLiveDaemon(base: string, version: string) {
		this.hydrationEpoch++;
		const localId = 'srv-jkt-01';
		this.clearAllLoadingFlags();

		// Ensure local Control Plane node exists immediately so progressive updates patch in-place
		const template =
			this.servers.find((s) => s.id === localId) ??
			this.servers[0] ??
			createInitialPersistedState().servers[0];
		if (!this.servers.some((s) => s.id === localId)) {
			this.servers = [
				{
					...template,
					id: localId,
					connectionMode: 'local',
					agentVersion: version
				},
				...this.servers
			];
		}
		if (!this.servers.some((s) => s.id === this.activeServerId)) {
			this.activeServerId = localId;
		}

		// Connect real-time metrics WebSocket immediately without waiting for HTTP fetches
		this.liveWs?.close();
		this.liveWs = connectLiveMetricsWs(
			base,
			(liveMetrics) => {
				this.patchServerMetrics(localId, liveMetrics);
			},
			() => {
				this.liveWs = null;
			}
		);

		// Route-Aware Lazy Hydration: fetch ONLY what the active route actually displays!
		await this.ensureRouteData(this.currentRoutePath, {
			serverId: this.activeServerId,
			force: true
		});
	}

	async refreshLiveServer(serverId: string) {
		if (!this.isLiveReady()) return;
		await this.ensureRouteData(this.currentRoutePath, { serverId, force: true });
	}

	private persist() {
		if (typeof window === 'undefined') return;
		try {
			const payload: PersistedPanelState = {
				activeServerId: this.activeServerId,
				servers: this.servers
			};
			localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
		} catch {
			// Ignore quota errors
		}
	}

	private patchServerMetrics(serverId: string, metrics: LiveMetrics) {
		const target = this.servers.find((s) => s.id === serverId);
		if (target) {
			target.metrics = metrics;
		}
	}

	private updateServer(
		serverId: string,
		updater: (srv: ServerNodeState) => ServerNodeState
	) {
		this.servers = this.servers.map((s) => (s.id === serverId ? updater(s) : s));
	}

	private updateActive(updater: (srv: ServerNodeState) => ServerNodeState) {
		this.updateServer(this.activeServerId, updater);
	}

	private logActivity(
		serverId: string,
		category: ActivityEvent['category'],
		message: string,
		tone: ActivityEvent['tone'] = 'info',
		actor = 'supardi'
	) {
		const entry: ActivityEvent = {
			id: `act-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
			timestamp: nowHHMM(),
			actor,
			category,
			message,
			tone
		};
		const auditEntry: AuditLogEntry = {
			id: `aud-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
			timestamp: `${nowFull()}:00`,
			actor,
			sourceIp: '114.122.41.18',
			category,
			action: message,
			target: this.servers.find((s) => s.id === serverId)?.system.hostname ?? serverId,
			status: tone === 'danger' ? 'denied' : tone === 'warn' ? 'warn' : 'ok'
		};
		this.updateServer(serverId, (s) => ({
			...s,
			activities: [entry, ...s.activities].slice(0, 20),
			auditLogs: [auditEntry, ...s.auditLogs].slice(0, 100)
		}));
		if (this.backendMode === 'live' && this.liveApiBase !== null && this.authenticated) {
			void appendLiveAuditLog(this.liveApiBase, {
				category,
				action: message,
				target: auditEntry.target,
				status: auditEntry.status
			});
		}
	}

	private startMetricsTicker() {
		if (this.metricTimer || typeof window === 'undefined') return;
		this.metricTimer = setInterval(() => {
			// In Live Rust Daemon mode, never inject synthetic jitter; poll active remote agent instead
			if (this.backendMode === 'live' && this.liveApiBase !== null) {
				const remoteNodeId = this.liveNodeId(this.activeServerId);
				if (remoteNodeId) {
					const targetServerId = this.activeServerId;
					void fetchLiveSystemMetrics(this.liveApiBase, remoteNodeId).then((m) => {
						if (m) {
							this.patchServerMetrics(targetServerId, m);
						}
					});
				}
				return;
			}
			const time = nowHHMM();
			for (const srv of this.servers) {
				if (srv.status === 'offline') continue;
				const pluginDiskGb =
					srv.plugins
						.filter((p) => p.status === 'installed')
						.reduce((sum, p) => sum + p.installedSizeMb, 0) / 1024;
				const nextCpu = Math.round(
					clamp(srv.metrics.cpuPercent + (Math.random() * 8 - 4), 5, 86)
				);
				const ramUsedGb = Number(
					clamp(
						srv.metrics.ramUsedGb + (Math.random() * 0.2 - 0.1),
						0.5,
						srv.system.totalMemoryGb - 0.4
					).toFixed(2)
				);
				const nextRam = Math.round((ramUsedGb / srv.system.totalMemoryGb) * 100);
				const nextNetIn = Number(
					clamp(srv.metrics.netInMbps + (Math.random() * 6 - 3), 1.2, 120).toFixed(1)
				);
				const nextNetOut = Number(
					clamp(srv.metrics.netOutMbps + (Math.random() * 8 - 4), 2.0, 180).toFixed(1)
				);
				const diskUsedGb = Number((srv.system.usedDiskGb + pluginDiskGb).toFixed(2));
				const point = {
					time,
					cpu: nextCpu,
					ram: nextRam,
					netInMbps: nextNetIn,
					netOutMbps: nextNetOut
				};
				srv.system.uptimeSeconds += 2;
				srv.metrics = {
					cpuPercent: nextCpu,
					ramPercent: nextRam,
					ramUsedGb,
					diskPercent: Number(((diskUsedGb / srv.system.totalDiskGb) * 100).toFixed(1)),
					diskUsedGb,
					netInMbps: nextNetIn,
					netOutMbps: nextNetOut,
					loadAvg: [
						Number(clamp(nextCpu / 45, 0.08, 4.2).toFixed(2)),
						Number(clamp(nextCpu / 52, 0.1, 3.6).toFixed(2)),
						Number(clamp(nextCpu / 60, 0.12, 3.1).toFixed(2))
					],
					history: [...srv.metrics.history.slice(-15), point]
				};
			}
		}, 2500);
	}

	// ==================== MULTI-SERVER FLEET ====================

	selectServer(id: string) {
		const target = this.servers.find((s) => s.id === id);
		if (!target || target.id === this.activeServerId) return;
		this.activeServerId = target.id;
		this.persist();

		// Progressive lazy route-aware fetch in live mode; brief mock transition otherwise
		if (this.switchTimer) clearTimeout(this.switchTimer);
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void this.ensureRouteData(this.currentRoutePath, { serverId: target.id });
		} else {
			this.isLoadingNode = true;
			this.switchTimer = setTimeout(() => {
				this.isLoadingNode = false;
				this.switchTimer = null;
			}, 220);
		}

		toastStore.push(`Switched to ${target.name}`, {
			description: `${target.system.hostname} (${target.system.region})`,
			tone: 'info'
		});
	}

	addServer(input: {
		name: string;
		hostname: string;
		ipv4: string;
		region: string;
		os: string;
		connectionMode: ServerConnectionMode;
		endpoint?: string;
		bearerToken?: string;
	}) {
		const id = `srv-${Date.now().toString(36)}`;
		const node = createBlankServerNode({
			id,
			name: input.name.trim(),
			hostname: input.hostname.trim(),
			ipv4: input.ipv4.trim(),
			region: input.region.trim() || 'Custom Region',
			os: input.os.trim() || 'Ubuntu 24.04.2 LTS',
			connectionMode: input.connectionMode
		});

		if (this.backendMode === 'live' && this.liveApiBase !== null && input.endpoint?.trim()) {
			const base = this.liveApiBase;
			const ep = input.endpoint.trim();
			void registerLiveFleetNode(base, {
				name: input.name.trim(),
				endpoint: ep,
				bearerToken: input.bearerToken?.trim() || undefined,
				region: input.region.trim() || 'Remote Node',
				connectionMode: input.connectionMode
			}).then(async (registered) => {
				if (!registered) {
					toastStore.push('Failed to register remote agent', {
						description: `Could not register ${ep} on vpaneld.`,
						tone: 'danger'
					});
					return;
				}
				await this.ensureSection('fleet', { force: true });
				this.activeServerId = registered.id;
				toastStore.push(`Connected ${registered.name}`, {
					description: `${registered.endpoint} (${registered.status}) saved to SQLite.`,
					tone: registered.status === 'online' ? 'ok' : 'warn'
				});
			});
			return node;
		}

		this.servers = [...this.servers, node];
		this.activeServerId = node.id;
		this.persist();
		toastStore.push(`Connected ${node.name}`, {
			description: `${node.system.hostname} added to fleet with 0 plugins.`,
			tone: 'ok'
		});
		return node;
	}

	removeServer(id: string) {
		const target = this.servers.find((s) => s.id === id);
		if (!target || target.connectionMode === 'local' || this.servers.length <= 1) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void removeLiveFleetNode(this.liveApiBase, id);
		}
		this.servers = this.servers.filter((s) => s.id !== id);
		if (this.activeServerId === id) {
			this.activeServerId = this.servers[0].id;
		}
		this.persist();
		toastStore.push(`Removed ${target.name}`, {
			description: `${target.system.hostname} disconnected from fleet.`,
			tone: 'warn'
		});
	}

	// ==================== PLUGIN LIFECYCLE (PER ACTIVE SERVER) ====================

	getPlugin(id: string): PluginManifest | undefined {
		return this.plugins.find((p) => p.id === id);
	}

	async installPlugin(id: string) {
		const serverId = this.activeServerId;
		const target = this.servers
			.find((s) => s.id === serverId)
			?.plugins.find((p) => p.id === id);
		if (!target || target.status !== 'available') return;

		const stages: Array<{
			status: PluginManifest['status'];
			progress: number;
			text: string;
			delay: number;
		}> = [
			{
				status: 'downloading',
				progress: 18,
				text: `Downloading package (${target.downloadSizeMb} MB)...`,
				delay: 320
			},
			{ status: 'downloading', progress: 52, text: 'Fetching bundle & dependencies...', delay: 420 },
			{
				status: 'downloading',
				progress: 78,
				text: 'Verifying Ed25519 signature & SHA-256...',
				delay: 380
			},
			{
				status: 'installing',
				progress: 92,
				text: 'Registering systemd unit & UI workspace...',
				delay: 420
			}
		];

		let installedVersion = target.latestVersion;
		let verifiedNote = 'Now available in the Sidebar & Dashboard widgets.';

		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const nodeId = this.liveNodeId(serverId);
			this.patchPlugin(serverId, id, {
				status: 'downloading',
				progress: 45,
				statusText: 'Verifying Ed25519 signature & SHA-256 on vpaneld...'
			});
			const liveRes = await installLivePlugin(this.liveApiBase, id, undefined, nodeId);
			if (!liveRes || !liveRes.ok) {
				this.patchPlugin(serverId, id, {
					status: 'available',
					progress: 0,
					statusText: undefined
				});
				toastStore.push(`Failed to install ${target.name}`, {
					description: liveRes?.message ?? 'vpaneld plugin installation rejected',
					tone: 'danger'
				});
				return;
			}
			installedVersion = liveRes.version ?? target.version;
			verifiedNote = `Ed25519 + SHA-256 (${liveRes.sha256Short ?? 'verified'}) extracted atomically.`;
		} else {
			for (const step of stages) {
				this.patchPlugin(serverId, id, {
					status: step.status,
					progress: step.progress,
					statusText: step.text
				});
				await new Promise((r) => setTimeout(r, step.delay));
			}
		}

		this.patchPlugin(serverId, id, {
			status: 'installed',
			enabled: true,
			progress: 100,
			version: installedVersion,
			installedAt: nowFull(),
			statusText: undefined
		});

		this.syncPluginSideEffects(serverId, target);
		if (id === 'nginx-proxy' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveNginx = await fetchLiveNginxState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveNginx) {
				this.updateServer(serverId, (srv) => ({ ...srv, nginx: liveNginx }));
			}
		}
		if (id === 'docker-engine' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveDocker = await fetchLiveDockerState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveDocker) {
				this.updateServer(serverId, (srv) => ({ ...srv, docker: liveDocker }));
			}
		}
		if (id === 'postgres-db' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const livePg = await fetchLivePostgresState(this.liveApiBase, this.liveNodeId(serverId));
			if (livePg) {
				this.updateServer(serverId, (srv) => ({ ...srv, postgres: livePg }));
			}
		}
		if (id === 's3-backup' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveBk = await fetchLiveBackupState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveBk) {
				this.updateServer(serverId, (srv) => ({ ...srv, backup: liveBk }));
			}
		}
		if (id === 'mail-suite' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveMail = await fetchLiveMailState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveMail) {
				this.updateServer(serverId, (srv) => ({ ...srv, mail: liveMail }));
			}
		}
		if (id === 'powerdns' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveDns = await fetchLiveDnsState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveDns) {
				this.updateServer(serverId, (srv) => ({ ...srv, powerdns: liveDns }));
			}
		}
		if (id === 'redis-cache' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveRedis = await fetchLiveRedisState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveRedis) {
				this.updateServer(serverId, (srv) => ({ ...srv, redis: liveRedis }));
			}
		}
		if (id === 'fail2ban-shield' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveF2b = await fetchLiveFail2BanState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveF2b) {
				this.updateServer(serverId, (srv) => ({ ...srv, fail2ban: liveF2b }));
			}
		}
		if (id === 'mariadb-db' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveMdb = await fetchLiveMariaDbState(this.liveApiBase, this.liveNodeId(serverId));
			if (liveMdb) {
				this.updateServer(serverId, (srv) => ({ ...srv, mariadb: liveMdb }));
			}
		}
		if (id === 'php-wordpress' && this.backendMode === 'live' && this.liveApiBase !== null) {
			const livePhp = await fetchLivePhpWpState(this.liveApiBase, this.liveNodeId(serverId));
			if (livePhp) {
				this.updateServer(serverId, (srv) => ({ ...srv, phpWp: livePhp }));
			}
		}
		this.logActivity(
			serverId,
			'plugin',
			`Plugin ${target.name} v${installedVersion} installed and enabled`,
			'ok'
		);
		this.persist();
		toastStore.push(`${target.name} installed`, {
			description: verifiedNote,
			tone: 'ok'
		});
	}

	async updatePlugin(id: string) {
		const serverId = this.activeServerId;
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed' || target.version === target.latestVersion) return;

		const prevVersion = target.version;
		const nextVersion = target.latestVersion;
		const release = target.pendingUpdate;

		const stages = [
			{
				progress: 18,
				text: `Downloading v${nextVersion} (.vpkg: bin + ui)...`,
				delay: 240
			},
			{
				progress: 38,
				text: `Verifying Ed25519 signature & SHA-256 (${release?.sha256Short ?? 'verified'})...`,
				delay: 240
			},
			{
				progress: 58,
				text: `Snapshotting config & extracting releases/v${nextVersion}...`,
				delay: 220
			},
			{
				progress: 80,
				text: `Atomic symlink switch & IPC socket healthcheck...`,
				delay: 240
			},
			{
				progress: 94,
				text: `Hot-swapping UI ES module (assets/${nextVersion}/entry.js)...`,
				delay: 180
			}
		];

		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const nodeId = this.liveNodeId(serverId);
			this.patchPlugin(serverId, id, {
				status: 'updating',
				progress: 55,
				statusText: `Verifying Ed25519 signature & atomic symlink switch to v${nextVersion}...`
			});
			const liveRes = await updateLivePlugin(this.liveApiBase, id, true, nodeId);
			if (!liveRes || !liveRes.ok) {
				this.patchPlugin(serverId, id, {
					status: 'installed',
					progress: 100,
					statusText: undefined
				});
				toastStore.push(`Update failed for ${target.name}`, {
					description: liveRes?.message ?? 'vpaneld rejected plugin update',
					tone: 'danger'
				});
				return;
			}
		} else {
			for (const step of stages) {
				this.patchPlugin(serverId, id, {
					status: 'updating',
					progress: step.progress,
					statusText: step.text
				});
				await new Promise((r) => setTimeout(r, step.delay));
			}
		}

		// Merge any newly approved permissions into the plugin manifest
		const added = release?.addedPermissions;
		const mergedPermissions = added
			? {
					...target.permissions,
					filesystem: Array.from(
						new Set([...target.permissions.filesystem, ...(added.filesystem ?? [])])
					),
					systemdUnits: Array.from(
						new Set([...target.permissions.systemdUnits, ...(added.systemdUnits ?? [])])
					),
					networkPorts: Array.from(
						new Set([...target.permissions.networkPorts, ...(added.networkPorts ?? [])])
					)
				}
			: target.permissions;

		this.patchPlugin(serverId, id, {
			status: 'installed',
			version: nextVersion,
			previousVersion: prevVersion,
			uiBundleKb: release?.uiBundleKb ?? target.uiBundleKb,
			permissions: mergedPermissions,
			progress: 100,
			statusText: undefined
		});
		this.logActivity(
			serverId,
			'plugin',
			`Atomic update: ${target.name} v${prevVersion} → v${nextVersion} (bin + ui, IPC healthy)`,
			'ok'
		);
		this.persist();
		toastStore.push(`${target.name} updated to v${nextVersion}`, {
			description: `Backend & UI hot-swapped. Rollback to v${prevVersion} available.`,
			tone: 'ok'
		});
	}

	async rollbackPlugin(id: string) {
		const serverId = this.activeServerId;
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed' || !target.previousVersion) return;

		const rolledBackFrom = target.version;
		const restoreVersion = target.previousVersion;

		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const nodeId = this.liveNodeId(serverId);
			this.patchPlugin(serverId, id, {
				status: 'updating',
				progress: 60,
				statusText: `Atomically reverting current symlink → releases/${restoreVersion}...`
			});
			const liveRes = await rollbackLivePlugin(this.liveApiBase, id, nodeId);
			if (!liveRes || !liveRes.ok) {
				this.patchPlugin(serverId, id, {
					status: 'installed',
					progress: 100,
					statusText: undefined
				});
				toastStore.push(`Rollback failed for ${target.shortName}`, {
					description: liveRes?.message ?? 'vpaneld could not rollback plugin',
					tone: 'danger'
				});
				return;
			}
		} else {
			this.patchPlugin(serverId, id, {
				status: 'updating',
				progress: 45,
				statusText: `Switching current symlink → releases/v${restoreVersion}...`
			});
			await new Promise((r) => setTimeout(r, 320));

			this.patchPlugin(serverId, id, {
				status: 'updating',
				progress: 85,
				statusText: `Restoring snapshot & verifying IPC healthcheck...`
			});
			await new Promise((r) => setTimeout(r, 260));
		}

		this.patchPlugin(serverId, id, {
			status: 'installed',
			version: restoreVersion,
			previousVersion: undefined,
			progress: 100,
			statusText: undefined
		});
		this.logActivity(
			serverId,
			'plugin',
			`Rolled back ${target.name}: v${rolledBackFrom} → v${restoreVersion}`,
			'warn'
		);
		this.persist();
		toastStore.push(`${target.shortName} rolled back to v${restoreVersion}`, {
			description: `Restored previous release & UI bundle cleanly.`,
			tone: 'warn'
		});
	}

	togglePluginEnabled(id: string) {
		const serverId = this.activeServerId;
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed') return;

		const nextEnabled = !target.enabled;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void toggleLivePlugin(this.liveApiBase, id, nextEnabled, this.liveNodeId(serverId));
		}
		this.patchPlugin(serverId, id, { enabled: nextEnabled });

		this.updateServer(serverId, (srv) => ({
			...srv,
			services: srv.services.map((svc) =>
				svc.managedByPlugin === id
					? {
							...svc,
							status: nextEnabled ? 'active' : 'inactive',
							enabledAtBoot: nextEnabled,
							memoryMb: nextEnabled ? Math.max(12, Math.round(target.memoryFootprintMb / 2)) : 0,
							pid: nextEnabled ? 2000 + Math.floor(Math.random() * 4000) : null,
							uptime: nextEnabled ? 'just now' : '-'
						}
					: svc
			)
		}));

		this.logActivity(
			serverId,
			'plugin',
			`Plugin ${target.name} ${nextEnabled ? 'enabled' : 'disabled'}`,
			nextEnabled ? 'ok' : 'warn'
		);
		this.persist();
		toastStore.push(`${target.shortName} ${nextEnabled ? 'enabled' : 'disabled'}`, {
			tone: nextEnabled ? 'ok' : 'warn'
		});
	}

	async restartPlugin(id: string) {
		const serverId = this.activeServerId;
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed' || !target.enabled) return;

		this.restartingPluginId = id;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			await restartLivePlugin(this.liveApiBase, id, this.liveNodeId(serverId));
		} else {
			await new Promise((r) => setTimeout(r, 420));
		}

		this.updateServer(serverId, (srv) => ({
			...srv,
			services: srv.services.map((svc) =>
				svc.managedByPlugin === id
					? {
							...svc,
							status: 'active',
							pid: 2000 + Math.floor(Math.random() * 5000),
							uptime: 'just now',
							logs: [
								...svc.logs,
								`${nowFull()} ${srv.system.hostname} systemd[1]: Restarted ${svc.name} via vPanel plugin action.`
							]
						}
					: svc
			)
		}));

		this.restartingPluginId = null;
		this.logActivity(
			serverId,
			'plugin',
			`Restarted ${target.name} (${target.permissions.systemdUnits.join(', ')})`,
			'ok'
		);
		this.persist();
		toastStore.push(`${target.shortName} restarted`, {
			description: `Reloaded ${target.permissions.systemdUnits.join(', ')}.`,
			tone: 'ok'
		});
	}

	async uninstallPlugin(id: string) {
		const serverId = this.activeServerId;
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed') return;

		this.patchPlugin(serverId, id, {
			status: 'uninstalling',
			progress: 50,
			statusText: 'Stopping services & removing package files...'
		});
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveRes = await uninstallLivePlugin(this.liveApiBase, id, this.liveNodeId(serverId));
			if (!liveRes || !liveRes.ok) {
				this.patchPlugin(serverId, id, {
					status: 'installed',
					progress: 100,
					statusText: undefined
				});
				toastStore.push(`Uninstall failed for ${target.name}`, {
					description: liveRes?.message ?? 'vpaneld could not remove plugin',
					tone: 'danger'
				});
				return;
			}
		} else {
			await new Promise((r) => setTimeout(r, 520));
		}

		this.patchPlugin(serverId, id, {
			status: 'available',
			enabled: false,
			progress: 0,
			installedAt: undefined,
			statusText: undefined
		});

		this.updateServer(serverId, (srv) => ({
			...srv,
			services: srv.services.filter((s) => s.managedByPlugin !== id),
			firewallRules: srv.firewallRules.filter((r) => r.managedByPlugin !== id)
		}));

		this.logActivity(
			serverId,
			'plugin',
			`Plugin ${target.name} uninstalled (${target.installedSizeMb} MB reclaimed)`,
			'warn'
		);
		this.persist();
		toastStore.push(`${target.name} uninstalled`, {
			description: `${target.installedSizeMb} MB disk space reclaimed.`,
			tone: 'info'
		});
	}

	addPluginResourceRow(pluginId: string, input: string | Record<string, string>) {
		const plugin = this.getPlugin(pluginId);
		if (!plugin) return;

		const rawValues =
			typeof input === 'string' ? { [plugin.workspace.addFieldKey]: input } : input;
		const primaryValue = (rawValues[plugin.workspace.addFieldKey] ?? '').trim();
		if (!primaryValue) return;

		const values: Record<string, string> = {};
		for (const col of plugin.workspace.columns) {
			const provided = rawValues[col.key]?.trim();
			if (provided) {
				values[col.key] = provided;
			} else if (col.key === plugin.workspace.addFieldKey) {
				values[col.key] = primaryValue;
			} else if (col.key === 'domain') {
				values[col.key] = primaryValue.includes('@') ? primaryValue.split('@')[1] : primaryValue;
			} else if (col.key === 'quota' || col.key === 'size') {
				values[col.key] = '0 MB / 5 GB';
			} else if (col.key === 'ssl' || col.key === 'dkim' || col.key === 'dnssec') {
				values[col.key] = 'Auto Provisioned';
			} else if (col.key === 'upstream') {
				values[col.key] = '127.0.0.1:8000';
			} else if (col.key === 'schedule') {
				values[col.key] = '0 3 * * *';
			} else if (col.key === 'owner') {
				values[col.key] = 'app_user';
			} else if (col.key === 'encoding') {
				values[col.key] = 'UTF8';
			} else if (col.key === 'image') {
				values[col.key] = `ghcr.io/vpanel/${primaryValue}:latest`;
			} else if (col.key === 'ports') {
				values[col.key] = 'internal';
			} else {
				values[col.key] = 'Active';
			}
		}

		const nextRow = {
			id: `res-${Date.now()}`,
			status: 'active' as const,
			values
		};

		this.patchPlugin(this.activeServerId, pluginId, {
			workspace: {
				...plugin.workspace,
				rows: [nextRow, ...plugin.workspace.rows]
			}
		});
		this.persist();
		toastStore.push(`Added item in ${plugin.shortName}`, {
			description: primaryValue,
			tone: 'ok'
		});
	}

	removePluginResourceRow(pluginId: string, rowId: string) {
		const plugin = this.getPlugin(pluginId);
		if (!plugin) return;
		this.patchPlugin(this.activeServerId, pluginId, {
			workspace: {
				...plugin.workspace,
				rows: plugin.workspace.rows.filter((r) => r.id !== rowId)
			}
		});
		this.persist();
		toastStore.push('Item removed', { tone: 'info' });
	}

	// ==================== MAIL SERVER (INDEPENDENT FROM NGINX) ====================

	private syncLiveMail(serverId: string) {
		if (this.backendMode !== 'live' || this.liveApiBase === null) return;
		const base = this.liveApiBase;
		const nodeId = this.liveNodeId(serverId);
		void fetchLiveMailState(base, nodeId).then((fresh) => {
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, mail: fresh }));
			}
		});
	}

	addMailDomain(input: {
		domain: string;
		defaultQuotaGb: number;
		maxMailboxes: number;
		catchAll: boolean;
	}) {
		const clean = input.domain.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/\/.*$/, '');
		if (!clean) return;
		if (this.mail.domains.some((d) => d.domain === clean)) {
			toastStore.push('Mail domain already exists', { description: clean, tone: 'warn' });
			return;
		}
		const rand = btoa(`${clean}-${Date.now()}`).replace(/=/g, '').slice(0, 32);
		const next: MailDomain = {
			id: `md-${Date.now()}`,
			domain: clean,
			defaultQuotaGb: Math.max(1, Number(input.defaultQuotaGb) || 5),
			maxMailboxes: Math.max(1, Number(input.maxMailboxes) || 25),
			rateLimitPerHour: 150,
			catchAll: input.catchAll,
			dkimSelector: 'vp2026',
			dkimBits: 2048,
			dkimPublicKey: `v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8A${rand}...QIDAQAB`,
			dnsVerified: { mx: false, spf: false, dkim: false, dmarc: false },
			status: 'pending-dns',
			createdAt: nowFull().slice(0, 10)
		};
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, domains: [next, ...srv.mail.domains] }
		}));
		this.logActivity(this.activeServerId, 'plugin', `Added mail domain ${clean} (DKIM key generated)`, 'ok');
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(targetServerId);
			void createLiveMailDomain(
				base,
				{
					domain: clean,
					defaultQuotaGb: next.defaultQuotaGb,
					maxMailboxes: next.maxMailboxes,
					catchAll: next.catchAll
				},
				nodeId
			).then((res) => {
				if (!res.ok) {
					toastStore.push('Mail domain creation rejected', {
						description: res.message,
						tone: 'danger'
					});
				} else {
					toastStore.push(`Mail domain ${clean} added`, {
						description: res.message,
						tone: 'ok'
					});
				}
				this.syncLiveMail(targetServerId);
			});
			return next;
		}
		toastStore.push(`Mail domain ${clean} added`, {
			description: 'Configure MX, SPF, and DKIM records to start receiving email.',
			tone: 'ok'
		});
		return next;
	}

	verifyMailDomainDns(domainId: string) {
		const target = this.mail.domains.find((d) => d.id === domainId);
		if (!target) return;
		const targetServerId = this.activeServerId;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(targetServerId);
			void verifyLiveMailDomainDns(base, domainId, nodeId).then((res) => {
				toastStore.push(
					res.allVerified ? `DNS verified for ${target.domain}` : `DNS check completed (${target.domain})`,
					{ description: res.message, tone: res.allVerified ? 'ok' : 'warn' }
				);
				this.syncLiveMail(targetServerId);
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			mail: {
				...srv.mail,
				domains: srv.mail.domains.map((d) =>
					d.id === domainId
						? {
								...d,
								status: 'active',
								dnsVerified: { mx: true, spf: true, dkim: true, dmarc: true }
							}
						: d
				)
			}
		}));
		this.persist();
		toastStore.push(`DNS verified for ${target.domain}`, {
			description: 'MX, SPF, DKIM, and DMARC checks passed.',
			tone: 'ok'
		});
	}

	removeMailDomain(domainId: string) {
		const target = this.mail.domains.find((d) => d.id === domainId);
		if (!target) return;
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: {
				...srv.mail,
				domains: srv.mail.domains.filter((d) => d.id !== domainId),
				mailboxes: srv.mail.mailboxes.filter((m) => m.domain !== target.domain),
				aliases: srv.mail.aliases.filter((a) => a.domain !== target.domain)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveMailDomain(this.liveApiBase, domainId, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push(`Removed mail domain ${target.domain}`, {
						description: res.message,
						tone: res.ok ? 'warn' : 'danger'
					});
					this.syncLiveMail(targetServerId);
				}
			);
			return;
		}
		toastStore.push(`Removed mail domain ${target.domain}`, { tone: 'warn' });
	}

	addMailMailbox(input: { localPart: string; domain: string; quotaGb: number; password?: string }) {
		const local = input.localPart.trim().toLowerCase().replace(/@.*$/, '');
		const domain = input.domain.trim().toLowerCase();
		if (!local || !domain) return;
		const address = `${local}@${domain}`;
		if (this.mail.mailboxes.some((m) => m.address === address)) {
			toastStore.push('Mailbox already exists', { description: address, tone: 'warn' });
			return;
		}
		const targetServerId = this.activeServerId;
		const next: MailMailbox = {
			id: `mb-${Date.now()}`,
			localPart: local,
			domain,
			address,
			usedMb: 0,
			quotaGb: Math.max(1, Number(input.quotaGb) || 5),
			status: 'active',
			createdAt: nowFull().slice(0, 10)
		};
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, mailboxes: [next, ...srv.mail.mailboxes] }
		}));
		this.logActivity(this.activeServerId, 'plugin', `Created mailbox ${address} (${next.quotaGb} GB)`, 'ok');
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			return createLiveMailMailbox(
				this.liveApiBase,
				{
					localPart: local,
					domain,
					quotaGb: next.quotaGb,
					password: input.password?.trim() || undefined
				},
				this.liveNodeId(targetServerId)
			).then((res) => {
				toastStore.push(res.ok ? `Mailbox ${address} created (Zero-Access)` : 'Mailbox creation failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				this.syncLiveMail(targetServerId);
				return {
					ok: res.ok,
					address,
					generatedPassword: res.generatedPassword,
					recoveryKey: res.recoveryKey,
					message: res.message
				};
			});
		}
		toastStore.push(`Mailbox ${address} created`, { tone: 'ok' });
		const mockRecovery = `VPMAIL-${Math.random().toString(36).slice(2, 6).toUpperCase()}-${Math.random().toString(36).slice(2, 6).toUpperCase()}-${Math.random().toString(36).slice(2, 6).toUpperCase()}-${Math.random().toString(36).slice(2, 6).toUpperCase()}`;
		return Promise.resolve({
			ok: true,
			address,
			generatedPassword: input.password?.trim() ? null : 'MockPass#2026!Mail',
			recoveryKey: mockRecovery,
			message: `Created Zero-Access mailbox ${address}`
		});
	}

	toggleMailMailboxStatus(id: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: {
				...srv.mail,
				mailboxes: srv.mail.mailboxes.map((m) =>
					m.id === id ? { ...m, status: m.status === 'active' ? 'suspended' : 'active' } : m
				)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void toggleLiveMailMailbox(this.liveApiBase, id, this.liveNodeId(targetServerId)).then(() =>
				this.syncLiveMail(targetServerId)
			);
		}
	}

	removeMailMailbox(id: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, mailboxes: srv.mail.mailboxes.filter((m) => m.id !== id) }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveMailMailbox(this.liveApiBase, id, this.liveNodeId(targetServerId)).then(() =>
				this.syncLiveMail(targetServerId)
			);
		}
		toastStore.push('Mailbox deleted', { tone: 'info' });
	}

	addMailAlias(input: { localPart: string; domain: string; destination: string }) {
		const local = input.localPart.trim().toLowerCase().replace(/@.*$/, '');
		const domain = input.domain.trim().toLowerCase();
		const dest = input.destination.trim().toLowerCase();
		if (!local || !domain || !dest) return;
		const targetServerId = this.activeServerId;
		const source = `${local}@${domain}`;
		const next: MailAlias = {
			id: `al-${Date.now()}`,
			source,
			destination: dest,
			domain,
			enabled: true
		};
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, aliases: [next, ...srv.mail.aliases] }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void createLiveMailAlias(
				this.liveApiBase,
				{ localPart: local, domain, destination: dest },
				this.liveNodeId(targetServerId)
			).then(() => this.syncLiveMail(targetServerId));
		}
		toastStore.push(`Alias ${source} → ${dest} added`, { tone: 'ok' });
	}

	removeMailAlias(id: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, aliases: srv.mail.aliases.filter((a) => a.id !== id) }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveMailAlias(this.liveApiBase, id, this.liveNodeId(targetServerId)).then(() =>
				this.syncLiveMail(targetServerId)
			);
		}
		toastStore.push('Alias removed', { tone: 'info' });
	}

	updateMailDomainPolicy(
		domainId: string,
		patch: Partial<Pick<MailDomain, 'defaultQuotaGb' | 'maxMailboxes' | 'rateLimitPerHour' | 'catchAll'>>
	) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: {
				...srv.mail,
				domains: srv.mail.domains.map((d) => (d.id === domainId ? { ...d, ...patch } : d))
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveMailDomainPolicy(
				this.liveApiBase,
				domainId,
				patch,
				this.liveNodeId(targetServerId)
			).then(() => this.syncLiveMail(targetServerId));
		}
		toastStore.push('Domain policy saved', { tone: 'ok' });
	}

	rotateMailDomainDkim(domainId: string, bits: 2048 | 4096 = 2048) {
		const target = this.mail.domains.find((d) => d.id === domainId);
		if (!target) return;
		const targetServerId = this.activeServerId;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void rotateLiveMailDomainDkim(
				this.liveApiBase,
				domainId,
				bits,
				this.liveNodeId(targetServerId)
			).then((res) => {
				toastStore.push(res.ok ? `DKIM key rotated (${bits}-bit)` : 'DKIM rotation failed', {
					description: res.message,
					tone: res.ok ? 'warn' : 'danger'
				});
				this.syncLiveMail(targetServerId);
			});
			return;
		}
		const rand = btoa(`${target.domain}-${Date.now()}`).replace(/=/g, '').slice(0, 32);
		const selector = `vp${new Date().getFullYear()}${String(Math.floor(Math.random() * 90) + 10)}`;
		this.updateActive((srv) => ({
			...srv,
			mail: {
				...srv.mail,
				domains: srv.mail.domains.map((d) =>
					d.id === domainId
						? {
								...d,
								dkimBits: bits,
								dkimSelector: selector,
								dkimPublicKey: `v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8A${rand}...QIDAQAB`,
								dnsVerified: { ...d.dnsVerified, dkim: false }
							}
						: d
				)
			}
		}));
		this.persist();
		toastStore.push(`DKIM key rotated (${bits}-bit)`, {
			description: `Update DNS TXT record for ${selector}._domainkey.${target.domain}`,
			tone: 'warn'
		});
	}

	flushMailQueue() {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: {
				...srv.mail,
				queue: [],
				logs: [
					{
						id: `ml-${Date.now()}`,
						timestamp: `${nowHHMM()}:00`,
						service: 'postfix' as const,
						level: 'info' as const,
						message: 'Postfix queue flushed — all deferred messages delivered or cleared.'
					},
					...srv.mail.logs
				].slice(0, 30)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void flushLiveMailQueue(this.liveApiBase, this.liveNodeId(targetServerId)).then(() =>
				this.syncLiveMail(targetServerId)
			);
		}
		toastStore.push('Mail queue flushed', { tone: 'ok' });
	}

	deleteMailQueueItem(id: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, queue: srv.mail.queue.filter((q) => q.id !== id) }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveMailQueueItem(this.liveApiBase, id, this.liveNodeId(targetServerId)).then(() =>
				this.syncLiveMail(targetServerId)
			);
		}
		toastStore.push(`Removed queue item ${id}`, { tone: 'info' });
	}

	updateMailAntiSpam(patch: Partial<MailAntiSpamConfig>) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, antiSpam: { ...srv.mail.antiSpam, ...patch } }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveMailAntiSpam(this.liveApiBase, patch, this.liveNodeId(targetServerId)).then(
				() => this.syncLiveMail(targetServerId)
			);
		}
		toastStore.push('Anti-spam policy updated', { tone: 'ok' });
	}

	updateMailSmtp(patch: Partial<MailSmtpConfig>) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			mail: { ...srv.mail, smtp: { ...srv.mail.smtp, ...patch } }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveMailSmtp(this.liveApiBase, patch, this.liveNodeId(targetServerId)).then(() =>
				this.syncLiveMail(targetServerId)
			);
		}
		toastStore.push('SMTP & security settings saved', { tone: 'ok' });
	}

	// ==================== NGINX & AUTO-SSL ====================

	addNginxSite(input: {
		domain: string;
		type: NginxSite['type'];
		upstream: string;
		autoSsl: boolean;
		wafEnabled: boolean;
	}) {
		const clean = input.domain.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/\/.*$/, '');
		if (!clean) return;
		if (this.nginx.sites.some((s) => s.domain === clean)) {
			toastStore.push('Site domain already exists', { description: clean, tone: 'warn' });
			return;
		}
		const site: NginxSite = {
			id: `nx-${Date.now()}`,
			domain: clean,
			type: input.type,
			upstream: input.upstream.trim() || (input.type === 'static' ? `/var/www/${clean}` : '127.0.0.1:3000'),
			ssl: {
				enabled: input.autoSsl,
				provider: input.autoSsl ? 'letsencrypt' : 'none',
				expiresDays: input.autoSsl ? 90 : 0,
				forceHttps: input.autoSsl,
				hsts: input.autoSsl,
				http3: input.autoSsl
			},
			security: {
				wafEnabled: input.wafEnabled,
				rateLimitRps: this.nginx.globalSecurity.defaultRateLimitRps,
				securityHeaders: true,
				blockBadBots: true
			},
			status: 'active',
			traffic24h: '0 B',
			customDirectives: ''
		};
		this.updateActive((srv) => ({
			...srv,
			nginx: { ...srv.nginx, sites: [site, ...srv.nginx.sites] }
		}));
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void createLiveNginxSite(
				base,
				{
					domain: clean,
					type: input.type,
					upstream: input.upstream.trim(),
					autoSsl: input.autoSsl,
					wafEnabled: input.wafEnabled
				},
				nodeId
			).then(async (res) => {
				if (!res.ok) {
					this.updateActive((srv) => ({
						...srv,
						nginx: { ...srv.nginx, sites: srv.nginx.sites.filter((s) => s.id !== site.id) }
					}));
					toastStore.push(`Nginx deploy failed for ${clean}`, {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const refreshed = await fetchLiveNginxState(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, nginx: refreshed }));
				}
				toastStore.push(`Live Nginx deployed ${clean}`, {
					description: 'nginx -t verified & reloaded via Unix socket sidecar.',
					tone: 'ok'
				});
			});
			this.logActivity(this.activeServerId, 'plugin', `Nginx site ${clean} deployed (${input.type})`, 'ok');
			return site;
		}
		this.logActivity(this.activeServerId, 'plugin', `Nginx site ${clean} deployed (${input.type})`, 'ok');
		this.persist();
		toastStore.push(`Site ${clean} added`, {
			description: input.autoSsl ? "Let's Encrypt TLS certificate issued." : 'HTTP site ready.',
			tone: 'ok'
		});
		return site;
	}

	updateNginxSite(siteId: string, patch: Partial<NginxSite>) {
		this.updateActive((srv) => ({
			...srv,
			nginx: {
				...srv.nginx,
				sites: srv.nginx.sites.map((s) => (s.id === siteId ? { ...s, ...patch } : s))
			}
		}));
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void updateLiveNginxSite(base, siteId, patch, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Nginx config rejected', { description: res.message, tone: 'danger' });
					return;
				}
				const refreshed = await fetchLiveNginxState(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, nginx: refreshed }));
				}
				toastStore.push('Live Nginx config reloaded', { tone: 'ok' });
			});
			return;
		}
		this.persist();
		toastStore.push('Site configuration saved & reloaded', { tone: 'ok' });
	}

	removeNginxSite(siteId: string) {
		const target = this.nginx.sites.find((s) => s.id === siteId);
		if (!target) return;
		this.updateActive((srv) => ({
			...srv,
			nginx: { ...srv.nginx, sites: srv.nginx.sites.filter((s) => s.id !== siteId) }
		}));
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void deleteLiveNginxSite(base, target.id, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Nginx remove failed', { description: res.message, tone: 'danger' });
					return;
				}
				const refreshed = await fetchLiveNginxState(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, nginx: refreshed }));
				}
				toastStore.push(`Removed live site ${target.domain}`, {
					description: res.message,
					tone: 'warn'
				});
			});
			return;
		}
		this.persist();
		toastStore.push(`Removed site ${target.domain}`, { tone: 'warn' });
	}

	async renewNginxSsl(siteId?: string, force = true) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const targetSite = siteId
				? this.activeServer.nginx.sites.find((s) => s.id === siteId)
				: undefined;
			const res = await renewDueLiveNginxAcmeCerts(
				this.liveApiBase,
				{ domain: targetSite?.domain, force },
				this.liveNodeId(serverId)
			);
			if (res.state) {
				this.updateServer(serverId, (srv) => ({ ...srv, nginx: res.state! }));
			}
			toastStore.push(res.ok ? 'ACME SSL renewal finished' : 'ACME SSL renewal warning', {
				description: res.message,
				tone: res.ok ? 'ok' : 'warn'
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			nginx: {
				...srv.nginx,
				sites: srv.nginx.sites.map((s) =>
					(!siteId || s.id === siteId) && s.ssl.enabled
						? { ...s, ssl: { ...s.ssl, expiresDays: 90 } }
						: s
				)
			}
		}));
		this.persist();
		toastStore.push(siteId ? 'TLS certificate renewed (90 days)' : 'All TLS certificates renewed', {
			tone: 'ok'
		});
	}

	async verifyNginxTls() {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const fresh = await verifyLiveNginxTls(this.liveApiBase, this.liveNodeId(serverId));
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, nginx: fresh }));
				const bad = fresh.sites.filter(
					(s) =>
						s.ssl.enabled &&
						(s.ssl.tlsStatus === 'san-mismatch' ||
							s.ssl.tlsStatus === 'expired' ||
							s.ssl.tlsStatus === 'missing-cert')
				);
				if (bad.length > 0) {
					toastStore.push(`TLS audit found ${bad.length} certificate error(s)`, {
						description: bad.map((s) => `${s.domain} (${s.ssl.tlsStatus})`).join(', '),
						tone: 'danger'
					});
				} else {
					toastStore.push('All TLS certificates verified (X.509 & RFC 6125 SAN OK)', {
						tone: 'ok'
					});
				}
				return;
			}
		}
		toastStore.push('TLS certificates checked', { tone: 'ok' });
	}

	updateNginxGlobalSecurity(patch: Partial<NginxGlobalSecurity>) {
		const nextSec: NginxGlobalSecurity = { ...this.nginx.globalSecurity, ...patch };
		this.updateActive((srv) => ({
			...srv,
			nginx: {
				...srv.nginx,
				globalSecurity: nextSec
			}
		}));
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveNginxGlobalSecurity(this.liveApiBase, nextSec, this.liveNodeId());
		}
		this.persist();
		toastStore.push('Nginx global security & performance updated', { tone: 'ok' });
	}

	// ==================== POSTGRESQL STUDIO ====================

	addPgDatabase(input: { name: string; owner: string; encoding: string; extensions: string[] }) {
		const clean = input.name.trim().toLowerCase().replace(/[^a-z0-9_]/g, '_');
		if (!clean) return;
		if (this.postgres.databases.some((d) => d.name === clean)) {
			toastStore.push('Database already exists', { description: clean, tone: 'warn' });
			return;
		}
		const db: PgDatabase = {
			id: `pgd-${clean}`,
			name: clean,
			owner: input.owner || 'postgres',
			encoding: input.encoding || 'UTF8',
			sizeMb: 8,
			connections: 0,
			extensions: input.extensions,
			lastBackup: 'Never'
		};
		this.updateActive((srv) => ({
			...srv,
			postgres: { ...srv.postgres, databases: [db, ...srv.postgres.databases] }
		}));
		this.logActivity(this.activeServerId, 'plugin', `PostgreSQL database "${clean}" created`, 'ok');
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void createLivePgDatabase(
				base,
				{
					name: clean,
					owner: db.owner,
					encoding: db.encoding,
					extensions: input.extensions
				},
				nodeId
			).then(async (res) => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
				toastStore.push(
					res.ok ? `PostgreSQL database "${clean}" created` : `Failed to create database "${clean}"`,
					{ description: res.ok ? undefined : res.message, tone: res.ok ? 'ok' : 'danger' }
				);
			});
			return db;
		}
		toastStore.push(`Database ${clean} created`, { tone: 'ok' });
		return db;
	}

	togglePgExtension(dbId: string, ext: string) {
		const targetDb = this.postgres.databases.find((d) => d.id === dbId);
		const nextEnabled = targetDb ? !targetDb.extensions.includes(ext) : true;
		this.updateActive((srv) => ({
			...srv,
			postgres: {
				...srv.postgres,
				databases: srv.postgres.databases.map((d) => {
					if (d.id !== dbId) return d;
					const exists = d.extensions.includes(ext);
					return {
						...d,
						extensions: exists ? d.extensions.filter((x) => x !== ext) : [...d.extensions, ext]
					};
				})
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null && targetDb) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void toggleLivePgExtension(base, targetDb.name, ext, nextEnabled, nodeId).then(async (res) => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
				toastStore.push(res.ok ? `Extension ${ext} updated` : `Extension ${ext} failed`, {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
			});
			return;
		}
		toastStore.push(`Extension ${ext} updated`, { tone: 'ok' });
	}

	createPgBackup(dbName: string, format: 'custom' | 'sql.gz' = 'custom') {
		const db = this.postgres.databases.find((d) => d.name === dbName);
		if (!db) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			toastStore.push(`Running pg_dump for ${dbName}...`, { tone: 'info' });
			void createLivePgBackup(base, dbName, format, nodeId).then(async (res) => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
				if (res.ok) {
					toastStore.push(`pg_dump created for ${dbName}`, {
						description: `${res.snapshot.filename} (${res.snapshot.sizeMb} MB)`,
						tone: 'ok'
					});
				} else {
					toastStore.push(`Backup failed for ${dbName}`, {
						description: res.message,
						tone: 'danger'
					});
				}
			});
			return;
		}
		const snap: PgBackupSnapshot = {
			id: `pgb-${Date.now()}`,
			database: db.name,
			filename: `${db.name}_${nowFull().replace(/[- :]/g, '').slice(0, 12)}.${format === 'custom' ? 'dump' : 'sql.gz'}`,
			sizeMb: Math.max(2, Math.round(db.sizeMb * 0.24)),
			format,
			createdAt: `Today, ${nowHHMM()}`
		};
		this.updateActive((srv) => ({
			...srv,
			postgres: {
				...srv.postgres,
				backups: [snap, ...srv.postgres.backups],
				databases: srv.postgres.databases.map((d) =>
					d.name === dbName ? { ...d, lastBackup: 'Just now' } : d
				)
			}
		}));
		this.persist();
		toastStore.push(`Backup created for ${dbName}`, { description: snap.filename, tone: 'ok' });
	}

	removePgDatabase(dbId: string) {
		const target = this.postgres.databases.find((d) => d.id === dbId);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void dropLivePgDatabase(base, target.name, nodeId).then(async (res) => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
				toastStore.push(res.ok ? `Dropped database ${target.name}` : `Drop blocked`, {
					description: res.message,
					tone: res.ok ? 'warn' : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			postgres: {
				...srv.postgres,
				databases: srv.postgres.databases.filter((d) => d.id !== dbId)
			}
		}));
		this.persist();
		toastStore.push(`Dropped database ${target.name}`, { tone: 'warn' });
	}

	addPgRole(input: {
		name: string;
		password?: string;
		createDb: boolean;
		superuser: boolean;
		connectionLimit: number;
	}) {
		const clean = input.name.trim().toLowerCase().replace(/[^a-z0-9_]/g, '_');
		if (!clean) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void createLivePgRole(
				base,
				{
					name: clean,
					password: input.password,
					createDb: input.createDb,
					superuser: input.superuser,
					connectionLimit: Number(input.connectionLimit) || 30
				},
				nodeId
			).then(async (res) => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
				toastStore.push(
					res.ok ? `Role ${clean} created (SCRAM-SHA-256)` : `Failed creating role ${clean}`,
					{ description: res.ok ? undefined : res.message, tone: res.ok ? 'ok' : 'danger' }
				);
			});
			return;
		}
		const role: PgRole = {
			id: `pgr-${Date.now()}`,
			name: clean,
			canLogin: true,
			superuser: input.superuser,
			createDb: input.createDb,
			connectionLimit: Number(input.connectionLimit) || 30,
			authMethod: 'scram-sha-256'
		};
		this.updateActive((srv) => ({
			...srv,
			postgres: { ...srv.postgres, roles: [...srv.postgres.roles, role] }
		}));
		this.persist();
		toastStore.push(`Role ${clean} created (SCRAM-SHA-256)`, { tone: 'ok' });
	}

	removePgRole(roleId: string) {
		const target = this.postgres.roles.find((r) => r.id === roleId);
		if (this.backendMode === 'live' && this.liveApiBase !== null && target) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void dropLivePgRole(base, target.name, nodeId).then(async (res) => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
				toastStore.push(res.ok ? `PostgreSQL role ${target.name} dropped` : 'Drop role blocked', {
					description: res.message,
					tone: res.ok ? 'info' : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			postgres: { ...srv.postgres, roles: srv.postgres.roles.filter((r) => r.id !== roleId) }
		}));
		this.persist();
		toastStore.push('PostgreSQL role dropped', { tone: 'info' });
	}

	addPgHbaRule(rule: Omit<PgHbaRule, 'id'>) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void addLivePgHbaRule(base, rule, nodeId).then(async (created) => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
				toastStore.push(created ? 'pg_hba.conf rule persisted' : 'Failed saving pg_hba rule', {
					tone: created ? 'ok' : 'danger'
				});
			});
			return;
		}
		const next: PgHbaRule = { ...rule, id: `hba-${Date.now()}` };
		this.updateActive((srv) => ({
			...srv,
			postgres: { ...srv.postgres, hbaRules: [...srv.postgres.hbaRules, next] }
		}));
		this.persist();
		toastStore.push('pg_hba.conf rule applied', { tone: 'ok' });
	}

	removePgHbaRule(id: string) {
		this.updateActive((srv) => ({
			...srv,
			postgres: { ...srv.postgres, hbaRules: srv.postgres.hbaRules.filter((r) => r.id !== id) }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void deleteLivePgHbaRule(base, id, nodeId).then(async () => {
				const fresh = await fetchLivePostgresState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, postgres: fresh }));
				}
			});
		}
		toastStore.push('pg_hba.conf rule removed', { tone: 'info' });
	}

	updatePgTuning(patch: Partial<PgTuningConfig>) {
		this.updateActive((srv) => ({
			...srv,
			postgres: { ...srv.postgres, tuning: { ...srv.postgres.tuning, ...patch } }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void updateLivePgTuning(base, patch, nodeId).then(async (saved) => {
				if (saved) {
					this.updateServer(serverId, (srv) => ({
						...srv,
						postgres: { ...srv.postgres, tuning: saved }
					}));
					toastStore.push('PostgreSQL tuning written & reloaded', { tone: 'ok' });
				} else {
					toastStore.push('Failed persisting PostgreSQL tuning', { tone: 'danger' });
				}
			});
			return;
		}
		toastStore.push('PostgreSQL tuning applied', { tone: 'ok' });
	}

	// ==================== DOCKER & COMPOSE ====================

	addDockerContainer(input: {
		name: string;
		image: string;
		ports: string;
		memoryLimitMb: number;
		restartPolicy: DockerContainer['restartPolicy'];
		readOnlyRootFs: boolean;
		nonRootUser: boolean;
	}) {
		const clean = input.name.trim().toLowerCase().replace(/[^a-z0-9-_]/g, '-');
		if (!clean || !input.image.trim()) return;
		const next: DockerContainer = {
			id: `cnt-${Date.now()}`,
			name: clean,
			image: input.image.trim(),
			status: 'running',
			ports: input.ports.trim() || 'internal',
			cpuPercent: 0.4,
			memoryMb: 38,
			memoryLimitMb: Math.max(64, Number(input.memoryLimitMb) || 256),
			restartPolicy: input.restartPolicy,
			readOnlyRootFs: input.readOnlyRootFs,
			nonRootUser: input.nonRootUser,
			envVars: [{ key: 'TZ', value: 'Asia/Jakarta' }],
			logs: [`${nowFull()} INFO container ${clean} started from ${input.image.trim()}`]
		};
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void createLiveDockerContainer(base, { ...input, name: clean }, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push(`Docker deploy failed for ${clean}`, {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const refreshed = await fetchLiveDockerState(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, docker: refreshed }));
				}
				toastStore.push(`Live container ${clean} deployed`, {
					description: res.message,
					tone: 'ok'
				});
			});
			this.logActivity(this.activeServerId, 'plugin', `Deployed Docker container "${clean}"`, 'ok');
			return next;
		}
		this.updateActive((srv) => ({
			...srv,
			docker: { ...srv.docker, containers: [next, ...srv.docker.containers] }
		}));
		this.logActivity(this.activeServerId, 'plugin', `Deployed Docker container "${clean}"`, 'ok');
		this.persist();
		toastStore.push(`Container ${clean} deployed`, { tone: 'ok' });
		return next;
	}

	controlDockerContainer(id: string, action: 'start' | 'stop' | 'restart' | 'remove') {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void controlLiveDockerContainer(base, id, action, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push(`Docker ${action} blocked`, {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const refreshed = await fetchLiveDockerState(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, docker: refreshed }));
				}
				toastStore.push(res.message, { tone: action === 'stop' || action === 'remove' ? 'warn' : 'ok' });
			});
			return;
		}
		if (action === 'remove') {
			this.updateActive((srv) => ({
				...srv,
				docker: { ...srv.docker, containers: srv.docker.containers.filter((c) => c.id !== id) }
			}));
			this.persist();
			toastStore.push('Container removed', { tone: 'warn' });
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			docker: {
				...srv.docker,
				containers: srv.docker.containers.map((c) =>
					c.id === id
						? {
								...c,
								status: action === 'stop' ? 'exited' : 'running',
								cpuPercent: action === 'stop' ? 0 : 1.1,
								memoryMb: action === 'stop' ? 0 : Math.max(42, c.memoryMb),
								logs: [...c.logs, `${nowFull()} INFO container ${action}ed via vPanel`]
							}
						: c
				)
			}
		}));
		this.persist();
		toastStore.push(`Container ${action}ed`, { tone: action === 'stop' ? 'warn' : 'ok' });
	}

	updateDockerContainer(id: string, patch: Partial<DockerContainer>) {
		this.updateActive((srv) => ({
			...srv,
			docker: {
				...srv.docker,
				containers: srv.docker.containers.map((c) => (c.id === id ? { ...c, ...patch } : c))
			}
		}));
		this.persist();
		toastStore.push('Container policy updated', { tone: 'ok' });
	}

	deployDockerStack(input: { name: string; composeYaml: string }) {
		const clean = input.name.trim().toLowerCase().replace(/[^a-z0-9-_]/g, '-');
		if (!clean || !input.composeYaml.trim()) return;
		const stack: DockerStack = {
			id: `stk-${Date.now()}`,
			name: clean,
			status: 'running',
			servicesCount: Math.max(1, (input.composeYaml.match(/image:/g) ?? []).length),
			updatedAt: nowFull(),
			composeYaml: input.composeYaml
		};
		this.updateActive((srv) => ({
			...srv,
			docker: { ...srv.docker, stacks: [stack, ...srv.docker.stacks] }
		}));
		this.logActivity(this.activeServerId, 'plugin', `Deployed Compose stack "${clean}"`, 'ok');
		this.persist();
		toastStore.push(`Stack ${clean} deployed`, { tone: 'ok' });
	}

	removeDockerStack(id: string) {
		this.updateActive((srv) => ({
			...srv,
			docker: { ...srv.docker, stacks: srv.docker.stacks.filter((s) => s.id !== id) }
		}));
		this.persist();
		toastStore.push('Compose stack removed', { tone: 'warn' });
	}

	pruneDockerUnused() {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void pruneLiveDockerUnused(base, nodeId).then(async (res) => {
				const refreshed = await fetchLiveDockerState(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, docker: refreshed }));
				}
				toastStore.push('Live Docker prune complete', {
					description: res.message,
					tone: res.ok ? 'ok' : 'warn'
				});
			});
			return;
		}
		const unusedImgMb = this.docker.images
			.filter((i) => !i.inUse)
			.reduce((s, i) => s + i.sizeMb, 0);
		const unusedVolMb = this.docker.volumes
			.filter((v) => !v.inUse)
			.reduce((s, v) => s + v.sizeMb, 0);
		this.updateActive((srv) => ({
			...srv,
			docker: {
				...srv.docker,
				images: srv.docker.images.filter((i) => i.inUse),
				volumes: srv.docker.volumes.filter((v) => v.inUse)
			}
		}));
		this.persist();
		toastStore.push('Unused images & volumes pruned', {
			description: `${unusedImgMb + unusedVolMb} MB reclaimed.`,
			tone: 'ok'
		});
	}

	updateDockerSecurity(patch: Partial<DockerSecurityConfig>) {
		const nextSec: DockerSecurityConfig = { ...this.docker.security, ...patch };
		this.updateActive((srv) => ({
			...srv,
			docker: { ...srv.docker, security: nextSec }
		}));
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveDockerSecurity(this.liveApiBase, nextSec, this.liveNodeId());
		}
		this.persist();
		toastStore.push('Docker daemon hardening saved', { tone: 'ok' });
	}

	scanDockerImages(imageId?: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void scanLiveDockerImages(base, imageId, nodeId).then((refreshed) => {
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, docker: refreshed }));
					toastStore.push('Live CIS Docker image audit complete', {
						description: `Audited ${refreshed.images.length} images on Docker Engine v${refreshed.engineVersion}.`,
						tone: 'ok'
					});
				}
			});
			return;
		}
		const stamp = `Today, ${nowHHMM()}`;
		this.updateActive((srv) => ({
			...srv,
			docker: {
				...srv.docker,
				images: srv.docker.images.map((img) => {
					if (imageId && img.id !== imageId) return img;
					const existing = img.scan;
					return {
						...img,
						scan: existing
							? { ...existing, scannedAt: stamp }
							: {
									scannedAt: stamp,
									scanner: 'trivy',
									critical: 0,
									high: 0,
									medium: 0,
									low: 1,
									runsAsRoot: false,
									usesLatestTag: img.tag === 'latest',
									leakedSecrets: 0,
									signedCosign: true,
									cves: []
								}
					};
				})
			}
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			imageId ? 'Completed Trivy CVE scan on Docker image' : 'Completed Trivy CVE scan across all Docker images',
			'info'
		);
		this.persist();
		const crit = this.docker.images
			.filter((i) => !imageId || i.id === imageId)
			.reduce((s, i) => s + (i.scan?.critical ?? 0), 0);
		toastStore.push('Trivy image scan finished', {
			description:
				crit > 0
					? `Found ${crit} Critical CVE(s). Review & pull patched tags.`
					: 'No Critical CVEs detected.',
			tone: crit > 0 ? 'warn' : 'ok'
		});
	}

	patchDockerImage(imageId: string) {
		const target = this.docker.images.find((i) => i.id === imageId);
		if (!target || !target.scan?.recommendedTag) return;
		const oldRef = `${target.repository}:${target.tag}`;
		const newTag = target.scan.recommendedTag;
		const newRef = `${target.repository}:${newTag}`;

		this.updateActive((srv) => ({
			...srv,
			docker: {
				...srv.docker,
				images: srv.docker.images.map((img) =>
					img.id === imageId
						? {
								...img,
								tag: newTag,
								createdAt: 'Just now',
								scan: {
									scannedAt: `Today, ${nowHHMM()}`,
									scanner: 'trivy',
									critical: 0,
									high: 0,
									medium: 1,
									low: 2,
									runsAsRoot: false,
									usesLatestTag: false,
									leakedSecrets: 0,
									signedCosign: true,
									recommendedTag: undefined,
									cves: []
								}
							}
						: img
				),
				containers: srv.docker.containers.map((c) =>
					c.image === oldRef
						? {
								...c,
								image: newRef,
								nonRootUser: true,
								logs: [...c.logs, `${nowFull()} INFO recreated container with patched image ${newRef}`]
							}
						: c
				)
			}
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Patched Docker image ${oldRef} → ${newRef} (0 Critical CVEs)`,
			'ok'
		);
		this.persist();
		toastStore.push(`Pulled patched image ${newRef}`, {
			description: 'Critical & High CVEs resolved; container recreated cleanly.',
			tone: 'ok'
		});
	}

	// ==================== POWERDNS AUTHORITATIVE ====================

	private syncLiveDns(serverId: string) {
		if (this.backendMode !== 'live' || this.liveApiBase === null) return;
		const base = this.liveApiBase;
		const nodeId = this.liveNodeId(serverId);
		void fetchLiveDnsState(base, nodeId).then((fresh) => {
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, powerdns: fresh }));
			}
		});
	}

	addDnsZone(input: { domain: string; template: 'web' | 'web-mail' | 'blank'; dnssec: boolean }) {
		const clean = input.domain.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/\/.*$/, '');
		if (!clean) return;
		if (this.powerdns.zones.some((z) => z.domain === clean)) {
			toastStore.push('DNS zone already exists', { description: clean, tone: 'warn' });
			return;
		}
		const targetServerId = this.activeServerId;
		const ip = this.system.ipv4;
		const records: DnsRecord[] = [];
		if (input.template === 'web' || input.template === 'web-mail') {
			records.push(
				{ id: `rec-${Date.now()}-1`, type: 'A', name: '@', content: ip, ttl: 300 },
				{ id: `rec-${Date.now()}-2`, type: 'CNAME', name: 'www', content: `${clean}.`, ttl: 300 }
			);
		}
		if (input.template === 'web-mail') {
			records.push(
				{ id: `rec-${Date.now()}-3`, type: 'A', name: 'mail', content: ip, ttl: 300 },
				{ id: `rec-${Date.now()}-4`, type: 'MX', name: '@', content: `mail.${clean}.`, ttl: 300, priority: 10 },
				{ id: `rec-${Date.now()}-5`, type: 'TXT', name: '@', content: `v=spf1 mx ip4:${ip} -all`, ttl: 300 }
			);
		}
		const zone: DnsZone = {
			id: `zn-${Date.now()}`,
			domain: clean,
			dnssecEnabled: input.dnssec,
			dsRecord: `${clean}. IN DS ${10000 + Math.floor(Math.random() * 50000)} 13 2 ${btoa(clean + Date.now()).replace(/=/g, '').toUpperCase().slice(0, 48)}`,
			serial: '2026122901',
			records
		};
		this.updateActive((srv) => ({
			...srv,
			powerdns: { ...srv.powerdns, zones: [zone, ...srv.powerdns.zones] }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void createLiveDnsZone(
				this.liveApiBase,
				{ domain: clean, template: input.template, dnssec: input.dnssec, serverIp: ip },
				this.liveNodeId(targetServerId)
			).then((res) => {
				toastStore.push(res.ok ? `DNS zone ${clean} published` : 'DNS zone rejected', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				this.syncLiveDns(targetServerId);
			});
			return zone;
		}
		toastStore.push(`DNS zone ${clean} created`, { tone: 'ok' });
		return zone;
	}

	removeDnsZone(zoneId: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			powerdns: { ...srv.powerdns, zones: srv.powerdns.zones.filter((z) => z.id !== zoneId) }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveDnsZone(this.liveApiBase, zoneId, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push('DNS zone removed', {
						description: res.message,
						tone: res.ok ? 'warn' : 'danger'
					});
					this.syncLiveDns(targetServerId);
				}
			);
			return;
		}
		toastStore.push('DNS zone removed', { tone: 'warn' });
	}

	toggleDnsZoneSec(zoneId: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			powerdns: {
				...srv.powerdns,
				zones: srv.powerdns.zones.map((z) =>
					z.id === zoneId ? { ...z, dnssecEnabled: !z.dnssecEnabled } : z
				)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void toggleLiveDnsZoneSec(this.liveApiBase, zoneId, this.liveNodeId(targetServerId)).then(
				() => this.syncLiveDns(targetServerId)
			);
		}
		toastStore.push('DNSSEC state updated', { tone: 'ok' });
	}

	addDnsRecord(zoneId: string, record: Omit<DnsRecord, 'id'>) {
		const targetServerId = this.activeServerId;
		const next: DnsRecord = { ...record, id: `rec-${Date.now()}` };
		this.updateActive((srv) => ({
			...srv,
			powerdns: {
				...srv.powerdns,
				zones: srv.powerdns.zones.map((z) =>
					z.id === zoneId
						? { ...z, serial: String(Number(z.serial) + 1), records: [next, ...z.records] }
						: z
				)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void addLiveDnsRecord(
				this.liveApiBase,
				zoneId,
				record,
				this.liveNodeId(targetServerId)
			).then((res) => {
				if (!res.ok) {
					toastStore.push('DNS record rejected', { description: res.message, tone: 'danger' });
				} else {
					toastStore.push(`Added ${record.type} record (${record.name})`, { tone: 'ok' });
				}
				this.syncLiveDns(targetServerId);
			});
			return;
		}
		toastStore.push(`Added ${record.type} record (${record.name})`, { tone: 'ok' });
	}

	removeDnsRecord(zoneId: string, recordId: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			powerdns: {
				...srv.powerdns,
				zones: srv.powerdns.zones.map((z) =>
					z.id === zoneId ? { ...z, records: z.records.filter((r) => r.id !== recordId) } : z
				)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveDnsRecord(
				this.liveApiBase,
				zoneId,
				recordId,
				this.liveNodeId(targetServerId)
			).then(() => this.syncLiveDns(targetServerId));
		}
		toastStore.push('DNS record deleted', { tone: 'info' });
	}

	updatePowerDnsConfig(patch: Partial<PowerDnsConfig>) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			powerdns: { ...srv.powerdns, config: { ...srv.powerdns.config, ...patch } }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveDnsConfig(this.liveApiBase, patch, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push(res.ok ? 'PowerDNS global settings saved' : 'Invalid DNS config', {
						description: res.ok ? undefined : res.message,
						tone: res.ok ? 'ok' : 'danger'
					});
					this.syncLiveDns(targetServerId);
				}
			);
			return;
		}
		toastStore.push('PowerDNS global settings saved', { tone: 'ok' });
	}

	// ==================== S3 / R2 CLOUD BACKUP ====================

	addBackupPolicy(input: Omit<BackupPolicy, 'id' | 'enabled' | 'lastRun' | 'lastSizeMb'>) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void createLiveBackupPolicy(base, input, nodeId).then(async (res) => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
				toastStore.push(
					res.ok ? `Backup policy "${input.name}" created` : 'Backup policy rejected',
					{ description: res.ok ? undefined : res.message, tone: res.ok ? 'ok' : 'danger' }
				);
			});
			return;
		}
		const next: BackupPolicy = {
			...input,
			id: `pol-${Date.now()}`,
			enabled: true,
			lastRun: 'Never',
			lastSizeMb: 0
		};
		this.updateActive((srv) => ({
			...srv,
			backup: { ...srv.backup, policies: [next, ...srv.backup.policies] }
		}));
		this.persist();
		toastStore.push(`Backup policy "${input.name}" created`, { tone: 'ok' });
	}

	runBackupPolicyNow(policyId: string) {
		const policy = this.backup.policies.find((p) => p.id === policyId);
		if (!policy) return;
		const target = this.backup.targets.find((t) => t.id === policy.targetId);
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			toastStore.push(`Running encrypted Restic backup for "${policy.name}"...`, { tone: 'info' });
			void runLiveBackupPolicy(base, policyId, nodeId).then(async (res) => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
				if (res.ok) {
					toastStore.push(`Encrypted snapshot ${res.snapshot.shortId} created`, {
						description: res.message,
						tone: 'ok'
					});
				} else {
					toastStore.push(`Backup failed for "${policy.name}"`, {
						description: res.message,
						tone: 'danger'
					});
				}
			});
			return;
		}
		const sizeMb = policy.lastSizeMb > 0 ? policy.lastSizeMb : 380;
		const shortId = Math.random().toString(16).slice(2, 10);
		this.updateActive((srv) => ({
			...srv,
			backup: {
				...srv.backup,
				policies: srv.backup.policies.map((p) =>
					p.id === policyId ? { ...p, lastRun: `Today, ${nowHHMM()}`, lastSizeMb: sizeMb } : p
				),
				snapshots: [
					{
						id: `snap-${Date.now()}`,
						shortId,
						policyName: policy.name,
						targetName: target?.name ?? 'Default S3',
						sizeMb,
						dedupSavedPercent: 71,
						createdAt: `Today, ${nowHHMM()}`
					},
					...srv.backup.snapshots
				]
			}
		}));
		this.persist();
		toastStore.push(`Encrypted snapshot ${shortId} uploaded`, {
			description: `${policy.name} → ${target?.name ?? 'Target'}`,
			tone: 'ok'
		});
	}

	removeBackupPolicy(id: string) {
		this.updateActive((srv) => ({
			...srv,
			backup: { ...srv.backup, policies: srv.backup.policies.filter((p) => p.id !== id) }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void deleteLiveBackupPolicy(base, id, nodeId).then(async () => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
			});
		}
		toastStore.push('Backup policy deleted', { tone: 'info' });
	}

	removeBackupSnapshot(id: string) {
		const target = this.backup.snapshots.find((s) => s.id === id);
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			toastStore.push(`Pruning snapshot ${target?.shortId ?? id}...`, { tone: 'info' });
			void deleteLiveBackupSnapshot(base, target?.shortId ?? id, nodeId).then(async (res) => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
				toastStore.push(res.ok ? 'Snapshot pruned (restic forget --prune)' : 'Prune failed', {
					description: res.message,
					tone: res.ok ? 'info' : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			backup: { ...srv.backup, snapshots: srv.backup.snapshots.filter((s) => s.id !== id) }
		}));
		this.persist();
		toastStore.push('Snapshot pruned', { tone: 'info' });
	}

	restoreBackupSnapshot(snapshotId: string, shortId: string, mode: 'sandbox' | 'original') {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			toastStore.push(`Restoring encrypted snapshot ${shortId}...`, { tone: 'info' });
			void restoreLiveBackupSnapshot(base, shortId || snapshotId, mode, nodeId).then((res) => {
				toastStore.push(
					res.ok ? `Restored snapshot ${shortId}` : `Restore failed for ${shortId}`,
					{
						description: res.ok
							? `${res.message}${res.restoredFiles !== undefined && mode === 'sandbox' ? ` (${res.restoredFiles} files)` : ''}`
							: res.message,
						tone: res.ok ? 'ok' : 'danger'
					}
				);
			});
			return;
		}
		const dest = mode === 'sandbox' ? `/tmp/vpanel-restore-${shortId}` : 'original paths';
		toastStore.push(`Restored snapshot ${shortId}`, {
			description: `Extracted safely to ${dest}.`,
			tone: 'ok'
		});
	}

	addBackupTarget(
		input: Omit<BackupTarget, 'id' | 'status' | 'encrypted'> & {
			accessKey?: string;
			secretKey?: string;
		}
	) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void createLiveBackupTarget(base, input, nodeId).then(async (res) => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
				toastStore.push(
					res.ok ? `Storage target "${input.name}" connected` : 'Failed connecting target',
					{ description: res.ok ? undefined : res.message, tone: res.ok ? 'ok' : 'danger' }
				);
			});
			return;
		}
		const next: BackupTarget = {
			name: input.name,
			provider: input.provider,
			endpoint: input.endpoint,
			bucket: input.bucket,
			id: `tgt-${Date.now()}`,
			status: 'connected',
			encrypted: true
		};
		this.updateActive((srv) => ({
			...srv,
			backup: { ...srv.backup, targets: [...srv.backup.targets, next] }
		}));
		this.persist();
		toastStore.push(`Storage target "${input.name}" connected`, { tone: 'ok' });
	}

	removeBackupTarget(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void deleteLiveBackupTarget(base, id, nodeId).then(async (res) => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
				toastStore.push(res.ok ? 'Backup target removed' : 'Cannot remove target', {
					description: res.ok ? undefined : res.message,
					tone: res.ok ? 'info' : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			backup: { ...srv.backup, targets: srv.backup.targets.filter((t) => t.id !== id) }
		}));
		this.persist();
		toastStore.push('Backup target removed', { tone: 'info' });
	}

	testBackupTarget(id: string, name: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void testLiveBackupTarget(base, id, nodeId).then(async (res) => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
				toastStore.push(res.ok ? `Connection to ${name} OK` : `Connection to ${name} failed`, {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
			});
			return;
		}
		toastStore.push(`Connection to ${name} OK`, {
			description: 'Read/Write + TLS verified (48ms).',
			tone: 'ok'
		});
	}

	async copyBackupRecoveryKey() {
		let keyText = this.backup.encryptionFingerprint;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const liveKey = await fetchLiveBackupRecoveryKey(this.liveApiBase, this.liveNodeId());
			if (liveKey) keyText = liveKey;
		}
		try {
			await navigator.clipboard.writeText(keyText);
			toastStore.push('Recovery key copied — store in a password manager!', { tone: 'warn' });
		} catch {
			toastStore.push('Recovery key ready (clipboard blocked by browser)', {
				description: keyText.slice(0, 24) + '...',
				tone: 'warn'
			});
		}
	}

	verifyBackupVaultIntegrity() {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			toastStore.push('Running real restic check...', { tone: 'info' });
			void checkLiveBackupVault(base, nodeId).then(async (res) => {
				const fresh = await fetchLiveBackupState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, backup: fresh }));
				}
				toastStore.push(res.ok ? 'Repository integrity verified (0 errors)' : 'Integrity check failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
			});
			return;
		}
		toastStore.push('Repository integrity verified (0 corrupt chunks)', { tone: 'ok' });
	}

	// ==================== REDIS IN-MEMORY CACHE ====================

	private syncLiveRedis(serverId = this.activeServerId) {
		if (this.backendMode !== 'live' || this.liveApiBase === null) return;
		const base = this.liveApiBase;
		const nodeId = this.liveNodeId(serverId);
		void fetchLiveRedisState(base, nodeId).then((fresh) => {
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, redis: fresh }));
			}
		});
	}

	updateRedisConfig(
		patch: Partial<
			Pick<
				RedisData,
				'maxMemoryMb' | 'evictionPolicy' | 'persistenceMode' | 'disableDefaultUser' | 'bindLocalhostOnly'
			>
		>
	) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			redis: { ...srv.redis, ...patch }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveRedisConfig(this.liveApiBase, patch, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push(res.ok ? 'Redis configuration applied' : 'Redis config failed', {
						description: res.message,
						tone: res.ok ? 'ok' : 'danger'
					});
					this.syncLiveRedis(targetServerId);
				}
			);
			return;
		}
		toastStore.push('Redis configuration applied', { tone: 'ok' });
	}

	addRedisAclUser(input: { username: string; keyPattern: string; permissions: string; password?: string }) {
		const clean = input.username.trim().toLowerCase().replace(/[^a-z0-9_-]/g, '_');
		if (!clean) return;
		const targetServerId = this.activeServerId;
		const user: RedisAclUser = {
			id: `racl-${Date.now()}`,
			username: clean,
			keyPattern: input.keyPattern.trim() || '~app:*',
			permissions: input.permissions.trim() || '+@read +@write -@dangerous',
			enabled: true,
			connections: 0
		};
		this.updateActive((srv) => ({
			...srv,
			redis: { ...srv.redis, aclUsers: [user, ...srv.redis.aclUsers] }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void createLiveRedisAclUser(
				this.liveApiBase,
				{
					username: clean,
					keyPattern: user.keyPattern,
					permissions: user.permissions,
					password: input.password
				},
				this.liveNodeId(targetServerId)
			).then((res) => {
				toastStore.push(res.ok ? `Redis ACL user "${clean}" created` : 'ACL creation rejected', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				this.syncLiveRedis(targetServerId);
			});
			return;
		}
		toastStore.push(`Redis ACL user "${clean}" created`, { tone: 'ok' });
	}

	removeRedisAclUser(id: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			redis: { ...srv.redis, aclUsers: srv.redis.aclUsers.filter((u) => u.id !== id) }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveRedisAclUser(this.liveApiBase, id, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push(res.ok ? 'Redis ACL user removed' : 'Remove failed', {
						description: res.message,
						tone: res.ok ? 'info' : 'danger'
					});
					this.syncLiveRedis(targetServerId);
				}
			);
			return;
		}
		toastStore.push('Redis ACL user removed', { tone: 'info' });
	}

	triggerRedisBgSave() {
		const targetServerId = this.activeServerId;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void triggerLiveRedisBgSave(this.liveApiBase, this.liveNodeId(targetServerId)).then((res) => {
				toastStore.push(res.ok ? 'Background snapshot (BGSAVE) started' : 'BGSAVE failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				this.syncLiveRedis(targetServerId);
			});
			return;
		}
		toastStore.push('Background snapshot (BGSAVE) started', {
			description: 'Writing dump.rdb to /var/lib/redis/dump.rdb',
			tone: 'ok'
		});
	}

	flushRedisCache() {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			redis: { ...srv.redis, totalKeys: 0, memoryUsedMb: 4 }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void flushLiveRedisCache(this.liveApiBase, this.liveNodeId(targetServerId)).then((res) => {
				toastStore.push(res.ok ? 'Redis cache flushed' : 'Flush failed', {
					description: res.message,
					tone: res.ok ? 'warn' : 'danger'
				});
				this.syncLiveRedis(targetServerId);
			});
			return;
		}
		toastStore.push('Redis cache flushed', { tone: 'warn' });
	}

	// ==================== FAIL2BAN INTRUSION SHIELD ====================

	private syncLiveFail2Ban(serverId = this.activeServerId) {
		if (this.backendMode !== 'live' || this.liveApiBase === null) return;
		const base = this.liveApiBase;
		const nodeId = this.liveNodeId(serverId);
		void fetchLiveFail2BanState(base, nodeId).then((fresh) => {
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, fail2ban: fresh }));
			}
		});
	}

	toggleFail2BanJail(jailId: string) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			fail2ban: {
				...srv.fail2ban,
				jails: srv.fail2ban.jails.map((j) =>
					j.id === jailId ? { ...j, enabled: !j.enabled } : j
				)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void toggleLiveFail2BanJail(this.liveApiBase, jailId, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push(res.ok ? 'Fail2Ban jail updated' : 'Jail toggle failed', {
						description: res.message,
						tone: res.ok ? 'ok' : 'danger'
					});
					this.syncLiveFail2Ban(targetServerId);
				}
			);
			return;
		}
		toastStore.push('Fail2Ban jail updated', { tone: 'ok' });
	}

	applyFail2BanPreset(preset: Fail2BanData['preset']) {
		const targetServerId = this.activeServerId;
		const map: Record<string, { maxRetry: number; banTimeMins: number }> = {
			standard: { maxRetry: 5, banTimeMins: 60 },
			aggressive: { maxRetry: 3, banTimeMins: 240 },
			paranoid: { maxRetry: 2, banTimeMins: 1440 }
		};
		const tuning = map[preset];
		this.updateActive((srv) => ({
			...srv,
			fail2ban: {
				...srv.fail2ban,
				preset,
				jails: tuning
					? srv.fail2ban.jails.map((j) => ({
							...j,
							maxRetry: tuning.maxRetry,
							banTimeMins: tuning.banTimeMins
						}))
					: srv.fail2ban.jails
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void applyLiveFail2BanPreset(this.liveApiBase, preset, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push(res.ok ? `Fail2Ban preset "${preset}" applied` : 'Preset failed', {
						description: res.message,
						tone: res.ok ? 'ok' : 'danger'
					});
					this.syncLiveFail2Ban(targetServerId);
				}
			);
			return;
		}
		toastStore.push(`Fail2Ban preset "${preset}" applied`, { tone: 'ok' });
	}

	banIpManually(input: { ip: string; jail: string; expiresIn: string }) {
		const ip = input.ip.trim();
		if (!ip) return;
		const targetServerId = this.activeServerId;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void banLiveFail2BanIp(
				this.liveApiBase,
				{ ip, jail: input.jail, expiresIn: input.expiresIn },
				this.liveNodeId(targetServerId)
			).then((res) => {
				toastStore.push(res.ok ? `Banned IP ${ip}` : 'Ban rejected', {
					description: res.message,
					tone: res.ok ? 'warn' : 'danger'
				});
				this.syncLiveFail2Ban(targetServerId);
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			fail2ban: {
				...srv.fail2ban,
				bannedIps: [
					{
						id: `ban-${Date.now()}`,
						ip,
						jail: input.jail,
						attempts: 1,
						bannedAt: nowHHMM(),
						expiresIn: input.expiresIn,
						country: 'Manual'
					},
					...srv.fail2ban.bannedIps
				],
				logs: [
					{ id: `fl-${Date.now()}`, timestamp: `${nowHHMM()}:00`, action: 'BAN' as const, jail: input.jail, ip },
					...srv.fail2ban.logs
				].slice(0, 30)
			}
		}));
		this.persist();
		toastStore.push(`Banned IP ${ip}`, { description: `Jail: ${input.jail}`, tone: 'warn' });
	}

	unbanIp(id: string) {
		const target = this.fail2ban.bannedIps.find((b) => b.id === id);
		if (!target) return;
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			fail2ban: {
				...srv.fail2ban,
				bannedIps: srv.fail2ban.bannedIps.filter((b) => b.id !== id),
				logs: [
					{
						id: `fl-${Date.now()}`,
						timestamp: `${nowHHMM()}:00`,
						action: 'UNBAN' as const,
						jail: target.jail,
						ip: target.ip
					},
					...srv.fail2ban.logs
				].slice(0, 30)
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void unbanLiveFail2BanIp(this.liveApiBase, id, this.liveNodeId(targetServerId)).then(
				(res) => {
					toastStore.push(res.ok ? `Unbanned IP ${target.ip}` : 'Unban failed', {
						description: res.message,
						tone: res.ok ? 'ok' : 'danger'
					});
					this.syncLiveFail2Ban(targetServerId);
				}
			);
			return;
		}
		toastStore.push(`Unbanned IP ${target.ip}`, { tone: 'ok' });
	}

	updateFail2BanIgnoreIps(ignoreIps: string[]) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			fail2ban: { ...srv.fail2ban, ignoreIps }
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveFail2BanIgnoreIps(
				this.liveApiBase,
				ignoreIps,
				this.liveNodeId(targetServerId)
			).then((res) => {
				toastStore.push(res.ok ? 'Fail2Ban allowlist updated' : 'Allowlist rejected', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				this.syncLiveFail2Ban(targetServerId);
			});
			return;
		}
		toastStore.push('Fail2Ban allowlist updated', { tone: 'ok' });
	}

	updateFail2BanJail(jailId: string, patch: Partial<Fail2BanJail>) {
		const targetServerId = this.activeServerId;
		this.updateActive((srv) => ({
			...srv,
			fail2ban: {
				...srv.fail2ban,
				jails: srv.fail2ban.jails.map((j) => (j.id === jailId ? { ...j, ...patch } : j))
			}
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void updateLiveFail2BanJail(
				this.liveApiBase,
				jailId,
				{
					maxRetry: patch.maxRetry ?? 5,
					findTimeMins: patch.findTimeMins ?? 10,
					banTimeMins: patch.banTimeMins ?? 60
				},
				this.liveNodeId(targetServerId)
			).then((res) => {
				toastStore.push(res.ok ? 'Jail policy saved' : 'Jail update failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				this.syncLiveFail2Ban(targetServerId);
			});
			return;
		}
		toastStore.push('Jail policy saved', { tone: 'ok' });
	}

	private syncPluginSideEffects(serverId: string, plugin: PluginManifest) {
		this.updateServer(serverId, (srv) => {
			let nextServices = srv.services;
			const primaryUnit = plugin.permissions.systemdUnits[0];
			if (primaryUnit && !nextServices.some((s) => s.name === primaryUnit)) {
				nextServices = [
					...nextServices,
					{
						name: primaryUnit,
						description: `${plugin.name} Service (Plugin: ${plugin.id})`,
						status: 'active',
						enabledAtBoot: true,
						memoryMb: plugin.memoryFootprintMb,
						cpuPercent: 0.4,
						pid: 3100 + Math.floor(Math.random() * 5000),
						uptime: 'just now',
						managedByPlugin: plugin.id,
						logs: [
							`${nowFull()} ${srv.system.hostname} systemd[1]: Started ${primaryUnit} via vPanel Plugin Engine.`,
							`${nowFull()} ${srv.system.hostname} ${plugin.id}: IPC socket ready at /run/vpanel/plugins/${plugin.id}.sock`
						]
					}
				];
			}

			let nextRules = srv.firewallRules;
			if (plugin.permissions.networkPorts.length > 0) {
				const portStr = plugin.permissions.networkPorts.join(', ');
				if (!nextRules.some((r) => r.managedByPlugin === plugin.id)) {
					nextRules = [
						...nextRules,
						{
							id: `fw-plugin-${plugin.id}`,
							port: portStr,
							protocol: 'tcp',
							direction: 'in',
							action: 'allow',
							source: 'Anywhere',
							comment: `Auto-rule for ${plugin.shortName} plugin`,
							enabled: true,
							managedByPlugin: plugin.id
						}
					];
				}
			}

			return { ...srv, services: nextServices, firewallRules: nextRules };
		});
	}

	private patchPlugin(serverId: string, id: string, patch: Partial<PluginManifest>) {
		this.updateServer(serverId, (srv) => ({
			...srv,
			plugins: srv.plugins.map((p) => (p.id === id ? { ...p, ...patch } : p))
		}));
	}

	// ==================== SERVICES ====================

	controlService(name: string, action: 'start' | 'stop' | 'restart' | 'toggleBoot') {
		if (this.backendMode === 'live' && this.liveApiBase !== null && action !== 'toggleBoot') {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void runLiveServiceAction(base, name, action, nodeId).then((res) => {
				if (res && !res.ok) {
					toastStore.push(`systemctl ${action} ${name}`, {
						description: res.message,
						tone: 'warn'
					});
				}
			});
		}

		this.updateActive((srv) => ({
			...srv,
			services: srv.services.map((svc) => {
				if (svc.name !== name) return svc;
				if (action === 'toggleBoot') {
					return { ...svc, enabledAtBoot: !svc.enabledAtBoot };
				}
				if (action === 'stop') {
					return {
						...svc,
						status: 'inactive',
						memoryMb: 0,
						cpuPercent: 0,
						pid: null,
						uptime: '-',
						logs: [...svc.logs, `${nowFull()} systemd[1]: Stopped ${svc.name}.`]
					};
				}
				const nextPid = 1200 + Math.floor(Math.random() * 7000);
				return {
					...svc,
					status: 'active',
					memoryMb: svc.memoryMb > 0 ? svc.memoryMb : 16.4,
					cpuPercent: 0.4,
					pid: nextPid,
					uptime: 'just now',
					logs: [
						...svc.logs,
						`${nowFull()} systemd[1]: ${action === 'restart' ? 'Restarted' : 'Started'} ${svc.name} (PID ${nextPid}).`
					]
				};
			})
		}));

		const labelMap = {
			start: 'started',
			stop: 'stopped',
			restart: 'restarted',
			toggleBoot: 'boot flag updated'
		};
		this.logActivity(
			this.activeServerId,
			'service',
			`Service ${name} ${labelMap[action]}`,
			action === 'stop' ? 'warn' : 'ok'
		);
		this.persist();
		toastStore.push(`${name} ${labelMap[action]}`, { tone: action === 'stop' ? 'warn' : 'ok' });
	}

	// ==================== FILES ====================

	createFileOrDir(parent: string, name: string, type: 'file' | 'dir', content = '') {
		const cleanName = name.trim().replace(/^\/+|\/+$/g, '');
		if (!cleanName) return;
		const fullPath = parent === '/' ? `/${cleanName}` : `${parent}/${cleanName}`;
		if (this.files.some((f) => f.path === fullPath)) {
			toastStore.push('Entry already exists', { description: fullPath, tone: 'warn' });
			return;
		}
		const entry: FileEntry = {
			name: cleanName,
			path: fullPath,
			parent,
			type,
			sizeBytes: type === 'dir' ? 4096 : new Blob([content]).size,
			permissions: type === 'dir' ? 'drwxr-xr-x' : '-rw-r--r--',
			owner: 'root:root',
			modifiedAt: nowFull(),
			content: type === 'file' ? content : undefined
		};
		this.updateActive((srv) => ({ ...srv, files: [...srv.files, entry] }));
		this.persist();
		toastStore.push(`${type === 'dir' ? 'Folder' : 'File'} created`, {
			description: fullPath,
			tone: 'ok'
		});
	}

	saveFileContent(path: string, content: string) {
		this.updateActive((srv) => ({
			...srv,
			files: srv.files.map((f) =>
				f.path === path
					? { ...f, content, sizeBytes: new Blob([content]).size, modifiedAt: nowFull() }
					: f
			)
		}));
		this.logActivity(this.activeServerId, 'system', `Edited file ${path}`, 'info');
		this.persist();
		toastStore.push('File saved', { description: path, tone: 'ok' });
	}

	updateFilePermissions(path: string, permissions: string, owner: string) {
		this.updateActive((srv) => ({
			...srv,
			files: srv.files.map((f) =>
				f.path === path ? { ...f, permissions, owner: owner.trim() || f.owner, modifiedAt: nowFull() } : f
			)
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Updated permissions on ${path} (${permissions}, ${owner})`,
			'ok'
		);
		this.persist();
		toastStore.push('File permissions updated', { description: `${path} → ${permissions}`, tone: 'ok' });
	}

	deleteFile(path: string) {
		this.updateActive((srv) => ({
			...srv,
			files: srv.files.filter((f) => f.path !== path && !f.path.startsWith(`${path}/`))
		}));
		this.persist();
		toastStore.push('Deleted successfully', { description: path, tone: 'info' });
	}

	async loadLiveServiceLogs(unit: string) {
		if (this.backendMode !== 'live' || this.liveApiBase === null) return;
		const logs = await fetchLiveServiceLogs(this.liveApiBase, unit, 100, this.liveNodeId());
		if (logs) {
			this.updateActive((srv) => ({
				...srv,
				services: srv.services.map((s) => (s.name === unit ? { ...s, logs } : s))
			}));
		}
	}

	// ==================== CRON JOBS ====================

	addCronJob(job: Omit<CronJob, 'id' | 'lastRun' | 'lastStatus' | 'nextRun'>) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void addLiveCronJob(
				base,
				{ name: job.name, schedule: job.schedule, command: job.command },
				nodeId
			).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Cron rejected by daemon', { description: res.message, tone: 'danger' });
					return;
				}
				const refreshed = await fetchLiveCronJobs(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, cronJobs: refreshed }));
				}
				this.logActivity(this.activeServerId, 'system', `Added cron job "${job.name}"`, 'ok');
				toastStore.push('Cron job persisted to crontab', { description: job.name, tone: 'ok' });
			});
			return;
		}
		const next: CronJob = {
			...job,
			id: `cron-${Date.now()}`,
			lastRun: 'Never',
			lastStatus: 'never',
			nextRun: job.enabled ? 'Scheduled' : 'Disabled'
		};
		this.updateActive((srv) => ({ ...srv, cronJobs: [next, ...srv.cronJobs] }));
		this.logActivity(this.activeServerId, 'system', `Added cron job "${job.name}"`, 'ok');
		this.persist();
		toastStore.push('Cron job added', { description: job.name, tone: 'ok' });
	}

	toggleCronJob(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void toggleLiveCronJob(base, id, nodeId).then(async (res) => {
				const refreshed = await fetchLiveCronJobs(base, nodeId);
				if (refreshed) {
					this.updateServer(serverId, (srv) => ({ ...srv, cronJobs: refreshed }));
				}
				toastStore.push(res.ok ? res.message : 'Failed toggling cron job', {
					description: res.ok ? undefined : res.message,
					tone: res.ok ? 'info' : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			cronJobs: srv.cronJobs.map((c) =>
				c.id === id
					? { ...c, enabled: !c.enabled, nextRun: !c.enabled ? 'Scheduled' : 'Disabled' }
					: c
			)
		}));
		this.persist();
	}

	runCronJobNow(id: string) {
		const target = this.cronJobs.find((c) => c.id === id);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			toastStore.push(`Running "${target.name}"...`, { tone: 'info' });
			void runLiveCronJob(base, id, nodeId).then((res) => {
				this.updateServer(serverId, (srv) => ({
					...srv,
					cronJobs: srv.cronJobs.map((c) =>
						c.id === id
							? {
									...c,
									lastRun: res.ranAt,
									lastStatus: res.ok ? 'success' : 'failed',
									lastExitCode: res.exitCode,
									lastDurationMs: res.durationMs,
									lastOutput: res.output
								}
							: c
					)
				}));
				toastStore.push(
					res.ok ? `Executed "${target.name}"` : `"${target.name}" failed`,
					{
						description: `Exit code: ${res.exitCode} (${res.durationMs}ms)`,
						tone: res.ok ? 'ok' : 'danger'
					}
				);
			});
			return;
		}
		const durationMs = 180 + Math.floor(Math.random() * 620);
		const output = `[${nowFull()}] Executing as ${target.user}: ${target.command}\n[${nowFull()}] Completed cleanly in ${durationMs}ms (exit code 0).`;
		this.updateActive((srv) => ({
			...srv,
			cronJobs: srv.cronJobs.map((c) =>
				c.id === id
					? {
							...c,
							lastRun: `Today, ${nowHHMM()}`,
							lastStatus: 'success',
							lastExitCode: 0,
							lastDurationMs: durationMs,
							lastOutput: output
						}
					: c
			)
		}));
		this.logActivity(
			this.activeServerId,
			'system',
			`Manually executed cron job "${target.name}" (exit 0)`,
			'ok'
		);
		this.persist();
		toastStore.push(`Executed "${target.name}"`, { description: 'Exit code: 0', tone: 'ok' });
	}

	deleteCronJob(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void deleteLiveCronJob(base, id, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to delete cron job', { description: res.message, tone: 'danger' });
					return;
				}
				const refreshed = await fetchLiveCronJobs(base, nodeId);
				if (refreshed) {
					this.updateActive((srv) => ({ ...srv, cronJobs: refreshed }));
				}
				toastStore.push('Cron job removed from crontab', { tone: 'info' });
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			cronJobs: srv.cronJobs.filter((c) => c.id !== id)
		}));
		this.persist();
		toastStore.push('Cron job deleted', { tone: 'info' });
	}

	// ==================== USERS & SSH KEYS ====================

	addUser(user: Omit<PanelUser, 'id' | 'lastLogin' | 'status'> & { password?: string }) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const serverId = this.activeServerId;
			void createLiveUser(base, user).then(async (res) => {
				const fresh = await fetchLiveUsers(base);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, users: fresh }));
				}
				if (res.ok) {
					toastStore.push(`User ${res.user.username} created (Argon2id)`, {
						description: res.generatedPassword
							? `Generated password: ${res.generatedPassword}`
							: undefined,
						tone: 'ok'
					});
				} else {
					toastStore.push('Failed creating user', { description: res.message, tone: 'danger' });
				}
			});
			return;
		}
		const next: PanelUser = {
			...user,
			id: `usr-${Date.now()}`,
			lastLogin: 'Never logged in',
			status: 'active'
		};
		this.updateActive((srv) => ({ ...srv, users: [...srv.users, next] }));
		this.logActivity(
			this.activeServerId,
			'security',
			`Created user "${user.username}" (${user.role})`,
			'ok'
		);
		this.persist();
		toastStore.push(`User ${user.username} added`, { tone: 'ok' });
	}

	toggleUserStatus(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const serverId = this.activeServerId;
			void toggleLiveUserStatus(base, id).then(async (res) => {
				const fresh = await fetchLiveUsers(base);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, users: fresh }));
				}
				toastStore.push(
					res.ok ? `User ${res.user.username} is now ${res.user.status}` : 'Action blocked',
					{ description: res.ok ? undefined : res.message, tone: res.ok ? 'info' : 'danger' }
				);
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			users: srv.users.map((u) =>
				u.id === id ? { ...u, status: u.status === 'active' ? 'locked' : 'active' } : u
			)
		}));
		this.persist();
	}

	addSshKey(input: { label: string; username: string; publicKey: string }) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void addLiveSshKey(base, input, nodeId).then(async (res) => {
				const fresh = await fetchLiveSshKeys(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, sshKeys: fresh }));
				}
				toastStore.push(
					res.ok ? 'SSH public key written to authorized_keys' : 'Invalid SSH public key',
					{ description: res.ok ? res.key.fingerprint : res.message, tone: res.ok ? 'ok' : 'danger' }
				);
			});
			return;
		}
		const trimmed = input.publicKey.trim();
		const algo: SshKey['algorithm'] = trimmed.startsWith('ssh-rsa')
			? 'ssh-rsa'
			: trimmed.startsWith('ecdsa')
				? 'ecdsa-sha2-nistp256'
				: 'ssh-ed25519';
		const randomFp = btoa(`${Date.now()}-${input.label}`).replace(/=/g, '').slice(0, 38);
		const key: SshKey = {
			id: `key-${Date.now()}`,
			label: input.label.trim(),
			username: input.username,
			algorithm: algo,
			fingerprint: `SHA256:${randomFp}`,
			publicKey: trimmed,
			addedAt: 'Today',
			lastUsed: 'Never used'
		};
		this.updateActive((srv) => ({ ...srv, sshKeys: [key, ...srv.sshKeys] }));
		this.logActivity(
			this.activeServerId,
			'security',
			`Added SSH key "${key.label}" for ${key.username}`,
			'ok'
		);
		this.persist();
		toastStore.push('SSH public key added', { description: key.label, tone: 'ok' });
	}

	deleteSshKey(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void deleteLiveSshKey(base, id, nodeId).then(async (res) => {
				const fresh = await fetchLiveSshKeys(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, sshKeys: fresh }));
				}
				toastStore.push(res.ok ? 'SSH key removed from authorized_keys' : 'Delete failed', {
					description: res.message,
					tone: res.ok ? 'warn' : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			sshKeys: srv.sshKeys.filter((k) => k.id !== id)
		}));
		this.persist();
		toastStore.push('SSH key revoked', { tone: 'warn' });
	}

	// ==================== FIREWALL ====================

	toggleFirewallGlobal() {
		const nextEnabled = !this.settings.firewallEnabled;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void toggleLiveFirewallGlobal(base, nextEnabled, nodeId).then(async (res) => {
				const fresh = await fetchLiveFirewall(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({
						...srv,
						firewallRules: fresh.rules,
						settings: {
							...srv.settings,
							firewallEnabled: fresh.active,
							firewallBackend: fresh.backend,
							defaultInboundPolicy: fresh.defaultInbound === 'allow' ? 'allow' : 'deny'
						}
					}));
				}
				toastStore.push(res.ok ? res.message : 'Firewall toggle failed', {
					description: res.ok ? undefined : res.message,
					tone: res.ok ? (nextEnabled ? 'ok' : 'warn') : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			settings: { ...srv.settings, firewallEnabled: nextEnabled }
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Host firewall ${nextEnabled ? 'enabled' : 'disabled'}`,
			nextEnabled ? 'ok' : 'danger'
		);
		this.persist();
		toastStore.push(`Firewall ${nextEnabled ? 'enabled' : 'disabled'}`, {
			tone: nextEnabled ? 'ok' : 'warn'
		});
	}

	addFirewallRule(rule: Omit<FirewallRule, 'id' | 'enabled'>) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void addLiveFirewallRule(
				base,
				{
					port: rule.port,
					protocol: rule.protocol,
					action: rule.action,
					source: rule.source,
					comment: rule.comment
				},
				nodeId
			).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Firewall rule rejected', { description: res.message, tone: 'danger' });
					return;
				}
				const fw = await fetchLiveFirewall(base, nodeId);
				if (fw) {
					this.updateActive((srv) => ({ ...srv, firewallRules: fw.rules }));
				}
				this.logActivity(
					this.activeServerId,
					'security',
					`Applied firewall rule ${rule.action.toUpperCase()} ${rule.port}/${rule.protocol}`,
					'info'
				);
				toastStore.push('Firewall rule applied', { description: res.message, tone: 'ok' });
			});
			return;
		}
		const next: FirewallRule = {
			...rule,
			id: `fw-${Date.now()}`,
			enabled: true
		};
		this.updateActive((srv) => ({ ...srv, firewallRules: [next, ...srv.firewallRules] }));
		this.logActivity(
			this.activeServerId,
			'security',
			`Added firewall rule ${rule.action.toUpperCase()} ${rule.port}/${rule.protocol}`,
			'info'
		);
		this.persist();
		toastStore.push('Firewall rule added', {
			description: `${rule.action.toUpperCase()} ${rule.port}/${rule.protocol}`,
			tone: 'ok'
		});
	}

	toggleFirewallRule(id: string) {
		this.updateActive((srv) => ({
			...srv,
			firewallRules: srv.firewallRules.map((r) =>
				r.id === id ? { ...r, enabled: !r.enabled } : r
			)
		}));
		this.persist();
	}

	deleteFirewallRule(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			void deleteLiveFirewallRule(base, id, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Firewall delete failed', { description: res.message, tone: 'danger' });
					return;
				}
				const fw = await fetchLiveFirewall(base, nodeId);
				if (fw) {
					this.updateActive((srv) => ({ ...srv, firewallRules: fw.rules }));
				}
				toastStore.push('Firewall rule removed', { description: res.message, tone: 'info' });
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			firewallRules: srv.firewallRules.filter((r) => r.id !== id)
		}));
		this.persist();
		toastStore.push('Firewall rule removed', { tone: 'info' });
	}

	// ==================== SECURITY CENTER & LIVE CIS AUDIT ====================

	updateHostSecurity(patch: Partial<HostSecurityConfig>) {
		this.updateActive((srv) => ({
			...srv,
			security: {
				...srv.security,
				...patch,
				lastAuditAt: nowHHMM()
			}
		}));
		this.logActivity(this.activeServerId, 'security', 'Updated host security hardening settings', 'ok');
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void updateLiveSecurityPolicy(base, patch, nodeId).then((saved) => {
				if (saved) {
					this.updateServer(serverId, (srv) => ({ ...srv, security: saved }));
					toastStore.push('Host security policy persisted on node', { tone: 'ok' });
				} else {
					toastStore.push('Failed to persist security policy (check CIDR/values)', { tone: 'danger' });
				}
			});
			return;
		}
		toastStore.push('Security hardening updated', { tone: 'ok' });
	}

	runSecurityAuditScan() {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void fetchLiveSecurityAudit(base, nodeId).then((liveSec) => {
				if (liveSec) {
					this.updateServer(serverId, (srv) => ({ ...srv, security: liveSec }));
				}
				const { score, grade, failedCount } = this.securityAudit;
				toastStore.push(`Live Linux audit complete: ${score}/100 (Grade ${grade})`, {
					description:
						failedCount === 0
							? 'All CIS & OWASP baseline checks passed on host.'
							: `${failedCount} item(s) need hardening attention.`,
					tone: failedCount === 0 ? 'ok' : 'warn'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			security: { ...srv.security, lastAuditAt: `Today, ${nowHHMM()}` }
		}));
		this.persist();
		const { score, grade, failedCount } = this.securityAudit;
		toastStore.push(`Security audit complete: ${score}/100 (Grade ${grade})`, {
			description:
				failedCount === 0
					? 'All CIS & OWASP baseline checks passed.'
					: `${failedCount} item(s) need hardening attention.`,
			tone: failedCount === 0 ? 'ok' : 'warn'
		});
	}

	applySecurityFix(checkId: string) {
		switch (checkId) {
			case 'ssh-password':
				if (this.sshKeys.length === 0) {
					toastStore.push('Add an SSH key first', {
						description: 'Preventing lockout: register at least 1 public SSH key before disabling password auth.',
						tone: 'warn'
					});
					return;
				}
				this.updateHostSecurity({ sshPasswordAuthDisabled: true });
				return;
			case 'ssh-root':
				this.updateHostSecurity({ sshRootLoginDisabled: true });
				return;
			case 'unattended-upgrades':
				this.updateHostSecurity({ unattendedSecurityUpdates: true });
				return;
			case 'kernel-sysctl':
				this.updateHostSecurity({ kernelSysctlHardened: true });
				return;
			case 'panel-2fa':
				this.updateHostSecurity({ panelTwoFactorRequired: true });
				return;
			case 'plugin-signature':
				this.updateSettings({ autoVerifySignatures: true });
				return;
			case 'firewall-enabled':
				this.updateSettings({ firewallEnabled: true, defaultInboundPolicy: 'deny' });
				return;
			case 'fail2ban-shield':
				this.updateActive((srv) => ({
					...srv,
					fail2ban: {
						...srv.fail2ban,
						jails: srv.fail2ban.jails.map((j) =>
							j.name === 'sshd' ? { ...j, enabled: true } : j
						)
					}
				}));
				this.persist();
				toastStore.push('Fail2Ban SSH jail enabled', { tone: 'ok' });
				return;
			case 'plugin-nginx':
				this.updateActive((srv) => ({
					...srv,
					nginx: {
						...srv.nginx,
						globalSecurity: { ...srv.nginx.globalSecurity, serverTokensOff: true },
						sites: srv.nginx.sites.map((s) => ({
							...s,
							security: { ...s.security, wafEnabled: true }
						}))
					}
				}));
				this.persist();
				toastStore.push('Nginx hardened (server_tokens off & WAF enabled)', { tone: 'ok' });
				return;
			case 'plugin-postgres':
				this.updatePgTuning({ listenAddress: '127.0.0.1', sslRequired: true });
				return;
			case 'plugin-redis':
				this.updateRedisConfig({ bindLocalhostOnly: true, disableDefaultUser: true });
				return;
			case 'plugin-docker':
				this.updateDockerSecurity({ blockPrivileged: true, noNewPrivilegesDefault: true });
				return;
			case 'plugin-powerdns':
				this.updateActive((srv) => ({
					...srv,
					powerdns: {
						...srv.powerdns,
						zones: srv.powerdns.zones.map((z) => ({ ...z, dnssecEnabled: true }))
					}
				}));
				this.persist();
				toastStore.push('DNSSEC enabled for all zones', { tone: 'ok' });
				return;
			case 'plugin-mariadb':
				this.updateMariaDbConfig({ bindLocalhostOnly: true, requireTls: true });
				return;
			case 'plugin-wordpress':
				this.updateActive((srv) => ({
					...srv,
					phpWp: {
						...srv.phpWp,
						sites: srv.phpWp.sites.map((s) => ({
							...s,
							hardened: {
								xmlRpcDisabled: true,
								fileEditDisabled: true,
								blockPhpInUploads: true,
								autoSecurityUpdates: true
							}
						}))
					}
				}));
				this.persist();
				toastStore.push('All WordPress sites hardened', { tone: 'ok' });
				return;
		}
	}

	applyEnterpriseSecurityBaseline() {
		const fixable = this.securityAudit.checks.filter((c) => !c.passed && c.autoFixable);
		if (fixable.length === 0) {
			toastStore.push('Already at enterprise baseline', { tone: 'ok' });
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			security: {
				...srv.security,
				sshPasswordAuthDisabled: srv.sshKeys.length > 0 ? true : srv.security.sshPasswordAuthDisabled,
				sshRootLoginDisabled: true,
				unattendedSecurityUpdates: true,
				kernelSysctlHardened: true,
				panelTwoFactorRequired: true,
				lastAuditAt: `Today, ${nowHHMM()}`
			},
			settings: {
				...srv.settings,
				firewallEnabled: true,
				defaultInboundPolicy: 'deny',
				autoVerifySignatures: true
			},
			nginx: {
				...srv.nginx,
				globalSecurity: {
					...srv.nginx.globalSecurity,
					serverTokensOff: true
				},
				sites: srv.nginx.sites.map((s) => ({
					...s,
					security: { ...s.security, wafEnabled: true }
				}))
			},
			postgres: {
				...srv.postgres,
				tuning: {
					...srv.postgres.tuning,
					listenAddress: '127.0.0.1',
					sslRequired: true
				}
			},
			redis: {
				...srv.redis,
				bindLocalhostOnly: true,
				disableDefaultUser: true
			},
			docker: {
				...srv.docker,
				security: {
					...srv.docker.security,
					blockPrivileged: true,
					noNewPrivilegesDefault: true
				}
			},
			powerdns: {
				...srv.powerdns,
				zones: srv.powerdns.zones.map((z) => ({ ...z, dnssecEnabled: true }))
			},
			fail2ban: {
				...srv.fail2ban,
				jails: srv.fail2ban.jails.map((j) =>
					j.name === 'sshd' ? { ...j, enabled: true } : j
				)
			},
			mariadb: {
				...srv.mariadb,
				bindLocalhostOnly: true,
				requireTls: true
			},
			phpWp: {
				...srv.phpWp,
				sites: srv.phpWp.sites.map((s) => ({
					...s,
					hardened: {
						xmlRpcDisabled: true,
						fileEditDisabled: true,
						blockPhpInUploads: true,
						autoSecurityUpdates: true
					}
				}))
			}
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Applied CIS/OWASP Enterprise Security Baseline (${fixable.length} controls hardened)`,
			'ok'
		);
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			void applyLiveSecurityBaseline(base, nodeId).then((res) => {
				if (res?.ok && res.config) {
					this.updateServer(serverId, (srv) => ({ ...srv, security: res.config }));
					toastStore.push('Enterprise security baseline persisted on Linux host', {
						description: `${res.message} · New score: ${this.securityAudit.score}/100 (Grade ${this.securityAudit.grade}).`,
						tone: 'ok'
					});
				} else {
					toastStore.push('Enterprise security baseline applied', {
						description: `Hardened ${fixable.length} control(s). New score: ${this.securityAudit.score}/100 (Grade ${this.securityAudit.grade}).`,
						tone: 'ok'
					});
				}
			});
			return;
		}
		toastStore.push('Enterprise security baseline applied', {
			description: `Hardened ${fixable.length} control(s). New score: ${this.securityAudit.score}/100 (Grade ${this.securityAudit.grade}).`,
			tone: 'ok'
		});
	}

	// ==================== MARIADB / MYSQL STUDIO ====================

	addMariaDbDatabase(input: { name: string; username: string; charset?: string }) {
		const clean = input.name.trim().toLowerCase().replace(/[^a-z0-9_]/g, '_');
		const userClean = (input.username.trim() || `${clean}_usr`).toLowerCase().replace(/[^a-z0-9_]/g, '_');
		if (!clean) return;
		if (this.mariadb.databases.some((d) => d.name === clean)) {
			toastStore.push('Database already exists', { description: clean, tone: 'warn' });
			return;
		}
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void createLiveMariaDbDatabase(
				base,
				{ name: clean, username: userClean, charset: input.charset },
				nodeId
			).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to create MariaDB database', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLiveMariaDbState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, mariadb: fresh }));
				}
				this.logActivity(serverId, 'plugin', `Created MariaDB database "${clean}" & user "${userClean}"`, 'ok');
				toastStore.push(`MariaDB database ${clean} created`, {
					description: res.password
						? `User ${userClean}@127.0.0.1 provisioned (pass: ${res.password})`
						: res.message,
					tone: 'ok'
				});
			});
			return;
		}
		const db: MariaDbDatabase = {
			id: `mdb-${Date.now()}`,
			name: clean,
			charset: input.charset || 'utf8mb4_unicode_ci',
			sizeMb: 2,
			tablesCount: 0,
			assignedUser: userClean,
			lastBackup: 'Never'
		};
		const user: MariaDbUser = {
			id: `mdu-${Date.now()}`,
			username: userClean,
			host: '127.0.0.1',
			database: clean,
			privileges: 'app-crud'
		};
		this.updateActive((srv) => ({
			...srv,
			mariadb: {
				...srv.mariadb,
				databases: [db, ...srv.mariadb.databases],
				users: [user, ...srv.mariadb.users]
			}
		}));
		this.logActivity(this.activeServerId, 'plugin', `Created MariaDB database "${clean}" & user "${userClean}"`, 'ok');
		this.persist();
		toastStore.push(`MariaDB database ${clean} created`, {
			description: `Least-privilege user ${userClean}@127.0.0.1 provisioned.`,
			tone: 'ok'
		});
	}

	removeMariaDbDatabase(id: string) {
		const target = this.mariadb.databases.find((d) => d.id === id);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void dropLiveMariaDbDatabase(base, target.id, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to drop MariaDB database', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLiveMariaDbState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, mariadb: fresh }));
				}
				toastStore.push(`Dropped MariaDB database ${target.name}`, { tone: 'warn' });
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			mariadb: {
				...srv.mariadb,
				databases: srv.mariadb.databases.filter((d) => d.id !== id)
			}
		}));
		this.persist();
		toastStore.push(`Dropped MariaDB database ${target.name}`, { tone: 'warn' });
	}

	dumpMariaDbDatabase(id: string) {
		const target = this.mariadb.databases.find((d) => d.id === id);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void dumpLiveMariaDbDatabase(base, target.id, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('SQL dump failed', { description: res.message, tone: 'danger' });
					return;
				}
				const fresh = await fetchLiveMariaDbState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, mariadb: fresh }));
				}
				toastStore.push(`SQL dump created for ${target.name}`, {
					description: res.filename ?? res.message,
					tone: 'ok'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			mariadb: {
				...srv.mariadb,
				databases: srv.mariadb.databases.map((d) =>
					d.id === id ? { ...d, lastBackup: `Today, ${nowHHMM()}` } : d
				)
			}
		}));
		this.persist();
		toastStore.push(`SQL dump created for ${target.name}`, {
			description: `${target.name}_${nowFull().replace(/[- :]/g, '').slice(0, 12)}.sql.gz`,
			tone: 'ok'
		});
	}

	addMariaDbUser(input: Omit<MariaDbUser, 'id'>) {
		const clean = input.username.trim().toLowerCase().replace(/[^a-z0-9_]/g, '_');
		if (!clean) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void createLiveMariaDbUser(base, { ...input, username: clean }, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to create MariaDB user', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLiveMariaDbState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, mariadb: fresh }));
				}
				toastStore.push(`MariaDB user ${clean}@${input.host} created`, {
					description: res.password ? `Generated password: ${res.password}` : res.message,
					tone: 'ok'
				});
			});
			return;
		}
		const user: MariaDbUser = { ...input, id: `mdu-${Date.now()}`, username: clean };
		this.updateActive((srv) => ({
			...srv,
			mariadb: { ...srv.mariadb, users: [user, ...srv.mariadb.users] }
		}));
		this.persist();
		toastStore.push(`MariaDB user ${clean}@${input.host} created`, { tone: 'ok' });
	}

	removeMariaDbUser(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void dropLiveMariaDbUser(base, id, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to drop MariaDB user', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLiveMariaDbState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, mariadb: fresh }));
				}
				toastStore.push('MariaDB user dropped', { tone: 'info' });
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			mariadb: { ...srv.mariadb, users: srv.mariadb.users.filter((u) => u.id !== id) }
		}));
		this.persist();
		toastStore.push('MariaDB user dropped', { tone: 'info' });
	}

	updateMariaDbConfig(
		patch: Partial<Pick<MariaDbData, 'bindLocalhostOnly' | 'requireTls' | 'innodbBufferPoolMb' | 'preset'>>
	) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void updateLiveMariaDbConfig(base, patch, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to update MariaDB config', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = res.config ?? (await fetchLiveMariaDbState(base, nodeId));
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, mariadb: fresh }));
				}
				this.logActivity(serverId, 'plugin', 'Updated MariaDB InnoDB & security configuration', 'ok');
				toastStore.push('MariaDB configuration applied', {
					description: res.message,
					tone: 'ok'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			mariadb: { ...srv.mariadb, ...patch }
		}));
		this.logActivity(this.activeServerId, 'plugin', 'Updated MariaDB InnoDB & security configuration', 'ok');
		this.persist();
		toastStore.push('MariaDB configuration applied', { tone: 'ok' });
	}

	// ==================== PHP & WORDPRESS TOOLKIT ====================

	async installPhpWpSite(input: {
		domain: string;
		type: PhpWpSite['type'];
		phpVersion: PhpWpSite['phpVersion'];
		cacheMode: PhpWpSite['cacheMode'];
	}): Promise<{
		ok: boolean;
		site?: PhpWpSite;
		installerMode?: string;
		dbProvisioned?: boolean;
		dbName?: string;
		dbUser?: string;
		dbPassword?: string;
		message?: string;
	} | undefined> {
		const clean = input.domain.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/\/.*$/, '');
		if (!clean) return undefined;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			const res = await createLivePhpWpSite(base, { ...input, domain: clean }, nodeId);
			if (!res.ok) {
				toastStore.push('Failed to deploy PHP/WordPress site', {
					description: res.message,
					tone: 'danger'
				});
				return { ok: false, message: res.message };
			}
			const fresh = await fetchLivePhpWpState(base, nodeId);
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, phpWp: fresh }));
			}
			if (res.dbProvisioned) {
				void this.ensurePluginData('mariadb-db', { serverId, force: true });
			}
			void this.ensurePluginData('nginx-proxy', { serverId, force: true });
			this.logActivity(
				serverId,
				'plugin',
				`Installed ${input.type === 'wordpress' ? 'WordPress' : input.type} on ${clean} (PHP ${input.phpVersion})`,
				'ok'
			);
			toastStore.push(`${clean} deployed (${res.installerMode ?? `PHP ${input.phpVersion}`})`, {
				description: res.message,
				tone: 'ok'
			});
			return res;
		}
		const dbPrefix = input.type === 'laravel' ? 'lv' : 'wp';
		const dbName = `${dbPrefix}_${clean.replace(/[^a-z0-9]/g, '_').slice(0, 18)}`;
		const site: PhpWpSite = {
			id: `wps-${Date.now()}`,
			domain: clean,
			type: input.type,
			phpVersion: input.phpVersion,
			wpVersion: input.type === 'wordpress' ? '6.7.1' : undefined,
			databaseName: dbName,
			cacheMode: input.cacheMode,
			sslEnabled: true,
			hardened: {
				xmlRpcDisabled: true,
				fileEditDisabled: true,
				blockPhpInUploads: true,
				autoSecurityUpdates: true
			},
			status: 'active'
		};
		this.updateActive((srv) => ({
			...srv,
			phpWp: { ...srv.phpWp, sites: [site, ...srv.phpWp.sites] }
		}));
		this.logActivity(
			this.activeServerId,
			'plugin',
			`Installed ${input.type === 'wordpress' ? 'WordPress 6.7' : input.type} on ${clean} (PHP ${input.phpVersion})`,
			'ok'
		);
		this.persist();
		toastStore.push(`${clean} deployed with PHP ${input.phpVersion}`, {
			description: `Auto-SSL, ${input.cacheMode}, and WP hardening enabled.`,
			tone: 'ok'
		});
		return { ok: true, site };
	}

	updatePhpWpSite(id: string, patch: Partial<PhpWpSite>) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void updateLivePhpWpSite(base, id, patch, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to update PHP/WordPress site', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLivePhpWpState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, phpWp: fresh }));
				}
				toastStore.push('Site PHP/WordPress settings updated', {
					description: res.message,
					tone: 'ok'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			phpWp: {
				...srv.phpWp,
				sites: srv.phpWp.sites.map((s) => (s.id === id ? { ...s, ...patch } : s))
			}
		}));
		this.persist();
		toastStore.push('Site PHP/WordPress settings updated', { tone: 'ok' });
	}

	createWpStaging(siteId: string) {
		const target = this.phpWp.sites.find((s) => s.id === siteId);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void createLiveWpStaging(base, siteId, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to clone staging', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLivePhpWpState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, phpWp: fresh }));
				}
				void this.ensurePluginData('nginx-proxy', { serverId, force: true });
				toastStore.push(`Staging ready at ${res.stagingDomain ?? `staging.${target.domain}`}`, {
					description: res.message,
					tone: 'ok'
				});
			});
			return;
		}
		const stagingDomain = `staging.${target.domain}`;
		this.updateActive((srv) => ({
			...srv,
			phpWp: {
				...srv.phpWp,
				sites: srv.phpWp.sites.map((s) => (s.id === siteId ? { ...s, stagingDomain } : s))
			}
		}));
		this.logActivity(this.activeServerId, 'plugin', `Cloned ${target.domain} → ${stagingDomain}`, 'ok');
		this.persist();
		toastStore.push(`Staging ready at ${stagingDomain}`, {
			description: 'Database & files cloned with isolated PHP-FPM pool.',
			tone: 'ok'
		});
	}

	pushWpStagingToProd(siteId: string) {
		const target = this.phpWp.sites.find((s) => s.id === siteId);
		if (!target || !target.stagingDomain) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void pushLiveWpStaging(base, siteId, nodeId).then((res) => {
				if (!res.ok) {
					toastStore.push('Failed to push staging', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				this.logActivity(
					serverId,
					'plugin',
					`Pushed staging ${target.stagingDomain} → production ${target.domain}`,
					'ok'
				);
				toastStore.push(`Pushed ${target.stagingDomain} → ${target.domain}`, {
					description: res.message,
					tone: 'ok'
				});
			});
			return;
		}
		this.logActivity(
			this.activeServerId,
			'plugin',
			`Pushed staging ${target.stagingDomain} → production ${target.domain}`,
			'ok'
		);
		this.persist();
		toastStore.push(`Pushed ${target.stagingDomain} → ${target.domain}`, {
			description: 'Pre-push snapshot saved & cache flushed.',
			tone: 'ok'
		});
	}

	flushPhpWpSiteCache(siteId: string) {
		const target = this.phpWp.sites.find((s) => s.id === siteId);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(this.activeServerId);
			void flushLivePhpWpSiteCache(base, siteId, nodeId).then((res) => {
				toastStore.push(res.ok ? `Cache flushed for ${target.domain}` : 'Cache flush failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
			});
			return;
		}
		toastStore.push(`Flushed ${target.cacheMode} & OPcache for ${target.domain}`, { tone: 'ok' });
	}

	removePhpWpSite(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void deleteLivePhpWpSite(base, id, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push('Failed to remove PHP/WordPress site', {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLivePhpWpState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, phpWp: fresh }));
				}
				void this.ensurePluginData('nginx-proxy', { serverId, force: true });
				toastStore.push('PHP/WordPress site removed', { description: res.message, tone: 'warn' });
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			phpWp: { ...srv.phpWp, sites: srv.phpWp.sites.filter((s) => s.id !== id) }
		}));
		this.persist();
		toastStore.push('PHP/WordPress site removed', { tone: 'warn' });
	}

	updatePhpRuntime(version: PhpRuntimeVersion['version'], patch: Partial<PhpRuntimeVersion>) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const serverId = this.activeServerId;
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId(serverId);
			void updateLivePhpRuntime(base, version, patch, nodeId).then(async (res) => {
				if (!res.ok) {
					toastStore.push(`Failed to update PHP ${version}`, {
						description: res.message,
						tone: 'danger'
					});
					return;
				}
				const fresh = await fetchLivePhpWpState(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, phpWp: fresh }));
				}
				toastStore.push(`PHP ${version}-FPM pool configuration saved`, {
					description: res.message,
					tone: 'ok'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			phpWp: {
				...srv.phpWp,
				runtimes: srv.phpWp.runtimes.map((r) => (r.version === version ? { ...r, ...patch } : r))
			}
		}));
		this.persist();
		toastStore.push(`PHP ${version}-FPM pool configuration saved`, { tone: 'ok' });
	}

	// ==================== MULTI-TENANT HOSTING ACCOUNTS & PACKAGES (WHM) ====================

	addHostingTenant(input: {
		username: string;
		ownerEmail: string;
		primaryDomain: string;
		packageId: string;
		isReseller?: boolean;
		resellerMaxAccounts?: number;
	}) {
		const cleanUser = input.username.trim().toLowerCase().replace(/[^a-z0-9_]/g, '_');
		const cleanDomain = input.primaryDomain.trim().toLowerCase();
		if (!cleanUser || !cleanDomain) return;
		if (this.hosting.tenants.some((t) => t.username === cleanUser)) {
			toastStore.push('Account username already exists', { description: cleanUser, tone: 'warn' });
			return;
		}
		const tenant: HostingTenant = {
			id: `ten-${Date.now()}`,
			username: cleanUser,
			ownerEmail: input.ownerEmail.trim() || `admin@${cleanDomain}`,
			primaryDomain: cleanDomain,
			addonDomains: [],
			packageId: input.packageId,
			diskUsedGb: 0.1,
			bandwidthUsedGb: 0,
			inodesUsed: 420,
			domainsCount: 1,
			databasesCount: 0,
			mailboxesCount: 0,
			status: 'active',
			isReseller: Boolean(input.isReseller),
			resellerMaxAccounts: input.isReseller ? Math.max(2, Number(input.resellerMaxAccounts) || 10) : undefined,
			isolatedCgroup: this.hosting.cgroupIsolationDefault,
			createdAt: nowFull().slice(0, 10)
		};
		this.updateActive((srv) => ({
			...srv,
			hosting: { ...srv.hosting, tenants: [tenant, ...srv.hosting.tenants] }
		}));
		this.logActivity(
			this.activeServerId,
			'plugin',
			`Provisioned isolated hosting account "${cleanUser}" (${cleanDomain})`,
			'ok'
		);
		this.persist();
		toastStore.push(`Hosting account ${cleanUser} created`, {
			description: `Home /home/${cleanUser} & cgroups v2 limits applied.`,
			tone: 'ok'
		});
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			void createLiveHostingTenant(base, {
				username: cleanUser,
				ownerEmail: tenant.ownerEmail,
				primaryDomain: cleanDomain,
				packageId: input.packageId
			}).then((res) => {
				if (res.ok && res.tenant) {
					const created = res.tenant;
					this.updateActive((srv) => ({
						...srv,
						hosting: {
							...srv.hosting,
							tenants: srv.hosting.tenants.map((t) =>
								t.username === cleanUser ? created : t
							)
						}
					}));
					if (res.generatedPassword) {
						toastStore.push(`Portal password for ${created.username}`, {
							description: `Generated password: ${res.generatedPassword}`,
							tone: 'info'
						});
					}
				}
			});
		}
		return tenant;
	}

	async openLiveCustomerPortalSso(tenantId: string): Promise<string | null> {
		if (this.backendMode !== 'live' || this.liveApiBase === null) return null;
		const res = await issueLiveHostingSsoToken(this.liveApiBase, tenantId);
		if (!res.ok || !res.portalUrl) {
			toastStore.push('Failed to issue SSO token', {
				description: res.message ?? 'Could not create impersonation token.',
				tone: 'danger'
			});
			return null;
		}
		return res.portalUrl;
	}

	updateHostingTenant(id: string, patch: Partial<HostingTenant>) {
		const target = this.hosting.tenants.find((t) => t.id === id);
		if (!target) return;
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				tenants: srv.hosting.tenants.map((t) => (t.id === id ? { ...t, ...patch } : t))
			}
		}));
		this.logActivity(
			this.activeServerId,
			'plugin',
			`Updated hosting account "${target.username}" plan/limits`,
			'ok'
		);
		this.persist();
		toastStore.push(`Account ${target.username} updated`, { tone: 'ok' });
	}

	suspendHostingTenant(id: string, reason: string) {
		const target = this.hosting.tenants.find((t) => t.id === id);
		if (!target) return;
		const cleanReason = reason.trim() || 'Administrative suspension';
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				tenants: srv.hosting.tenants.map((t) =>
					t.id === id ? { ...t, status: 'suspended', suspendReason: cleanReason } : t
				)
			}
		}));
		this.logActivity(
			this.activeServerId,
			'plugin',
			`Suspended hosting account "${target.username}" (${cleanReason})`,
			'warn'
		);
		this.persist();
		toastStore.push(`Account ${target.username} suspended`, { description: cleanReason, tone: 'warn' });
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void toggleLiveHostingTenantSuspend(this.liveApiBase, id, true, cleanReason);
		}
	}

	unsuspendHostingTenant(id: string) {
		const target = this.hosting.tenants.find((t) => t.id === id);
		if (!target) return;
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				tenants: srv.hosting.tenants.map((t) =>
					t.id === id ? { ...t, status: 'active', suspendReason: undefined } : t
				)
			}
		}));
		this.logActivity(this.activeServerId, 'plugin', `Unsuspended hosting account "${target.username}"`, 'ok');
		this.persist();
		toastStore.push(`Account ${target.username} reactivated`, { tone: 'ok' });
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void toggleLiveHostingTenantSuspend(this.liveApiBase, id, false);
		}
	}

	toggleHostingTenantStatus(id: string) {
		const target = this.hosting.tenants.find((t) => t.id === id);
		if (!target) return;
		if (target.status === 'active') {
			this.suspendHostingTenant(id, 'Suspended by administrator');
		} else {
			this.unsuspendHostingTenant(id);
		}
	}

	addTenantAddonDomain(id: string, domain: string) {
		const target = this.hosting.tenants.find((t) => t.id === id);
		const clean = domain.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/\/.*$/, '');
		if (!target || !clean) return;
		const pkg = this.hosting.packages.find((p) => p.id === target.packageId);
		if (pkg && target.domainsCount >= pkg.maxDomains) {
			toastStore.push('Package domain limit reached', {
				description: `Upgrade ${target.username}'s package to add more domains.`,
				tone: 'warn'
			});
			return;
		}
		if (target.addonDomains.includes(clean) || target.primaryDomain === clean) return;
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				tenants: srv.hosting.tenants.map((t) =>
					t.id === id
						? {
								...t,
								addonDomains: [...t.addonDomains, clean],
								domainsCount: t.domainsCount + 1
							}
						: t
				)
			}
		}));
		this.persist();
		toastStore.push(`Added domain ${clean} to ${target.username}`, { tone: 'ok' });
	}

	removeTenantAddonDomain(id: string, domain: string) {
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				tenants: srv.hosting.tenants.map((t) =>
					t.id === id
						? {
								...t,
								addonDomains: t.addonDomains.filter((d) => d !== domain),
								domainsCount: Math.max(1, t.domainsCount - 1)
							}
						: t
				)
			}
		}));
		this.persist();
		toastStore.push(`Removed addon domain ${domain}`, { tone: 'info' });
	}

	backupHostingTenant(id: string) {
		const target = this.hosting.tenants.find((t) => t.id === id);
		if (!target) return;
		const stamp = nowFull().replace(/[- :]/g, '').slice(0, 12);
		const sizeGb = Math.max(0.2, Number((target.diskUsedGb * 0.45).toFixed(1)));
		const archive = `cpmove-${target.username}-${stamp}.tar.zst (${sizeGb} GB)`;
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				tenants: srv.hosting.tenants.map((t) =>
					t.id === id ? { ...t, lastBackupArchive: archive } : t
				)
			}
		}));
		this.logActivity(
			this.activeServerId,
			'plugin',
			`Created full migration archive ${archive}`,
			'ok'
		);
		this.persist();
		toastStore.push(`Full account archive created`, { description: archive, tone: 'ok' });
	}

	removeHostingTenant(id: string) {
		const target = this.hosting.tenants.find((t) => t.id === id);
		this.updateActive((srv) => ({
			...srv,
			hosting: { ...srv.hosting, tenants: srv.hosting.tenants.filter((t) => t.id !== id) }
		}));
		if (target) {
			this.logActivity(this.activeServerId, 'plugin', `Terminated hosting account "${target.username}"`, 'warn');
		}
		this.persist();
		toastStore.push('Hosting account terminated', { tone: 'warn' });
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveHostingTenant(this.liveApiBase, id);
		}
	}

	addHostingPackage(pkg: Omit<HostingPackage, 'id'>) {
		if (!pkg.name.trim()) return;
		const next: HostingPackage = { ...pkg, id: `pkg-${Date.now()}` };
		this.updateActive((srv) => ({
			...srv,
			hosting: { ...srv.hosting, packages: [...srv.hosting.packages, next] }
		}));
		this.persist();
		toastStore.push(`Hosting package "${pkg.name}" created`, { tone: 'ok' });
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void createLiveHostingPackage(this.liveApiBase, pkg).then((created) => {
				if (created) {
					this.updateActive((srv) => ({
						...srv,
						hosting: {
							...srv.hosting,
							packages: srv.hosting.packages.map((p) => (p.id === next.id ? created : p))
						}
					}));
				}
			});
		}
	}

	updateHostingPackage(id: string, patch: Partial<Omit<HostingPackage, 'id'>>) {
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				packages: srv.hosting.packages.map((p) => (p.id === id ? { ...p, ...patch } : p))
			}
		}));
		this.persist();
		toastStore.push('Hosting package & feature list saved', { tone: 'ok' });
	}

	removeHostingPackage(id: string) {
		const inUse = this.hosting.tenants.some((t) => t.packageId === id);
		if (inUse) {
			toastStore.push('Cannot delete package in use', {
				description: 'Move assigned customer accounts to another package first.',
				tone: 'warn'
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			hosting: { ...srv.hosting, packages: srv.hosting.packages.filter((p) => p.id !== id) }
		}));
		this.persist();
		toastStore.push('Hosting package removed', { tone: 'info' });
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void deleteLiveHostingPackage(this.liveApiBase, id);
		}
	}

	updateHostingBillingConfig(patch: { billingWebhookUrl?: string; cgroupIsolationDefault?: boolean }) {
		this.updateActive((srv) => ({
			...srv,
			hosting: { ...srv.hosting, ...patch }
		}));
		this.persist();
		toastStore.push('WHM billing & isolation settings saved', { tone: 'ok' });
	}

	rotateHostingBillingKey(): string {
		const rand = Math.random().toString(16).slice(2, 10) + Math.random().toString(16).slice(2, 10);
		const secret = `vp_whm_${rand}`;
		const prefix = `vp_whm_${rand.slice(0, 4)}...${rand.slice(-4)}`;
		this.updateActive((srv) => ({
			...srv,
			hosting: { ...srv.hosting, provisioningApiKeyPrefix: prefix }
		}));
		this.logActivity(this.activeServerId, 'security', 'Rotated WHM provisioning API key', 'ok');
		this.persist();
		toastStore.push('Provisioning API key rotated', { tone: 'ok' });
		return secret;
	}

	simulateBillingProvision(action: 'create' | 'suspend' | 'upgrade') {
		const firstTenant = this.hosting.tenants[0];
		const labelMap = {
			create: 'CreateAccount (WHMCS Invoice #4902 Paid)',
			suspend: 'SuspendAccount (Overdue Invoice #4810)',
			upgrade: 'UpgradePackage → Agency Pro (100 GB)'
		};
		const log = {
			id: `blg-${Date.now()}`,
			timestamp: `${nowFull()}:00`,
			provider: 'WHMCS',
			action: labelMap[action],
			account: firstTenant?.username ?? 'demo_client',
			status: 'ok' as const
		};
		this.updateActive((srv) => ({
			...srv,
			hosting: {
				...srv.hosting,
				billingLogs: [log, ...srv.hosting.billingLogs].slice(0, 20)
			}
		}));
		this.logActivity(
			this.activeServerId,
			'plugin',
			`WHMCS Provisioning API: ${labelMap[action]} (${log.account})`,
			'ok'
		);
		this.persist();
		toastStore.push(`Simulated WHMCS ${action}`, {
			description: `${log.account} · HTTP 200 OK`,
			tone: 'ok'
		});
	}

	// ==================== SYSTEM OUTBOUND TRANSACTIONAL MAILER ====================

	isSystemMailerReady(): boolean {
		const m = this.mailer;
		if (m.mode === 'disabled') return false;
		if (m.mode === 'local-mail-plugin') {
			return this.plugins.some(
				(p) => p.id === 'mail-suite' && p.status === 'installed' && p.enabled
			);
		}
		return Boolean(m.host.trim() && m.fromAddress.trim());
	}

	updateSystemMailer(patch: Partial<SystemMailerConfig>) {
		const merged: SystemMailerConfig = { ...this.mailer, ...patch };
		this.updateActive((srv) => ({
			...srv,
			mailer: merged
		}));
		this.logActivity(
			this.activeServerId,
			'system',
			`Updated System Outbound Mailer (mode: ${merged.mode})`,
			'ok'
		);
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			void saveLiveSystemMailer(base, merged).then((saved) => {
				if (saved) {
					this.servers = this.servers.map((srv) => ({ ...srv, mailer: saved }));
					toastStore.push('System Outbound Mailer saved to SQLite', {
						description:
							saved.mode === 'disabled'
								? 'Manual reset links will be generated instead of emails.'
								: saved.mode === 'local-mail-plugin'
									? 'Using local Mail Server Suite (127.0.0.1:587).'
									: `Using external SMTP ${saved.host}:${saved.port}.`,
						tone: 'ok'
					});
				} else {
					toastStore.push('Failed to save System Outbound Mailer', { tone: 'danger' });
				}
			});
			return;
		}
		toastStore.push('System Outbound Mailer saved', {
			description:
				this.mailer.mode === 'disabled'
					? 'Manual reset links will be generated instead of emails.'
					: this.mailer.mode === 'local-mail-plugin'
						? 'Using local Mail Server Suite (127.0.0.1:587).'
						: `Using external SMTP ${this.mailer.host}:${this.mailer.port}.`,
			tone: 'ok'
		});
	}

	sendSystemTestEmail(recipient: string) {
		if (!this.isSystemMailerReady()) {
			toastStore.push('System Mailer is not active', {
				description: 'Configure External SMTP or enable local Mail Server Suite first.',
				tone: 'warn'
			});
			return;
		}
		const target = recipient.trim() || 'admin@vpanel.dev';
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			toastStore.push(`Probing SMTP relay for ${target}...`, { tone: 'info' });
			void testLiveSystemMailer(base, target).then(async (res) => {
				const fresh = await fetchLiveSystemMailer(base);
				if (fresh) {
					this.servers = this.servers.map((srv) => ({ ...srv, mailer: fresh }));
				}
				toastStore.push(res.ok ? `SMTP handshake verified (${target})` : 'SMTP test failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			mailer: { ...srv.mailer, lastTested: `Today, ${nowHHMM()}` }
		}));
		this.logActivity(
			this.activeServerId,
			'system',
			`Sent transactional test email to ${target} via ${this.mailer.mode}`,
			'ok'
		);
		this.persist();
		toastStore.push(`Test email delivered to ${target}`, {
			description:
				this.mailer.mode === 'local-mail-plugin'
					? 'Dispatched via local Postfix (127.0.0.1:587).'
					: `Dispatched via ${this.mailer.host}:${this.mailer.port} (${this.mailer.encryption.toUpperCase()}).`,
			tone: 'ok'
		});
	}

	resetHostingTenantPassword(tenantId: string): {
		delivery: 'email' | 'manual-link';
		resetUrl: string;
		via: string;
	} | null {
		const target = this.hosting.tenants.find((t) => t.id === tenantId);
		if (!target) return null;
		const token = Math.random().toString(36).slice(2) + Math.random().toString(36).slice(2, 10);
		const resetUrl = `https://${this.system.hostname}:${this.settings.customerPortalPort}/portal/login?reset=${token}&user=${encodeURIComponent(target.username)}`;

		if (this.isSystemMailerReady()) {
			const via =
				this.mailer.mode === 'local-mail-plugin'
					? 'Local Mail Server Suite (127.0.0.1:587)'
					: `${this.mailer.host}:${this.mailer.port}`;
			this.logActivity(
				this.activeServerId,
				'security',
				`Emailed password reset link to ${target.ownerEmail} via ${via}`,
				'ok'
			);
			this.persist();
			toastStore.push(`Reset email sent to ${target.ownerEmail}`, {
				description: `Dispatched via ${via} (expires in 30 mins).`,
				tone: 'ok'
			});
			return { delivery: 'email', resetUrl, via };
		}

		this.logActivity(
			this.activeServerId,
			'security',
			`Generated one-time manual password reset link for ${target.username} (SMTP disabled)`,
			'info'
		);
		this.persist();
		toastStore.push(`One-time reset link generated for ${target.username}`, {
			description: 'System SMTP is disabled — copy and send link manually.',
			tone: 'info'
		});
		return { delivery: 'manual-link', resetUrl, via: 'Manual Copy (SMTP Disabled)' };
	}

	// ==================== ENTERPRISE AUTH, SESSIONS, TOKENS, OS UPDATES & ALERTS ====================

	recordLoginEvent(method: 'passkey' | 'password-totp', username = 'supardi') {
		const auditEntry: AuditLogEntry = {
			id: `aud-${Date.now()}`,
			timestamp: `${nowFull()}:00`,
			actor: username,
			sourceIp: '114.122.41.18',
			category: 'auth',
			action:
				method === 'passkey'
					? 'WebAuthn Passkey login verified'
					: 'Password + 2FA TOTP login verified',
			target: 'vPanel Control Plane',
			status: 'ok'
		};
		this.updateActive((srv) => ({
			...srv,
			auditLogs: [auditEntry, ...srv.auditLogs].slice(0, 100)
		}));
		this.persist();
		toastStore.push(`Signed in as ${username}`, {
			description: method === 'passkey' ? 'Verified via hardware Passkey' : 'Verified via 2FA TOTP',
			tone: 'ok'
		});
	}

	logoutAdmin(username = 'supardi') {
		this.authenticated = false;
		this.liveWs?.close();
		this.liveWs = null;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void logoutLive(this.liveApiBase);
		}
		const auditEntry: AuditLogEntry = {
			id: `aud-${Date.now()}`,
			timestamp: `${nowFull()}:00`,
			actor: username,
			sourceIp: '114.122.41.18',
			category: 'auth',
			action: 'Admin signed out of vPanel Control Plane',
			target: 'vPanel Session Revoked',
			status: 'ok'
		};
		this.updateActive((srv) => ({
			...srv,
			auditLogs: [auditEntry, ...srv.auditLogs].slice(0, 100)
		}));
		this.persist();
		toastStore.push('Signed out cleanly', {
			description: 'Your vPanel admin session has been closed.',
			tone: 'info'
		});
	}

	recordPortalLogin(username: string, impersonated = false) {
		const auditEntry: AuditLogEntry = {
			id: `aud-${Date.now()}`,
			timestamp: `${nowFull()}:00`,
			actor: impersonated ? `supardi (as ${username})` : username,
			sourceIp: '114.122.41.18',
			category: 'auth',
			action: impersonated
				? `WHM Admin opened Customer Portal SSO for ${username}`
				: `Customer signed in to Hosting Portal (${username})`,
			target: `Customer Portal · ${username}`,
			status: 'ok'
		};
		this.updateActive((srv) => ({
			...srv,
			auditLogs: [auditEntry, ...srv.auditLogs].slice(0, 100)
		}));
		this.persist();
	}

	async toggleUser2FA(userId: string): Promise<{
		ok: boolean;
		enabled: boolean;
		pending?: boolean;
		totpSecret?: string;
		otpauthUri?: string;
		message?: string;
	}> {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const serverId = this.activeServerId;
			const res = await toggleLiveUserTotp(base, userId);
			const fresh = await fetchLiveUsers(base);
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, users: fresh }));
			}
			if (res.ok) {
				const enabled = Boolean(res.user.twoFactorEnabled);
				const pending = !enabled && Boolean(res.otpauthUri);
				toastStore.push(
					pending
						? 'Scan the QR code & verify a 6-digit OTP to activate 2FA'
						: enabled
							? '2FA TOTP enabled'
							: '2FA TOTP disabled',
					{
						tone: pending ? 'info' : enabled ? 'ok' : 'warn'
					}
				);
				return {
					ok: true,
					enabled,
					pending,
					totpSecret: res.totpSecret,
					otpauthUri: res.otpauthUri
				};
			}
			toastStore.push('2FA update failed', { description: res.message, tone: 'danger' });
			return { ok: false, enabled: false, message: res.message };
		}

		const target = this.users.find((u) => u.id === userId);
		const currentlyEnabled = Boolean(target?.twoFactorEnabled);
		if (currentlyEnabled) {
			this.updateActive((srv) => ({
				...srv,
				users: srv.users.map((u) =>
					u.id === userId ? { ...u, twoFactorEnabled: false } : u
				)
			}));
			this.logActivity(this.activeServerId, 'security', 'Disabled user 2FA TOTP', 'warn');
			this.persist();
			toastStore.push('2FA TOTP disabled', { tone: 'warn' });
			return { ok: true, enabled: false };
		}
		// Two-step activation in mock mode too: do not flip twoFactorEnabled until 6-digit OTP verified
		const mockSecret = 'JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP';
		const uname = encodeURIComponent(target?.username ?? 'admin');
		return {
			ok: true,
			enabled: false,
			pending: true,
			totpSecret: mockSecret,
			otpauthUri: `otpauth://totp/vPanel:${uname}?secret=${mockSecret}&issuer=vPanel&algorithm=SHA1&digits=6&period=30`
		};
	}

	async verifyUser2FA(userId: string, code: string): Promise<{ ok: boolean; message: string }> {
		const clean = code.replace(/\s+/g, '');
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const serverId = this.activeServerId;
			const res = await verifyLiveUserTotp(base, userId, clean, this.liveNodeId());
			if (res.ok) {
				const fresh = await fetchLiveUsers(base);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, users: fresh }));
				}
			}
			return { ok: res.ok, message: res.message };
		}
		if (/^\d{6}$/.test(clean)) {
			this.updateActive((srv) => ({
				...srv,
				users: srv.users.map((u) =>
					u.id === userId ? { ...u, twoFactorEnabled: true } : u
				)
			}));
			this.logActivity(this.activeServerId, 'security', 'Activated user 2FA TOTP after OTP verification', 'ok');
			this.persist();
			return { ok: true, message: '2FA TOTP verified & activated! Authenticator app is synced.' };
		}
		return { ok: false, message: 'Please enter a valid 6-digit numeric code.' };
	}

	async changeSshPort(port: number): Promise<{
		ok: boolean;
		message: string;
		previousPort?: number;
		newPort?: number;
		firewallOpened?: boolean;
		sshdReloaded?: boolean;
	}> {
		const prev = this.security.sshPort;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const serverId = this.activeServerId;
			const nodeId = this.liveNodeId();
			const res = await changeLiveSshPort(base, port, nodeId);
			if (res.ok && res.config) {
				this.updateServer(serverId, (srv) => ({ ...srv, security: res.config! }));
				this.logActivity(
					serverId,
					'security',
					`Changed SSH port ${res.previousPort ?? prev} -> ${res.newPort ?? port} (Anti-Lockout)`,
					'ok'
				);
				toastStore.push(`SSH port updated to ${res.newPort ?? port}`, {
					description: res.message,
					tone: 'ok'
				});
			} else {
				toastStore.push('SSH port change failed', {
					description: res.message,
					tone: 'danger'
				});
			}
			return res;
		}
		if (!Number.isInteger(port) || (port !== 22 && (port < 1024 || port > 65535))) {
			const msg = 'SSH port must be 22 or an unprivileged port between 1024 and 65535.';
			toastStore.push('Invalid SSH port', { description: msg, tone: 'danger' });
			return { ok: false, message: msg };
		}
		this.updateHostSecurity({ sshPort: port });
		return {
			ok: true,
			message: `SSH port changed from ${prev} to ${port}. Test 'ssh -p ${port}' in a new terminal before closing port ${prev}.`,
			previousPort: prev,
			newPort: port,
			firewallOpened: true,
			sshdReloaded: true
		};
	}

	revokeSession(sessionId: string) {
		const target = this.sessions.find((s) => s.id === sessionId);
		if (!target || target.current) return;
		this.updateActive((srv) => ({
			...srv,
			sessions: srv.sessions.filter((s) => s.id !== sessionId)
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Revoked browser session from ${target.ip} (${target.device})`,
			'warn'
		);
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			void revokeLiveAuthSession(this.liveApiBase, sessionId);
		}
		toastStore.push('Session revoked', { description: `${target.ip} signed out`, tone: 'warn' });
	}

	createApiToken(input: { name: string; scopes: string[]; expiresDays: number }) {
		const cleanName = input.name.trim();
		if (!cleanName) return null;
		const chars = 'abcdef0123456789';
		let rand = '';
		for (let i = 0; i < 32; i += 1) {
			rand += chars[Math.floor(Math.random() * chars.length)];
		}
		const secret = `vp_live_${rand}`;
		const token: ApiToken = {
			id: `tok-${Date.now()}`,
			name: cleanName,
			prefix: `vp_live_${rand.slice(0, 4)}...${rand.slice(-4)}`,
			scopes: input.scopes.length > 0 ? input.scopes : ['metrics:read'],
			createdAt: `Today, ${nowHHMM()}`,
			lastUsed: 'Never',
			expiresAt: `${input.expiresDays} days`
		};
		this.updateActive((srv) => ({
			...srv,
			apiTokens: [token, ...srv.apiTokens]
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Issued scoped API token "${cleanName}" (${token.scopes.join(', ')})`,
			'ok'
		);
		this.persist();
		toastStore.push(`API token "${cleanName}" created`, { tone: 'ok' });
		return { token, secret };
	}

	async createApiTokenAsync(input: { name: string; scopes: string[]; expiresDays: number }) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const serverId = this.activeServerId;
			const res = await createLiveApiToken(base, input);
			const fresh = await fetchLiveApiTokens(base);
			if (fresh) {
				this.updateServer(serverId, (srv) => ({ ...srv, apiTokens: fresh }));
			}
			if (res.ok) {
				toastStore.push(`API token "${res.token.name}" issued (SHA-256 stored)`, { tone: 'ok' });
				return { token: res.token, secret: res.secret };
			}
			toastStore.push('Failed issuing API token', { description: res.message, tone: 'danger' });
			return null;
		}
		return this.createApiToken(input);
	}

	revokeApiToken(id: string) {
		const target = this.apiTokens.find((t) => t.id === id);
		if (!target) return;
		this.updateActive((srv) => ({
			...srv,
			apiTokens: srv.apiTokens.filter((t) => t.id !== id)
		}));
		this.logActivity(this.activeServerId, 'security', `Revoked API token "${target.name}"`, 'warn');
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const serverId = this.activeServerId;
			void revokeLiveApiToken(base, id).then(async () => {
				const fresh = await fetchLiveApiTokens(base);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, apiTokens: fresh }));
				}
			});
		}
		toastStore.push(`Revoked token "${target.name}"`, { tone: 'warn' });
	}

	applyOsSecurityUpdates(onlySecurity = true) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const nodeId = this.liveNodeId();
			const serverId = this.activeServerId;
			toastStore.push(
				onlySecurity ? 'Applying OS security CVE updates via apt...' : 'Applying all OS updates via apt...',
				{ tone: 'info' }
			);
			void applyLiveOsUpdates(base, onlySecurity, nodeId).then(async (res) => {
				const fresh = await fetchLiveOsUpdates(base, nodeId);
				if (fresh) {
					this.updateServer(serverId, (srv) => ({ ...srv, osUpdates: fresh }));
				}
				toastStore.push(res.ok ? 'OS updates completed' : 'OS update failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
			});
			return;
		}
		const matching = this.osUpdates.filter((u) => (onlySecurity ? u.isSecurityCve : true));
		if (matching.length === 0) return;
		this.updateActive((srv) => ({
			...srv,
			osUpdates: onlySecurity ? srv.osUpdates.filter((u) => !u.isSecurityCve) : []
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Applied ${matching.length} OS package update(s): ${matching.map((u) => u.pkg).join(', ')}`,
			'ok'
		);
		this.persist();
		toastStore.push(`Applied ${matching.length} OS update(s)`, {
			description: 'Security patches installed via apt without touching vPanel .vpkg plugins.',
			tone: 'ok'
		});
	}

	addAlertChannel(input: {
		name: string;
		type: AlertChannel['type'];
		gateway?: AlertChannel['gateway'];
		target: string;
		events: string[];
	}) {
		if (!input.name.trim() || !input.target.trim()) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			void createLiveAlertChannel(base, {
				name: input.name.trim(),
				type: input.type,
				gateway: input.type === 'whatsapp' ? input.gateway ?? 'waha' : undefined,
				target: input.target.trim(),
				events: input.events.length > 0 ? input.events : ['server.offline', 'security.critical_cve']
			}).then((created) => {
				if (created) {
					this.servers = this.servers.map((srv) => ({
						...srv,
						alertChannels: [created, ...srv.alertChannels.filter((c) => c.id !== created.id)]
					}));
					toastStore.push(`Alert channel "${created.name}" saved to SQLite`, { tone: 'ok' });
				} else {
					toastStore.push('Failed to create alert channel', { tone: 'danger' });
				}
			});
			return;
		}
		const next: AlertChannel = {
			id: `alrt-${Date.now()}`,
			name: input.name.trim(),
			type: input.type,
			gateway: input.type === 'whatsapp' ? input.gateway ?? 'waha' : undefined,
			target: input.target.trim(),
			enabled: true,
			events: input.events.length > 0 ? input.events : ['server.offline', 'security.critical_cve']
		};
		this.updateActive((srv) => ({
			...srv,
			alertChannels: [next, ...srv.alertChannels]
		}));
		this.logActivity(this.activeServerId, 'system', `Added alert channel "${next.name}" (${next.type})`, 'ok');
		this.persist();
		toastStore.push(`Alert channel "${next.name}" added`, { tone: 'ok' });
	}

	// ==================== SFTP CHROOT & FTPS ACCOUNTS ====================

	async addFtpAccount(input: {
		username: string;
		protocol: FtpAccount['protocol'];
		rootDirectory: string;
		access: FtpAccount['access'];
		quotaGb: number;
		password?: string;
	}): Promise<{ account: FtpAccount; generatedPassword?: string | null } | null> {
		const clean = input.username.trim().toLowerCase().replace(/[^a-z0-9_-]/g, '_');
		if (!clean || !input.rootDirectory.trim()) return null;

		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const res = await createLiveSftpAccount(
				this.liveApiBase,
				{
					username: clean,
					protocol: input.protocol,
					rootDirectory: input.rootDirectory.trim(),
					access: input.access,
					quotaGb: Math.max(1, Number(input.quotaGb) || 5),
					password: input.password?.trim() || undefined
				},
				this.liveNodeId()
			);
			if (!res.ok || !res.account) {
				toastStore.push('Failed to create SFTP account', {
					description: res.message,
					tone: 'danger'
				});
				return null;
			}
			const created = res.account;
			this.updateActive((srv) => ({
				...srv,
				ftpAccounts: [created, ...srv.ftpAccounts]
			}));
			this.logActivity(
				this.activeServerId,
				'security',
				`Provisioned ${created.protocol === 'sftp-chroot' ? 'SFTP Chroot' : 'FTPS TLS'} account "${created.username}" → ${created.rootDirectory}`,
				'ok'
			);
			toastStore.push(`Transfer account ${created.username} provisioned`, {
				description: res.message,
				tone: 'ok'
			});
			return { account: created, generatedPassword: res.generatedPassword };
		}

		const next: FtpAccount = {
			id: `ftp-${Date.now()}`,
			username: clean,
			protocol: input.protocol,
			rootDirectory: input.rootDirectory.trim(),
			access: input.access,
			port: input.protocol === 'sftp-chroot' ? 22 : 21,
			quotaGb: Math.max(1, Number(input.quotaGb) || 5),
			status: 'active',
			lastConnected: 'Never'
		};
		this.updateActive((srv) => ({
			...srv,
			ftpAccounts: [next, ...srv.ftpAccounts]
		}));
		this.logActivity(
			this.activeServerId,
			'security',
			`Created ${input.protocol === 'sftp-chroot' ? 'SFTP Chroot' : 'FTPS TLS'} account "${clean}" → ${next.rootDirectory}`,
			'ok'
		);
		this.persist();
		toastStore.push(`Transfer account ${clean} created`, {
			description: `Chrooted to ${next.rootDirectory} (${input.protocol === 'sftp-chroot' ? 'SFTP/22' : 'FTPS Explicit TLS/21'}).`,
			tone: 'ok'
		});
		return { account: next, generatedPassword: null };
	}

	async toggleFtpAccountStatus(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const res = await toggleLiveSftpAccount(this.liveApiBase, id, this.liveNodeId());
			if (!res.ok || !res.account) {
				toastStore.push('Failed to update SFTP account', {
					description: res.message,
					tone: 'danger'
				});
				return;
			}
			const updated = res.account;
			this.updateActive((srv) => ({
				...srv,
				ftpAccounts: srv.ftpAccounts.map((a) => (a.id === id ? updated : a))
			}));
			toastStore.push(res.message, { tone: 'info' });
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			ftpAccounts: srv.ftpAccounts.map((a) =>
				a.id === id ? { ...a, status: a.status === 'active' ? 'locked' : 'active' } : a
			)
		}));
		this.persist();
		toastStore.push('SFTP/FTPS account status updated', { tone: 'info' });
	}

	async removeFtpAccount(id: string) {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const res = await deleteLiveSftpAccount(this.liveApiBase, id, this.liveNodeId());
			if (!res.ok) {
				toastStore.push('Failed to remove SFTP account', {
					description: res.message,
					tone: 'danger'
				});
				return;
			}
			this.updateActive((srv) => ({
				...srv,
				ftpAccounts: srv.ftpAccounts.filter((a) => a.id !== id)
			}));
			toastStore.push('SFTP/FTPS account removed', { description: res.message, tone: 'warn' });
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			ftpAccounts: srv.ftpAccounts.filter((a) => a.id !== id)
		}));
		this.persist();
		toastStore.push('SFTP/FTPS account removed', { tone: 'warn' });
	}

	// ==================== INBOUND DEPLOY WEBHOOKS (GITHUB ACTIONS / CI) ====================

	async createDeployWebhook(input: {
		name: string;
		source: DeployWebhook['source'];
		targetType: DeployWebhook['targetType'];
		targetName: string;
		branch: string;
	}): Promise<{ webhook: DeployWebhook; secret: string } | null> {
		if (!input.name.trim() || !input.targetName.trim()) return null;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const res = await createLiveDeployWebhook(this.liveApiBase, {
				name: input.name.trim(),
				source: input.source,
				targetType: input.targetType,
				targetName: input.targetName.trim(),
				branch: input.branch.trim() || 'main'
			});
			if (res) {
				this.servers = this.servers.map((srv) => ({
					...srv,
					deployWebhooks: [
						res.webhook,
						...srv.deployWebhooks.filter((w) => w.id !== res.webhook.id)
					]
				}));
				toastStore.push(`Signed HMAC webhook "${res.webhook.name}" persisted`, { tone: 'ok' });
				return res;
			}
			toastStore.push('Failed to create deploy webhook', { tone: 'danger' });
			return null;
		}
		return this.addDeployWebhook(input);
	}

	addDeployWebhook(input: {
		name: string;
		source: DeployWebhook['source'];
		targetType: DeployWebhook['targetType'];
		targetName: string;
		branch: string;
	}) {
		if (!input.name.trim() || !input.targetName.trim()) return null;
		const slug = input.name.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').slice(0, 20);
		const rand = Math.random().toString(16).slice(2, 10) + Math.random().toString(16).slice(2, 10);
		const secret = `whsec_${rand}`;
		const next: DeployWebhook = {
			id: `wh-${Date.now()}`,
			name: input.name.trim(),
			source: input.source,
			targetType: input.targetType,
			targetName: input.targetName.trim(),
			branch: input.branch.trim() || 'main',
			secretPrefix: `whsec_${rand.slice(0, 4)}...${rand.slice(-4)}`,
			endpointPath: `/api/v1/webhooks/deploy/${slug}-${rand.slice(0, 6)}`,
			verifyHmac: true,
			enabled: true,
			lastTriggered: 'Never',
			lastStatus: 'never',
			deliveries: []
		};
		this.updateActive((srv) => ({
			...srv,
			deployWebhooks: [next, ...srv.deployWebhooks]
		}));
		this.logActivity(
			this.activeServerId,
			'system',
			`Created ${input.source.toUpperCase()} deploy webhook "${next.name}" (${next.targetName})`,
			'ok'
		);
		this.persist();
		toastStore.push(`Deploy webhook "${next.name}" created`, { tone: 'ok' });
		return { webhook: next, secret };
	}

	toggleDeployWebhook(id: string) {
		this.updateActive((srv) => ({
			...srv,
			deployWebhooks: srv.deployWebhooks.map((w) =>
				w.id === id ? { ...w, enabled: !w.enabled } : w
			)
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			void toggleLiveDeployWebhook(base, id).then(async (ok) => {
				if (ok) {
					const fresh = await fetchLiveDeployWebhooks(base);
					if (fresh) {
						this.servers = this.servers.map((srv) => ({ ...srv, deployWebhooks: fresh }));
					}
				}
			});
		}
	}

	triggerDeployWebhookTest(id: string) {
		const target = this.deployWebhooks.find((w) => w.id === id);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			toastStore.push(`Executing live signed deploy test for "${target.name}"...`, { tone: 'info' });
			void testLiveDeployWebhook(base, id).then(async (res) => {
				const fresh = await fetchLiveDeployWebhooks(base);
				if (fresh) {
					this.servers = this.servers.map((srv) => ({ ...srv, deployWebhooks: fresh }));
				}
				if (res.ok && res.delivery) {
					toastStore.push(`Webhook "${target.name}" executed (HTTP ${res.delivery.httpStatus})`, {
						description: `${res.delivery.message} (${res.delivery.durationMs}ms)`,
						tone: res.delivery.httpStatus < 400 ? 'ok' : 'warn'
					});
				} else {
					toastStore.push(`Webhook test failed for "${target.name}"`, {
						description: res.message,
						tone: 'danger'
					});
				}
			});
			return;
		}
		const sha = Math.random().toString(16).slice(2, 9);
		const durationMs = 1200 + Math.floor(Math.random() * 2400);
		const delivery = {
			id: `del-${Date.now()}`,
			timestamp: `${nowFull()}:00`,
			source: `${target.source.toUpperCase()} Test Dispatch`,
			branch: target.branch,
			commitSha: sha,
			httpStatus: 200,
			durationMs,
			message: `HMAC-SHA256 verified · Deployed ${target.targetName} (${target.branch}@${sha}) cleanly`
		};
		this.updateActive((srv) => ({
			...srv,
			deployWebhooks: srv.deployWebhooks.map((w) =>
				w.id === id
					? {
							...w,
							lastTriggered: `Today, ${nowHHMM()}`,
							lastStatus: 'ok',
							deliveries: [delivery, ...w.deliveries].slice(0, 20)
						}
					: w
			)
		}));
		this.logActivity(
			this.activeServerId,
			'service',
			`Deploy webhook "${target.name}" executed (${target.branch}@${sha}, 200 OK)`,
			'ok'
		);
		this.persist();
		toastStore.push(`Webhook "${target.name}" deployed`, {
			description: `Commit ${sha} on ${target.branch} · 200 OK (${durationMs}ms)`,
			tone: 'ok'
		});
	}

	async rotateDeployWebhookSecret(id: string): Promise<string | null> {
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			const res = await rotateLiveDeployWebhookSecret(base, id);
			if (res?.ok && res.secret) {
				const fresh = await fetchLiveDeployWebhooks(base);
				if (fresh) {
					this.servers = this.servers.map((srv) => ({ ...srv, deployWebhooks: fresh }));
				}
				toastStore.push('HMAC signing secret rotated', {
					description: `New secret prefix: ${res.secretPrefix ?? res.secret.slice(0, 12)}`,
					tone: 'ok'
				});
				return res.secret;
			}
			toastStore.push('Failed to rotate HMAC signing secret', { tone: 'danger' });
			return null;
		}
		const rand = Math.random().toString(16).slice(2, 10) + Math.random().toString(16).slice(2, 10);
		const secret = `whsec_${rand}`;
		this.updateActive((srv) => ({
			...srv,
			deployWebhooks: srv.deployWebhooks.map((w) =>
				w.id === id ? { ...w, secretPrefix: `whsec_${rand.slice(0, 4)}...${rand.slice(-4)}` } : w
			)
		}));
		this.logActivity(this.activeServerId, 'security', 'Rotated HMAC signing secret for deploy webhook', 'ok');
		this.persist();
		toastStore.push('HMAC signing secret rotated', {
			description: `New secret prefix: whsec_${rand.slice(0, 4)}...${rand.slice(-4)}`,
			tone: 'ok'
		});
		return secret;
	}

	removeDeployWebhook(id: string) {
		this.updateActive((srv) => ({
			...srv,
			deployWebhooks: srv.deployWebhooks.filter((w) => w.id !== id)
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			void deleteLiveDeployWebhook(base, id).then((ok) => {
				if (ok) {
					this.servers = this.servers.map((srv) => ({
						...srv,
						deployWebhooks: srv.deployWebhooks.filter((w) => w.id !== id)
					}));
					toastStore.push('Deploy webhook removed from SQLite', { tone: 'info' });
				}
			});
			return;
		}
		toastStore.push('Deploy webhook removed', { tone: 'info' });
	}

	toggleAlertChannel(id: string) {
		const target = this.alertChannels.find((c) => c.id === id);
		const nextEnabled = target ? !target.enabled : true;
		this.updateActive((srv) => ({
			...srv,
			alertChannels: srv.alertChannels.map((c) => (c.id === id ? { ...c, enabled: !c.enabled } : c))
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			void toggleLiveAlertChannel(base, id, nextEnabled).then((updated) => {
				if (updated) {
					this.servers = this.servers.map((srv) => ({
						...srv,
						alertChannels: srv.alertChannels.map((c) => (c.id === id ? updated : c))
					}));
				}
			});
		}
	}

	testAlertChannel(id: string) {
		const target = this.alertChannels.find((c) => c.id === id);
		if (!target) return;
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			toastStore.push(`Dispatching live test alert to ${target.name}...`, { tone: 'info' });
			void testLiveAlertChannel(base, id).then(async (res) => {
				const fresh = await fetchLiveAlertChannels(base);
				if (fresh) {
					this.servers = this.servers.map((srv) => ({ ...srv, alertChannels: fresh }));
				}
				toastStore.push(
					res.ok ? `Test alert delivered to ${target.name}` : `Alert test failed (${target.name})`,
					{
						description: res.message,
						tone: res.ok ? 'ok' : 'danger'
					}
				);
			});
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			alertChannels: srv.alertChannels.map((c) =>
				c.id === id ? { ...c, lastTested: `Today, ${nowHHMM()}` } : c
			)
		}));
		this.persist();
		toastStore.push(`Test alert sent to ${target.name}`, {
			description: `Delivered via ${target.type.toUpperCase()} (${target.target})`,
			tone: 'ok'
		});
	}

	removeAlertChannel(id: string) {
		this.updateActive((srv) => ({
			...srv,
			alertChannels: srv.alertChannels.filter((c) => c.id !== id)
		}));
		this.persist();
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const base = this.liveApiBase;
			void deleteLiveAlertChannel(base, id).then((ok) => {
				if (ok) {
					this.servers = this.servers.map((srv) => ({
						...srv,
						alertChannels: srv.alertChannels.filter((c) => c.id !== id)
					}));
					toastStore.push('Alert channel removed from SQLite', { tone: 'info' });
				}
			});
			return;
		}
		toastStore.push('Alert channel removed', { tone: 'info' });
	}

	// ==================== SETTINGS & RESET ====================

	updateSettings(patch: Partial<PanelSettings>) {
		const nextPanelPort = patch.panelPort ?? this.settings.panelPort;
		const nextCustomerPort = patch.customerPortalPort ?? this.settings.customerPortalPort;
		if (nextPanelPort === nextCustomerPort) {
			toastStore.push('Admin & Customer Portal ports must be different', {
				description: 'Keep Admin vPanel (e.g. 8443) and Customer Hosting Portal (e.g. 2083) on separate ports for network isolation.',
				tone: 'warn'
			});
			return;
		}
		if (this.backendMode === 'live' && this.liveApiBase !== null) {
			const targetServerId = this.activeServerId;
			void updateLiveSettings(this.liveApiBase, patch, this.liveNodeId(targetServerId)).then(
				(res) => {
					if (!res.ok || !res.settings) {
						toastStore.push('Failed to save settings', {
							description: res.message,
							tone: 'danger'
						});
						return;
					}
					const saved = res.settings;
					this.updateServer(targetServerId, (srv) => ({
						...srv,
						settings: saved,
						system: { ...srv.system, hostname: saved.hostname }
					}));
					this.logActivity(targetServerId, 'system', 'Persisted host and panel settings', 'ok');
					toastStore.push('Settings persisted on server', {
						description: res.message,
						tone: 'ok'
					});
				}
			);
			return;
		}
		this.updateActive((srv) => ({
			...srv,
			settings: { ...srv.settings, ...patch },
			system: patch.hostname ? { ...srv.system, hostname: patch.hostname } : srv.system
		}));
		this.logActivity(this.activeServerId, 'system', 'Updated host and panel settings', 'info');
		this.persist();
		toastStore.push('Settings saved', { tone: 'ok' });
	}

	resetDemoState() {
		const fresh = createInitialPersistedState();
		this.servers = fresh.servers;
		this.activeServerId = fresh.activeServerId;
		this.clearAllLoadingFlags();
		if (typeof window !== 'undefined') {
			try {
				localStorage.removeItem(STORAGE_KEY);
			} catch {
				// ignore
			}
		}
		toastStore.push('Demo state reset', {
			description: 'All servers, plugins, and mock data restored.',
			tone: 'info'
		});
	}
}

export const panelStore = new PanelStore();
