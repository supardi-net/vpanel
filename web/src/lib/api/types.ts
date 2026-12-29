export type PluginCategory =
	| 'mail'
	| 'web'
	| 'database'
	| 'containers'
	| 'network'
	| 'backup'
	| 'security';

export type PluginInstallState =
	| 'available'
	| 'downloading'
	| 'installing'
	| 'installed'
	| 'updating'
	| 'uninstalling';

export type PluginIconKey =
	| 'mail'
	| 'globe'
	| 'database'
	| 'container'
	| 'network'
	| 'archive'
	| 'zap'
	| 'shield-alert';

export interface PluginPermissions {
	filesystem: string[];
	systemdUnits: string[];
	networkPorts: number[];
	osPackages: string[];
	requireRootHelper: boolean;
}

export interface PluginWidgetMetric {
	title: string;
	primaryValue: string;
	primaryLabel: string;
	secondaryValue: string;
	secondaryLabel: string;
	status: 'healthy' | 'warning' | 'idle';
}

export interface PluginResourceColumn {
	key: string;
	label: string;
	mono?: boolean;
}

export interface PluginResourceRow {
	id: string;
	status: 'active' | 'warning' | 'stopped';
	values: Record<string, string>;
}

export interface PluginFormField {
	key: string;
	label: string;
	placeholder?: string;
	type?: 'text' | 'email' | 'password' | 'select';
	required?: boolean;
	mono?: boolean;
	defaultValue?: string;
	options?: string[];
}

export interface PluginWorkspaceConfig {
	summaryStats: Array<{ label: string; value: string; hint: string }>;
	resourceTitle: string;
	addLabel: string;
	addPlaceholder: string;
	addFieldKey: string;
	addFormFields?: PluginFormField[];
	columns: PluginResourceColumn[];
	rows: PluginResourceRow[];
	quickConfig: Array<{ key: string; label: string; value: string; description: string }>;
}

export interface PluginManifest {
	id: string;
	name: string;
	shortName: string;
	tagline: string;
	description: string;
	version: string;
	latestVersion: string;
	author: string;
	verified: boolean;
	category: PluginCategory;
	icon: PluginIconKey;
	downloadSizeMb: number;
	installedSizeMb: number;
	memoryFootprintMb: number;
	status: PluginInstallState;
	enabled: boolean;
	progress: number;
	statusText?: string;
	installedAt?: string;
	permissions: PluginPermissions;
	widget: PluginWidgetMetric;
	workspace: PluginWorkspaceConfig;
}

export interface SystemSummary {
	hostname: string;
	os: string;
	kernel: string;
	arch: string;
	ipv4: string;
	ipv6: string;
	region: string;
	uptimeSeconds: number;
	coreVersion: string;
	coreBinaryMb: number;
	coreMemoryMb: number;
	cpuModel: string;
	cpuCores: number;
	totalMemoryGb: number;
	totalDiskGb: number;
	usedDiskGb: number;
}

export interface MetricSample {
	time: string;
	cpu: number;
	ram: number;
	netInMbps: number;
	netOutMbps: number;
}

export interface LiveMetrics {
	cpuPercent: number;
	ramPercent: number;
	ramUsedGb: number;
	diskPercent: number;
	diskUsedGb: number;
	netInMbps: number;
	netOutMbps: number;
	loadAvg: [number, number, number];
	history: MetricSample[];
}

export interface SystemService {
	name: string;
	description: string;
	status: 'active' | 'inactive' | 'failed';
	enabledAtBoot: boolean;
	memoryMb: number;
	cpuPercent: number;
	pid: number | null;
	uptime: string;
	managedByPlugin?: string;
	logs: string[];
}

export interface FileEntry {
	name: string;
	path: string;
	parent: string;
	type: 'dir' | 'file';
	sizeBytes: number;
	permissions: string;
	owner: string;
	modifiedAt: string;
	content?: string;
}

export interface CronJob {
	id: string;
	name: string;
	schedule: string;
	humanSchedule: string;
	command: string;
	user: string;
	enabled: boolean;
	lastRun: string;
	lastStatus: 'success' | 'failed' | 'never';
	nextRun: string;
}

export interface PanelUser {
	id: string;
	username: string;
	fullName: string;
	email: string;
	role: 'owner' | 'admin' | 'operator';
	shell: string;
	sudo: boolean;
	lastLogin: string;
	status: 'active' | 'locked';
}

