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
	| 'layers'
	| 'users'
	| 'shield-alert'
	| 'activity'
	| 'git-branch';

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

export interface PluginReleaseInfo {
	version: string;
	sdkApi: number;
	backendBinary: string;
	uiBundleKb: number;
	downloadSizeMb: number;
	sha256Short: string;
	changelog: string[];
	addedPermissions?: {
		filesystem?: string[];
		systemdUnits?: string[];
		networkPorts?: number[];
	};
}

export interface PluginManifest {
	id: string;
	name: string;
	shortName: string;
	tagline: string;
	description: string;
	version: string;
	latestVersion: string;
	previousVersion?: string;
	sdkApi?: number;
	uiBundleKb?: number;
	pendingUpdate?: PluginReleaseInfo;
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
	lastExitCode?: number;
	lastDurationMs?: number;
	lastOutput?: string;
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
	twoFactorEnabled?: boolean;
	passkeyCount?: number;
}

export interface PanelSession {
	id: string;
	username: string;
	ip: string;
	location: string;
	device: string;
	createdAt: string;
	lastActive: string;
	current?: boolean;
}

export interface ApiToken {
	id: string;
	name: string;
	prefix: string;
	scopes: string[];
	createdAt: string;
	lastUsed: string;
	expiresAt: string;
}

export interface AuditLogEntry {
	id: string;
	timestamp: string;
	actor: string;
	sourceIp: string;
	category: 'security' | 'plugin' | 'service' | 'system' | 'auth';
	action: string;
	target: string;
	status: 'ok' | 'warn' | 'denied';
}

export interface OsPackageUpdate {
	id: string;
	pkg: string;
	currentVersion: string;
	candidateVersion: string;
	isSecurityCve: boolean;
	cveId?: string;
	sizeKb: number;
}

export interface SystemMailerConfig {
	mode: 'disabled' | 'external-smtp' | 'local-mail-plugin';
	providerPreset: 'resend' | 'ses' | 'postmark' | 'brevo' | 'custom';
	host: string;
	port: number;
	encryption: 'starttls' | 'tls';
	username: string;
	fromAddress: string;
	fromName: string;
	lastTested?: string;
}

export interface AlertChannel {
	id: string;
	name: string;
	type: 'telegram' | 'whatsapp' | 'slack' | 'discord' | 'webhook' | 'email';
	gateway?: 'meta-cloud' | 'waha' | 'fonnte';
	target: string;
	enabled: boolean;
	events: string[];
	lastTested?: string;
}

export interface FtpAccount {
	id: string;
	username: string;
	protocol: 'sftp-chroot' | 'ftps-tls';
	rootDirectory: string;
	access: 'read-write' | 'read-only';
	port: number;
	quotaGb: number;
	status: 'active' | 'locked';
	lastConnected: string;
}

export interface WebhookDelivery {
	id: string;
	timestamp: string;
	source: string;
	branch: string;
	commitSha: string;
	httpStatus: number;
	durationMs: number;
	message: string;
}