export interface SshKey {
	id: string;
	label: string;
	username: string;
	algorithm: 'ssh-ed25519' | 'ssh-rsa' | 'ecdsa-sha2-nistp256';
	fingerprint: string;
	publicKey: string;
	addedAt: string;
	lastUsed: string;
}

export interface FirewallRule {
	id: string;
	port: string;
	protocol: 'tcp' | 'udp' | 'any';
	direction: 'in' | 'out';
	action: 'allow' | 'deny';
	source: string;
	comment: string;
	enabled: boolean;
	managedByPlugin?: string;
}

export interface PanelSettings {
	hostname: string;
	timezone: string;
	panelPort: number;
	registryUrl: string;
	registryChannel: 'stable' | 'beta';
	autoVerifySignatures: boolean;
	autoCleanPluginCache: boolean;
	firewallEnabled: boolean;
	defaultInboundPolicy: 'deny' | 'allow';
}

export interface ActivityEvent {
	id: string;
	timestamp: string;
	actor: string;
	category: 'plugin' | 'service' | 'security' | 'system';
	message: string;
	tone: 'ok' | 'info' | 'warn' | 'danger';
}

export type ServerConnectionMode = 'local' | 'mtls-agent' | 'ssh-tunnel';

export interface MailDomain {
	id: string;
	domain: string;
	defaultQuotaGb: number;
	maxMailboxes: number;
	rateLimitPerHour: number;
	catchAll: boolean;
	dkimSelector: string;
	dkimBits: 2048 | 4096;
	dkimPublicKey: string;
	dnsVerified: {
		mx: boolean;
		spf: boolean;
		dkim: boolean;
		dmarc: boolean;
	};
	status: 'active' | 'pending-dns';
	createdAt: string;
}

export interface MailMailbox {
	id: string;
	localPart: string;
	domain: string;
	address: string;
	usedMb: number;
	quotaGb: number;
	status: 'active' | 'suspended';
	createdAt: string;
}

export interface MailAlias {
	id: string;
	source: string;
	destination: string;
	domain: string;
	enabled: boolean;
}

export interface MailQueueItem {
	id: string;
	sender: string;
	recipient: string;
	sizeKb: number;
	status: 'deferred' | 'active' | 'hold';
	reason: string;
	queuedAt: string;
}

export interface MailAntiSpamConfig {
	preset: 'standard' | 'strict' | 'custom';
	rspamdEnabled: boolean;
	greylisting: boolean;
	clamavEnabled: boolean;
	addHeaderScore: number;
	rejectScore: number;
	allowlist: string[];
	blocklist: string[];
}

export interface MailSmtpConfig {
	enforceTls13: boolean;
	submissionPort587: boolean;
	smtpsPort465: boolean;
	imapsPort993: boolean;
	mtaStsEnabled: boolean;
	maxMessageSizeMb: number;
	globalRateLimitPerHour: number;
	relayEnabled: boolean;
	relayHost: string;
	relayPort: number;
	relayUsername: string;
}

export interface MailLogEntry {
	id: string;
	timestamp: string;
	service: 'postfix' | 'dovecot' | 'rspamd';
	level: 'info' | 'warn' | 'error';
	message: string;
}

export interface MailServerData {
	domains: MailDomain[];
	mailboxes: MailMailbox[];
	aliases: MailAlias[];
	queue: MailQueueItem[];
	antiSpam: MailAntiSpamConfig;
	smtp: MailSmtpConfig;
	logs: MailLogEntry[];
	spamBlockedPercent: number;
	sent24h: number;
}

export interface ServerNodeState {
	id: string;
	name: string;
	provider: string;
	status: 'online' | 'degraded' | 'offline';
	connectionMode: ServerConnectionMode;
	agentVersion: string;
	system: SystemSummary;
	metrics: LiveMetrics;
	plugins: PluginManifest[];
	mail: MailServerData;
	services: SystemService[];
	files: FileEntry[];
	cronJobs: CronJob[];
	users: PanelUser[];
	sshKeys: SshKey[];
	firewallRules: FirewallRule[];
	settings: PanelSettings;
	activities: ActivityEvent[];
}

export interface PersistedPanelState {
	activeServerId: string;
	servers: ServerNodeState[];
}