export interface DeployWebhook {
	id: string;
	name: string;
	source: 'github' | 'gitlab' | 'gitea' | 'custom';
	targetType: 'docker' | 'php-wordpress' | 'nginx' | 'script';
	targetName: string;
	branch: string;
	secretPrefix: string;
	endpointPath: string;
	verifyHmac: boolean;
	enabled: boolean;
	lastTriggered: string;
	lastStatus: 'ok' | 'failed' | 'never';
	deliveries: WebhookDelivery[];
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
	customerPortalPort: number;
	registryUrl: string;
	registryChannel: 'stable' | 'beta';
	autoVerifySignatures: boolean;
	autoCleanPluginCache: boolean;
	firewallEnabled: boolean;
	firewallBackend?: 'ufw' | 'nftables' | 'none' | string;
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
	mtaStsMode?: 'enforce' | 'testing' | 'none';
	mtaStsId?: string;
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
	encrypted?: boolean;
	totpEnabled?: boolean;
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
	postscreenEnabled?: boolean;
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

export interface RspamdLiveStats {
	connected: boolean;
	scanned: number;
	spam: number;
	ham: number;
	greylisted: number;
	rejected: number;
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
	rspamdStats?: RspamdLiveStats;
}

export interface NginxSite {
	id: string;
	domain: string;
	type: 'reverse-proxy' | 'static' | 'load-balancer' | 'php-fpm';
	managedBy?: string;
	upstream: string;
	ssl: {
		enabled: boolean;
		provider: 'letsencrypt' | 'custom' | 'none';
		expiresDays: number;
		forceHttps: boolean;
		hsts: boolean;
		http3: boolean;
		issuer?: string;
		tlsStatus?: 'valid' | 'expiring' | 'expired' | 'san-mismatch' | 'missing-cert' | 'disabled';
		tlsError?: string;
		matchedSan?: string;
		certPath?: string;
		checkedAt?: string;
	};
	security: {
		wafEnabled: boolean;
		rateLimitRps: number;
		securityHeaders: boolean;
		blockBadBots: boolean;
	};
	status: 'active' | 'paused';
	traffic24h: string;
	customDirectives: string;
	basicAuth?: {
		id: string;
		path: string;
		realm: string;
		username: string;
		htpasswdPath: string;
	}[];
	redirects?: {
		id: string;
		fromPath: string;
		toUrl: string;
		statusCode: number;
		preserveQuery: boolean;
	}[];
}

export interface NginxGlobalSecurity {
	preset: 'recommended' | 'strict-waf' | 'custom';
	http3Quic: boolean;
	brotliLevel: number;
	serverTokensOff: boolean;
	tlsMinVersion: '1.2' | '1.3';
	clientMaxBodyMb: number;
	defaultRateLimitRps: number;
}

export interface NginxLogEntry {
	id: string;
	timestamp: string;
	domain: string;
	status: number;
	method: string;
	path: string;
	ip: string;
	category: 'access' | 'waf' | 'error';
	note?: string;
}

export interface NginxData {
	sites: NginxSite[];
	globalSecurity: NginxGlobalSecurity;
	logs: NginxLogEntry[];
}

export interface PgDatabase {
	id: string;
	name: string;
	owner: string;
	encoding: string;
	sizeMb: number;
	connections: number;
	extensions: string[];
	lastBackup: string;
}

export interface PgRole {
	id: string;
	name: string;
	canLogin: boolean;
	superuser: boolean;
	createDb: boolean;
	connectionLimit: number;
	authMethod: 'scram-sha-256';
}

export interface PgHbaRule {
	id: string;
	type: 'local' | 'hostssl' | 'host';
	database: string;
	user: string;
	address: string;
	method: 'scram-sha-256' | 'reject';
	comment: string;
}

export interface PgBackupSnapshot {
	id: string;
	database: string;
	filename: string;
	sizeMb: number;
	format: 'custom' | 'sql.gz';
	createdAt: string;
}

export interface PgTuningConfig {
	preset: 'web-balanced' | 'oltp-high' | 'low-ram' | 'custom';
	sharedBuffersMb: number;
	effectiveCacheMb: number;
	workMemMb: number;
	maxConnections: number;
	sslRequired: boolean;
	listenAddress: '127.0.0.1' | '0.0.0.0';
	logMinDurationMs: number;
}

export interface PostgresData {
	version: string;
	databases: PgDatabase[];
	roles: PgRole[];
	hbaRules: PgHbaRule[];
	backups: PgBackupSnapshot[];
	tuning: PgTuningConfig;
}

export interface DockerContainer {
	id: string;
	name: string;
	image: string;
	stackName?: string;
	status: 'running' | 'exited' | 'restarting';
	ports: string;
	cpuPercent: number;
	memoryMb: number;
	memoryLimitMb: number;
	restartPolicy: 'unless-stopped' | 'always' | 'no';
	readOnlyRootFs: boolean;
	nonRootUser: boolean;
	envVars: Array<{ key: string; value: string; secret?: boolean }>;
	logs: string[];
}

export interface DockerStack {
	id: string;
	name: string;
	status: 'running' | 'partial' | 'stopped';
	servicesCount: number;
	updatedAt: string;
	composeYaml: string;
	sourcePath?: string;
}

export interface DockerImageCve {
	id: string;
	pkg: string;
	installedVersion: string;
	fixedVersion: string;
	severity: 'critical' | 'high' | 'medium';
	title: string;
}

export interface DockerImageScan {
	scannedAt: string;
	scanner: 'trivy';
	critical: number;
	high: number;
	medium: number;
	low: number;
	runsAsRoot: boolean;
	usesLatestTag: boolean;
	leakedSecrets: number;
	signedCosign: boolean;
	recommendedTag?: string;
	cves: DockerImageCve[];
}

export interface DockerImage {
	id: string;
	repository: string;
	tag: string;
	sizeMb: number;
	inUse: boolean;
	createdAt: string;
	scan?: DockerImageScan;
}

export interface DockerVolume {
	name: string;
	driver: string;
	sizeMb: number;
	inUse: boolean;
}

export interface DockerSecurityConfig {
	liveRestore: boolean;
	blockPrivileged: boolean;
	iccDisabled: boolean;
	noNewPrivilegesDefault: boolean;
	logMaxSizeMb: number;
	logMaxFiles: number;
}

export interface DockerData {
	engineVersion: string;
	containers: DockerContainer[];
	stacks: DockerStack[];
	images: DockerImage[];
	volumes: DockerVolume[];
	security: DockerSecurityConfig;
}

export interface DnsRecord {
	id: string;
	type: 'A' | 'AAAA' | 'CNAME' | 'MX' | 'TXT' | 'SRV' | 'CAA' | 'NS';
	name: string;
	content: string;
	ttl: number;
	priority?: number;
}

export interface DnsZone {
	id: string;
	domain: string;
	dnssecEnabled: boolean;
	dsRecord: string;
	serial: string;
	records: DnsRecord[];
}

export interface PowerDnsConfig {
	primaryNs: string;
	secondaryNs: string;
	defaultTtl: number;
	axfrAllowedIps: string[];
	dnssecAlgorithm: 'ECDSAP256SHA256' | 'ED25519';
}

export interface PowerDnsData {
	zones: DnsZone[];
	config: PowerDnsConfig;
}

export interface BackupPolicy {
	id: string;
	name: string;
	sources: string;
	targetId: string;
	schedule: string;
	retentionDaily: number;
	retentionWeekly: number;
	enabled: boolean;
	lastRun: string;
	lastSizeMb: number;
}

export interface BackupSnapshot {
	id: string;
	shortId: string;
	policyName: string;
	targetName: string;
	sizeMb: number;
	dedupSavedPercent: number;
	createdAt: string;
}

export interface BackupTarget {
	id: string;
	name: string;
	provider: 'local' | 'cloudflare-r2' | 'aws-s3' | 'backblaze-b2' | 'sftp';
	endpoint: string;
	bucket: string;
	status: 'connected' | 'error';
	encrypted: boolean;
}

export interface S3BackupData {
	policies: BackupPolicy[];
	snapshots: BackupSnapshot[];
	targets: BackupTarget[];
	encryptionFingerprint: string;
	lastIntegrityCheck: string;
}

export interface RedisAclUser {
	id: string;
	username: string;
	keyPattern: string;
	permissions: string;
	enabled: boolean;
	connections: number;
}

export interface RedisSlowlogEntry {
	id: string;
	timestamp: string;
	durationMs: number;
	command: string;
	client: string;
}

export interface RedisData {
	version: string;
	memoryUsedMb: number;
	maxMemoryMb: number;
	evictionPolicy: 'allkeys-lru' | 'volatile-lru' | 'noeviction' | 'allkeys-lfu';
	hitRatioPercent: number;
	totalKeys: number;
	persistenceMode: 'none' | 'rdb' | 'aof-everysec';
	disableDefaultUser: boolean;
	bindLocalhostOnly: boolean;
	aclUsers: RedisAclUser[];
	slowlog: RedisSlowlogEntry[];
}

export interface Fail2BanJail {
	id: string;
	name: string;
	service: string;
	enabled: boolean;
	maxRetry: number;
	findTimeMins: number;
	banTimeMins: number;
	currentlyBanned: number;
	totalBanned24h: number;
}

export interface Fail2BanBan {
	id: string;
	ip: string;
	jail: string;
	attempts: number;
	bannedAt: string;
	expiresIn: string;
	country: string;
}

export interface Fail2BanData {
	backend: 'nftables' | 'ufw';
	preset: 'standard' | 'aggressive' | 'paranoid' | 'custom';
	recidiveEnabled: boolean;
	jails: Fail2BanJail[];
	bannedIps: Fail2BanBan[];
	ignoreIps: string[];
	logs: Array<{ id: string; timestamp: string; action: 'BAN' | 'UNBAN'; jail: string; ip: string }>;
}

export interface HostSecurityConfig {
	sshPasswordAuthDisabled: boolean;
	sshRootLoginDisabled: boolean;
	sshPort: number;
	unattendedSecurityUpdates: boolean;
	kernelSysctlHardened: boolean;
	panelTwoFactorRequired: boolean;
	panelSessionTimeoutMins: number;
	panelIpAllowlist: string[];
	lastAuditAt: string;
}

export interface SecurityAuditCheck {
	id: string;
	category: 'os-ssh' | 'panel-auth' | 'network' | 'plugins' | 'backup';
	standard: string;
	title: string;
	description: string;
	severity: 'critical' | 'high' | 'medium';
	passed: boolean;
	fixLabel?: string;
	fixHref?: string;
	autoFixable?: boolean;
}

export interface MariaDbDatabase {
	id: string;
	name: string;
	charset: string;
	sizeMb: number;
	tablesCount: number;
	assignedUser: string;
	lastBackup: string;
}

export interface MariaDbUser {
	id: string;
	username: string;
	host: '127.0.0.1' | 'localhost' | '%';
	database: string;
	privileges: 'app-crud' | 'read-only' | 'full-owner';
}

export interface MariaDbData {
	version: string;
	bindLocalhostOnly: boolean;
	requireTls: boolean;
	innodbBufferPoolMb: number;
	preset: 'wp-shared' | 'woocommerce' | 'dedicated-db';
	databases: MariaDbDatabase[];
	users: MariaDbUser[];
	slowQueries: Array<{ id: string; timestamp: string; durationSec: number; db: string; sql: string }>;
}

export interface PhpWpSite {
	id: string;
	domain: string;
	type: 'wordpress' | 'laravel' | 'php-custom';
	phpVersion: '8.2' | '8.3' | '8.4';
	wpVersion?: string;
	databaseName: string;
	cacheMode: 'lscache' | 'fastcgi-cache' | 'off';
	sslEnabled: boolean;
	hardened: {
		xmlRpcDisabled: boolean;
		fileEditDisabled: boolean;
		blockPhpInUploads: boolean;
		autoSecurityUpdates: boolean;
	};
	stagingDomain?: string;
	status: 'active' | 'maintenance';
}

export interface PhpRuntimeVersion {
	version: '8.2' | '8.3' | '8.4';
	installed: boolean;
	memoryLimitMb: number;
	uploadMaxMb: number;
	opcacheEnabled: boolean;
	extensions: string[];
	activePools: number;
}

export interface PhpWordPressData {
	sites: PhpWpSite[];
	runtimes: PhpRuntimeVersion[];
}

export interface HostingPackageFeatures {
	sshAccess: boolean;
	wpStaging: boolean;
	gitWebhooks: boolean;
	redisCache: boolean;
	cronJobs: boolean;
	webmailSso: boolean;
}

export interface HostingPackage {
	id: string;
	name: string;
	diskQuotaGb: number;
	bandwidthGb: number;
	maxInodes: number;
	maxDomains: number;
	maxDatabases: number;
	maxMailboxes: number;
	cpuCoresLimit: number;
	ramLimitGb: number;
	features: HostingPackageFeatures;
}

export interface HostingTenant {
	id: string;
	username: string;
	ownerEmail: string;
	primaryDomain: string;
	addonDomains: string[];
	packageId: string;
	diskUsedGb: number;
	bandwidthUsedGb: number;
	inodesUsed: number;
	domainsCount: number;
	databasesCount: number;
	mailboxesCount: number;
	status: 'active' | 'suspended';
	suspendReason?: string;
	isReseller?: boolean;
	resellerMaxAccounts?: number;
	isolatedCgroup: boolean;
	lastBackupArchive?: string;
	createdAt: string;
}

export interface HostingBillingLog {
	id: string;
	timestamp: string;
	provider: string;
	action: string;
	account: string;
	status: 'ok' | 'error';
}

export interface HostingTenantsData {
	packages: HostingPackage[];
	tenants: HostingTenant[];
	cgroupIsolationDefault: boolean;
	billingWebhookUrl: string;
	provisioningApiKeyPrefix: string;
	billingLogs: HostingBillingLog[];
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
	nginx: NginxData;
	postgres: PostgresData;
	docker: DockerData;
	powerdns: PowerDnsData;
	backup: S3BackupData;
	redis: RedisData;
	fail2ban: Fail2BanData;
	mariadb: MariaDbData;
	phpWp: PhpWordPressData;
	hosting: HostingTenantsData;
	services: SystemService[];
	files: FileEntry[];
	cronJobs: CronJob[];
	users: PanelUser[];
	sshKeys: SshKey[];
	firewallRules: FirewallRule[];
	security: HostSecurityConfig;
	sessions: PanelSession[];
	apiTokens: ApiToken[];
	auditLogs: AuditLogEntry[];
	osUpdates: OsPackageUpdate[];
	alertChannels: AlertChannel[];
	mailer: SystemMailerConfig;
	ftpAccounts: FtpAccount[];
	deployWebhooks: DeployWebhook[];
	settings: PanelSettings;
	activities: ActivityEvent[];
}

export interface PersistedPanelState {
	activeServerId: string;
	servers: ServerNodeState[];
}
