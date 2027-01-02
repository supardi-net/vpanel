import type {
	ActivityEvent,
	AlertChannel,
	ApiToken,
	AuditLogEntry,
	CronJob,
	DeployWebhook,
	DockerData,
	Fail2BanData,
	FileEntry,
	FirewallRule,
	FtpAccount,
	HostSecurityConfig,
	HostingTenantsData,
	MailServerData,
	MariaDbData,
	MetricSample,
	NginxData,
	OsPackageUpdate,
	PanelSession,
	PanelSettings,
	PanelUser,
	PersistedPanelState,
	PhpWordPressData,
	PluginManifest,
	PostgresData,
	PowerDnsData,
	RedisData,
	S3BackupData,
	ServerNodeState,
	SshKey,
	SystemMailerConfig,
	SystemService,
	SystemSummary
} from './types';

export const INITIAL_SYSTEM_SUMMARY: SystemSummary = {
	hostname: 'vps-jkt-01.vpanel.dev',
	os: 'Ubuntu 24.04.2 LTS',
	kernel: '6.8.0-51-generic',
	arch: 'x86_64',
	ipv4: '103.184.210.42',
	ipv6: '2400:8901::f03c:93ff:fe18:4a21',
	region: 'Jakarta (id-jkt-1)',
	uptimeSeconds: 1_578_420, // 18d 6h 27m
	coreVersion: '0.1.0-webui',
	coreBinaryMb: 9.4,
	coreMemoryMb: 14.2,
	cpuModel: 'AMD EPYC 7763 4 vCPU',
	cpuCores: 4,
	totalMemoryGb: 8,
	totalDiskGb: 160,
	usedDiskGb: 34.8
};

export const INITIAL_METRIC_HISTORY: MetricSample[] = [
	{ time: '11:36', cpu: 18, ram: 34, netInMbps: 12.4, netOutMbps: 24.1 },
	{ time: '11:37', cpu: 22, ram: 35, netInMbps: 15.1, netOutMbps: 28.4 },
	{ time: '11:38', cpu: 27, ram: 35, netInMbps: 18.8, netOutMbps: 34.2 },
	{ time: '11:39', cpu: 21, ram: 36, netInMbps: 14.3, netOutMbps: 26.8 },
	{ time: '11:40', cpu: 19, ram: 35, netInMbps: 11.7, netOutMbps: 21.0 },
	{ time: '11:41', cpu: 25, ram: 36, netInMbps: 16.5, netOutMbps: 30.5 },
	{ time: '11:42', cpu: 31, ram: 37, netInMbps: 22.9, netOutMbps: 41.2 },
	{ time: '11:43', cpu: 26, ram: 36, netInMbps: 17.4, netOutMbps: 33.7 },
	{ time: '11:44', cpu: 23, ram: 36, netInMbps: 15.0, netOutMbps: 29.4 },
	{ time: '11:45', cpu: 20, ram: 35, netInMbps: 13.2, netOutMbps: 25.1 },
	{ time: '11:46', cpu: 24, ram: 36, netInMbps: 16.8, netOutMbps: 31.0 },
	{ time: '11:47', cpu: 22, ram: 36, netInMbps: 14.9, netOutMbps: 27.6 }
];

export const INITIAL_PLUGINS: PluginManifest[] = [
	{
		id: 'mail-suite',
		name: 'Mail Server Suite',
		shortName: 'Mail Server',
		tagline: 'Postfix, Dovecot, Rspamd, DKIM/SPF & full mailbox management.',
		description:
			'Add production-ready email hosting to your VPS on demand. Includes SMTP/IMAP TLS, automatic DKIM key generation, SPF/DMARC DNS helper, Rspamd anti-spam filtering, and per-domain mailbox quotas.',
		version: '1.4.2',
		latestVersion: '1.5.0',
		sdkApi: 1,
		uiBundleKb: 48,
		pendingUpdate: {
			version: '1.5.0',
			sdkApi: 1,
			backendBinary: 'bin/vpanel-maild',
			uiBundleKb: 52,
			downloadSizeMb: 18.8,
			sha256Short: '9c4e81f2a0d7...b31e',
			changelog: [
				'Added ManageSieve (port 4190) vacation & server-side filter rules in Mailbox UI.',
				'Added live Rspamd Bayes learning stats inside Anti-Spam workspace.',
				'Hardened DKIM key rotation with zero-downtime dual-selector overlap.'
			],
			addedPermissions: {
				filesystem: ['/var/lib/rspamd'],
				networkPorts: [4190]
			}
		},
		author: 'vPanel Official',
		verified: true,
		category: 'mail',
		icon: 'mail',
		downloadSizeMb: 18.4,
		installedSizeMb: 64.0,
		memoryFootprintMb: 185,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/postfix', '/etc/dovecot', '/var/mail/vhosts'],
			systemdUnits: ['postfix.service', 'dovecot.service', 'rspamd.service'],
			networkPorts: [25, 465, 587, 993],
			osPackages: ['postfix', 'dovecot-imapd', 'dovecot-lmtpd', 'rspamd'],
			requireRootHelper: true
		},
		widget: {
			title: 'Mail Server',
			primaryValue: '1,284',
			primaryLabel: 'Emails sent (24h)',
			secondaryValue: '0',
			secondaryLabel: 'Deferred queue',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Active Domains', value: '2', hint: 'DKIM & SPF valid' },
				{ label: 'Mailboxes', value: '6', hint: '4.1 GB used' },
				{ label: 'Spam Blocked', value: '98.4%', hint: 'Rspamd active' },
				{ label: 'Mail Queue', value: '0', hint: 'SMTP healthy' }
			],
			resourceTitle: 'Mail Domains & Mailboxes',
			addLabel: 'Add Mailbox',
			addPlaceholder: 'support@vpanel.dev',
			addFieldKey: 'address',
			addFormFields: [
				{
					key: 'address',
					label: 'Mailbox Address',
					placeholder: 'support@vpanel.dev',
					type: 'email',
					required: true,
					mono: true
				},
				{
					key: 'domain',
					label: 'Domain',
					type: 'select',
					defaultValue: 'vpanel.dev',
					options: ['vpanel.dev', 'acme.id'],
					mono: true
				},
				{
					key: 'quota',
					label: 'Mailbox Quota',
					type: 'select',
					defaultValue: '0 MB / 5 GB',
					options: ['0 MB / 2 GB', '0 MB / 5 GB', '0 MB / 10 GB', '0 MB / Unlimited']
				},
				{
					key: 'password',
					label: 'Initial Password',
					type: 'password',
					placeholder: '••••••••••••',
					required: true
				},
				{
					key: 'dkim',
					label: 'DKIM & TLS Policy',
					type: 'select',
					defaultValue: '2048-bit Verified',
					options: ['2048-bit Verified', '4096-bit Strict TLS']
				}
			],
			columns: [
				{ key: 'address', label: 'Mailbox', mono: true },
				{ key: 'domain', label: 'Domain', mono: true },
				{ key: 'quota', label: 'Quota' },
				{ key: 'dkim', label: 'DKIM / TLS' }
			],
			rows: [
				{
					id: 'mb-1',
					status: 'active',
					values: {
						address: 'admin@vpanel.dev',
						domain: 'vpanel.dev',
						quota: '1.2 GB / 5 GB',
						dkim: '2048-bit Verified'
					}
				},
				{
					id: 'mb-2',
					status: 'active',
					values: {
						address: 'noreply@vpanel.dev',
						domain: 'vpanel.dev',
						quota: '180 MB / 2 GB',
						dkim: '2048-bit Verified'
					}
				},
				{
					id: 'mb-3',
					status: 'active',
					values: {
						address: 'billing@acme.id',
						domain: 'acme.id',
						quota: '840 MB / 5 GB',
						dkim: '2048-bit Verified'
					}
				}
			],
			quickConfig: [
				{
					key: 'smtp_tls',
					label: 'Force STARTTLS (Port 587)',
					value: 'Enabled',
					description: 'Require TLS 1.3 encryption for outbound SMTP submission.'
				},
				{
					key: 'rspamd_reject',
					label: 'Rspamd Reject Score',
					value: '15.0',
					description: 'Spam score threshold for automatic rejection.'
				}
			]
		}
	},
	{
		id: 'nginx-proxy',
		name: 'Nginx & Auto-SSL',
		shortName: 'Web / Nginx',
		tagline: 'Reverse proxy, Virtual Hosts, HTTP/3, & automated Let’s Encrypt SSL.',
		description:
			'Manage domains, reverse proxies to local services/containers, rate limiting, gzip/brotli, and automated ACME TLS certificate issuance and renewal without manually editing server blocks.',
		version: '1.3.0',
		latestVersion: '1.4.0',
		sdkApi: 1,
		uiBundleKb: 38,
		pendingUpdate: {
			version: '1.4.0',
			sdkApi: 1,
			backendBinary: 'bin/vpanel-nginxd',
			uiBundleKb: 41,
			downloadSizeMb: 7.1,
			sha256Short: '4a7b29c1e5f0...7d82',
			changelog: [
				'Added HTTP/3 QUIC 0-RTT toggle per site inside Nginx SSL tab.',
				'Improved automated ACME renewal retry backoff & DNS-01 diagnostics.',
				'Reduced UI ES module bundle size by 14% with shared theme tokens.'
			]
		},
		author: 'vPanel Official',
		verified: true,
		category: 'web',
		icon: 'globe',
		downloadSizeMb: 6.8,
		installedSizeMb: 22.0,
		memoryFootprintMb: 28,
		status: 'installed',
		enabled: true,
		progress: 100,
		installedAt: '2026-12-18 09:14',
		permissions: {
			filesystem: ['/etc/nginx/sites-enabled', '/var/lib/vpanel/acme'],
			systemdUnits: ['nginx.service'],
			networkPorts: [80, 443],
			osPackages: ['nginx-full'],
			requireRootHelper: true
		},
		widget: {
			title: 'Nginx Proxy',
			primaryValue: '4 Sites',
			primaryLabel: 'SSL active (A+)',
			secondaryValue: '342 req/s',
			secondaryLabel: 'Current traffic',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Virtual Hosts', value: '4', hint: 'All SSL active' },
				{ label: 'Requests / min', value: '20.5k', hint: '0.02% 5xx rate' },
				{ label: 'HTTP/3 QUIC', value: 'Active', hint: 'TLS 1.3' },
				{ label: 'Cert Renewal', value: '62 days', hint: 'Auto-renew enabled' }
			],
			resourceTitle: 'Virtual Hosts & Reverse Proxies',
			addLabel: 'Add Site',
			addPlaceholder: 'api.example.com',
			addFieldKey: 'domain',
			addFormFields: [
				{
					key: 'domain',
					label: 'Domain Name',
					placeholder: 'api.example.com',
					required: true,
					mono: true
				},
				{
					key: 'upstream',
					label: 'Upstream / Document Root',
					placeholder: '127.0.0.1:3000 or /var/www/site',
					defaultValue: '127.0.0.1:3000',
					required: true,
					mono: true
				},
				{
					key: 'ssl',
					label: 'TLS / SSL Certificate',
					type: 'select',
					defaultValue: "Let's Encrypt (90d)",
					options: ["Let's Encrypt (90d)", 'Self-Signed TLS', 'HTTP Only']
				},
				{
					key: 'traffic',
					label: 'Rate Limit Profile',
					type: 'select',
					defaultValue: '0 B (Standard)',
					options: ['0 B (Standard)', '0 B (API Strict)', '0 B (Static CDN)']
				}
			],
			columns: [
				{ key: 'domain', label: 'Domain', mono: true },
				{ key: 'upstream', label: 'Upstream Target', mono: true },
				{ key: 'ssl', label: 'TLS Certificate' },
				{ key: 'traffic', label: '24h Traffic' }
			],
			rows: [
				{
					id: 'vh-1',
					status: 'active',
					values: {
						domain: 'app.vpanel.dev',
						upstream: '127.0.0.1:3000',
						ssl: "Let's Encrypt (62d)",
						traffic: '4.8 GB'
					}
				},
				{
					id: 'vh-2',
					status: 'active',
					values: {
						domain: 'api.vpanel.dev',
						upstream: '127.0.0.1:8080',
						ssl: "Let's Encrypt (62d)",
						traffic: '11.2 GB'
					}
				},
				{
					id: 'vh-3',
					status: 'active',
					values: {
						domain: 'docs.vpanel.dev',
						upstream: '/var/www/docs',
						ssl: "Let's Encrypt (48d)",
						traffic: '890 MB'
					}
				}
			],
			quickConfig: [
				{
					key: 'brotli',
					label: 'Brotli & Gzip Compression',
					value: 'Enabled (Level 5)',
					description: 'Automatic compression for HTML, JSON, CSS, and JS responses.'
				},
				{
					key: 'hsts',
					label: 'HSTS & Force HTTPS',
					value: 'Enabled',
					description: 'Automatically redirect all port 80 HTTP traffic to HTTPS.'
				}
			]
		}
	},
	{
		id: 'postgres-db',
		name: 'PostgreSQL Studio',
		shortName: 'PostgreSQL',
		tagline: 'PostgreSQL 17 engine, database/role management, & scheduled dumps.',
		description:
			'Install and tune PostgreSQL automatically based on your VPS RAM. Supports database/role provisioning, pg_hba access restrictions, and one-click SQL snapshots.',
		version: '2.1.0',
		latestVersion: '2.1.0',
		author: 'vPanel Official',
		verified: true,
		category: 'database',
		icon: 'database',
		downloadSizeMb: 14.2,
		installedSizeMb: 88.0,
		memoryFootprintMb: 210,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/postgresql', '/var/lib/postgresql'],
			systemdUnits: ['postgresql.service'],
			networkPorts: [5432],
			osPackages: ['postgresql-17', 'postgresql-client-17'],
			requireRootHelper: true
		},
		widget: {
			title: 'PostgreSQL 17',
			primaryValue: '3 DBs',
			primaryLabel: '18 active conns',
			secondaryValue: '1.4 GB',
			secondaryLabel: 'Total data size',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Engine', value: 'PG 17.2', hint: 'Local Unix + TLS' },
				{ label: 'Databases', value: '3', hint: '1.4 GB total' },
				{ label: 'Active Conns', value: '18 / 100', hint: 'Pool healthy' },
				{ label: 'Cache Hit', value: '99.2%', hint: 'shared_buffers 2GB' }
			],
			resourceTitle: 'Databases & Owners',
			addLabel: 'Create Database',
			addPlaceholder: 'analytics_prod',
			addFieldKey: 'database',
			addFormFields: [
				{
					key: 'database',
					label: 'Database Name',
					placeholder: 'analytics_prod',
					required: true,
					mono: true
				},
				{
					key: 'owner',
					label: 'Owner Role',
					placeholder: 'app_user',
					defaultValue: 'app_user',
					required: true,
					mono: true
				},
				{
					key: 'encoding',
					label: 'Character Encoding',
					type: 'select',
					defaultValue: 'UTF8',
					options: ['UTF8', 'SQL_ASCII']
				},
				{
					key: 'size',
					label: 'Initial Size',
					type: 'select',
					defaultValue: '8 MB',
					options: ['8 MB']
				}
			],
			columns: [
				{ key: 'database', label: 'Database', mono: true },
				{ key: 'owner', label: 'Owner Role', mono: true },
				{ key: 'size', label: 'Size' },
				{ key: 'encoding', label: 'Encoding' }
			],
			rows: [
				{
					id: 'pg-1',
					status: 'active',
					values: {
						database: 'saas_production',
						owner: 'saas_app',
						size: '940 MB',
						encoding: 'UTF8'
					}
				},
				{
					id: 'pg-2',
					status: 'active',
					values: {
						database: 'billing_ledger',
						owner: 'billing_svc',
						size: '380 MB',
						encoding: 'UTF8'
					}
				}
			],
			quickConfig: [
				{
					key: 'shared_buffers',
					label: 'Shared Buffers',
					value: '2048 MB',
					description: 'Auto-tuned to 25% of total system RAM (8 GB).'
				},
				{
					key: 'remote_access',
					label: 'Listen Address',
					value: '127.0.0.1 only',
					description: 'Accept local connections only by default for security.'
				}
			]
		}
	},
	{
		id: 'docker-engine',
		name: 'Docker & Compose',
		shortName: 'Docker',
		tagline: 'Manage containers, Compose stacks, images, volumes, & live logs.',
		description:
			'Add full container orchestration to vPanel only on servers that need it. Supports Compose YAML deployments, automated image pruning, and per-container resource metrics.',
		version: '1.8.1',
		latestVersion: '1.8.1',
		author: 'vPanel Official',
		verified: true,
		category: 'containers',
		icon: 'container',
		downloadSizeMb: 24.6,
		installedSizeMb: 140.0,
		memoryFootprintMb: 96,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/var/lib/docker', '/etc/docker', '/srv/stacks'],
			systemdUnits: ['docker.service', 'containerd.service'],
			networkPorts: [],
			osPackages: ['docker-ce', 'docker-compose-plugin'],
			requireRootHelper: true
		},
		widget: {
			title: 'Docker Engine',
			primaryValue: '5 Running',
			primaryLabel: '2 Compose stacks',
			secondaryValue: '3.2 GB',
			secondaryLabel: 'Image storage',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Containers', value: '5 / 6', hint: '5 running, 1 stopped' },
				{ label: 'Compose Stacks', value: '2', hint: 'Healthy' },
				{ label: 'Images', value: '9', hint: '3.2 GB disk' },
				{ label: 'Volumes', value: '7', hint: '1.1 GB data' }
			],
			resourceTitle: 'Containers',
			addLabel: 'Deploy Container',
			addPlaceholder: 'umami-analytics',
			addFieldKey: 'container',
			addFormFields: [
				{
					key: 'container',
					label: 'Container Name',
					placeholder: 'umami-analytics',
					required: true,
					mono: true
				},
				{
					key: 'image',
					label: 'Docker Image',
					placeholder: 'ghcr.io/umami-software/umami:latest',
					defaultValue: 'ghcr.io/vpanel/app:latest',
					required: true,
					mono: true
				},
				{
					key: 'ports',
					label: 'Port Mapping',
					placeholder: '127.0.0.1:3001->3000',
					defaultValue: 'internal',
					mono: true
				},
				{
					key: 'usage',
					label: 'Memory Limit',
					type: 'select',
					defaultValue: '0.2% / 64 MB',
					options: ['0.2% / 64 MB', '0.5% / 256 MB', '1.0% / 512 MB']
				}
			],
			columns: [
				{ key: 'container', label: 'Container', mono: true },
				{ key: 'image', label: 'Image', mono: true },
				{ key: 'ports', label: 'Ports', mono: true },
				{ key: 'usage', label: 'CPU / RAM' }
			],
			rows: [
				{
					id: 'dk-1',
					status: 'active',
					values: {
						container: 'api-gateway',
						image: 'ghcr.io/acme/api:2.4',
						ports: '127.0.0.1:8080->8080',
						usage: '3.2% / 142 MB'
					}
				},
				{
					id: 'dk-2',
					status: 'active',
					values: {
						container: 'worker-queue',
						image: 'ghcr.io/acme/worker:2.4',
						ports: 'internal',
						usage: '1.8% / 96 MB'
					}
				}
			],
			quickConfig: [
				{
					key: 'log_driver',
					label: 'Default Log Rotation',
					value: 'json-file (10m x 3)',
					description: 'Prevents container logs from filling up VPS disk space.'
				}
			]
		}
	},
	{
		id: 'powerdns',
		name: 'PowerDNS Authoritative',
		shortName: 'DNS Server',
		tagline: 'Authoritative DNS server, zone record editor, & DNSSEC signing.',
		description:
			'Host authoritative DNS zones directly on your VPS with full support for A, AAAA, CNAME, MX, TXT, SRV, CAA records, and automated DNSSEC signing.',
		version: '1.1.0',
		latestVersion: '1.1.0',
		author: 'vPanel Official',
		verified: true,
		category: 'network',
		icon: 'network',
		downloadSizeMb: 9.1,
		installedSizeMb: 34.0,
		memoryFootprintMb: 42,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/powerdns'],
			systemdUnits: ['pdns.service'],
			networkPorts: [53],
			osPackages: ['pdns-server', 'pdns-backend-sqlite3'],
			requireRootHelper: true
		},
		widget: {
			title: 'PowerDNS',
			primaryValue: '3 Zones',
			primaryLabel: '42 active records',
			secondaryValue: '0.8 ms',
			secondaryLabel: 'Avg lookup',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'DNS Zones', value: '3', hint: 'DNSSEC enabled' },
				{ label: 'Total Records', value: '42', hint: 'A/MX/TXT/CNAME' },
				{ label: 'Queries / min', value: '4.1k', hint: '94% cache hit' },
				{ label: 'Nameservers', value: '2', hint: 'ns1 & ns2 synced' }
			],
			resourceTitle: 'DNS Zones',
			addLabel: 'Add Zone',
			addPlaceholder: 'example.com',
			addFieldKey: 'zone',
			addFormFields: [
				{
					key: 'zone',
					label: 'Zone Domain',
					placeholder: 'example.com',
					required: true,
					mono: true
				},
				{
					key: 'dnssec',
					label: 'DNSSEC Signing',
					type: 'select',
					defaultValue: 'Signed (ECDSA)',
					options: ['Signed (ECDSA)', 'Unsigned']
				},
				{
					key: 'records',
					label: 'Initial Template',
					type: 'select',
					defaultValue: '4 records (NS/SOA/A)',
					options: ['4 records (NS/SOA/A)', '8 records (Web + Mail)']
				},
				{
					key: 'serial',
					label: 'SOA Serial',
					defaultValue: '2026122901',
					mono: true
				}
			],
			columns: [
				{ key: 'zone', label: 'Zone Domain', mono: true },
				{ key: 'records', label: 'Records' },
				{ key: 'dnssec', label: 'DNSSEC' },
				{ key: 'serial', label: 'SOA Serial', mono: true }
			],
			rows: [
				{
					id: 'dns-1',
					status: 'active',
					values: {
						zone: 'vpanel.dev',
						records: '18 records',
						dnssec: 'Signed (ECDSA)',
						serial: '2026122901'
					}
				},
				{
					id: 'dns-2',
					status: 'active',
					values: {
						zone: 'acme.id',
						records: '14 records',
						dnssec: 'Signed (ECDSA)',
						serial: '2026122403'
					}
				}
			],
			quickConfig: [
				{
					key: 'default_ttl',
					label: 'Default Record TTL',
					value: '300 seconds',
					description: 'Standard TTL applied to newly created records.'
				}
			]
		}
	},
	{
		id: 's3-backup',
		name: 'S3 / R2 Cloud Backup',
		shortName: 'Cloud Backup',
		tagline: 'Encrypted incremental backups (Restic) to Cloudflare R2, S3, or SFTP.',
		description:
			'Schedule deduplicated AES-256 encrypted snapshots for web apps, /etc configs, and database dumps to S3-compatible object storage with automated retention pruning.',
		version: '1.2.4',
		latestVersion: '1.2.4',
		author: 'vPanel Official',
		verified: true,
		category: 'backup',
		icon: 'archive',
		downloadSizeMb: 5.2,
		installedSizeMb: 16.0,
		memoryFootprintMb: 18,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc', '/var/www', '/srv', '/var/lib/vpanel/backups'],
			systemdUnits: ['vpanel-backup.timer'],
			networkPorts: [],
			osPackages: ['restic'],
			requireRootHelper: false
		},
		widget: {
			title: 'Cloud Backup',
			primaryValue: '14 Snapshots',
			primaryLabel: 'Cloudflare R2 synced',
			secondaryValue: '3h ago',
			secondaryLabel: 'Last backup',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Target Bucket', value: 'R2 Jakarta', hint: 'AES-256 encrypted' },
				{ label: 'Snapshots', value: '14', hint: '30-day retention' },
				{ label: 'Deduplicated Size', value: '6.4 GB', hint: 'Saved 68% space' },
				{ label: 'Last Run', value: 'Success', hint: 'Duration 42s' }
			],
			resourceTitle: 'Backup Policies',
			addLabel: 'Add Policy',
			addPlaceholder: 'daily-etc-config',
			addFieldKey: 'policy',
			addFormFields: [
				{
					key: 'policy',
					label: 'Policy Name',
					placeholder: 'daily-etc-config',
					required: true,
					mono: true
				},
				{
					key: 'target',
					label: 'Source Paths / URI',
					placeholder: '/etc/vpanel, /var/www',
					defaultValue: '/etc/vpanel, /var/www',
					required: true,
					mono: true
				},
				{
					key: 'schedule',
					label: 'Cron Schedule',
					type: 'select',
					defaultValue: '0 2 * * *',
					options: ['0 * * * *', '0 2 * * *', '0 4 * * 0'],
					mono: true
				},
				{
					key: 'lastSize',
					label: 'Initial Status',
					type: 'select',
					defaultValue: 'Pending first run',
					options: ['Pending first run']
				}
			],
			columns: [
				{ key: 'policy', label: 'Policy Name', mono: true },
				{ key: 'target', label: 'Source Paths', mono: true },
				{ key: 'schedule', label: 'Schedule', mono: true },
				{ key: 'lastSize', label: 'Last Size' }
			],
			rows: [
				{
					id: 'bk-1',
					status: 'active',
					values: {
						policy: 'nightly-full-sites',
						target: '/var/www, /etc/nginx',
						schedule: '0 2 * * *',
						lastSize: '2.1 GB'
					}
				},
				{
					id: 'bk-2',
					status: 'active',
					values: {
						policy: 'hourly-db-dump',
						target: 'postgres://all',
						schedule: '0 * * * *',
						lastSize: '420 MB'
					}
				}
			],
			quickConfig: [
				{
					key: 'retention',
					label: 'Retention Window',
					value: '7d daily / 4w weekly',
					description: 'Automatically prune expired snapshots after backup.'
				}
			]
		}
	},
	{
		id: 'redis-cache',
		name: 'Redis In-Memory Cache',
		shortName: 'Redis',
		tagline: 'Lightweight key-value cache & queue broker with ACL & memory cap.',
		description:
			'Deploy Redis 7 for application caching, session stores, and job queues with live hit-rate metrics, maxmemory eviction policies, and ACL password management.',
		version: '1.0.5',
		latestVersion: '1.0.5',
		author: 'Community Verified',
		verified: true,
		category: 'database',
		icon: 'zap',
		downloadSizeMb: 4.6,
		installedSizeMb: 15.0,
		memoryFootprintMb: 64,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/redis', '/var/lib/redis'],
			systemdUnits: ['redis-server.service'],
			networkPorts: [6379],
			osPackages: ['redis-server'],
			requireRootHelper: true
		},
		widget: {
			title: 'Redis Cache',
			primaryValue: '96.8%',
			primaryLabel: 'Cache hit ratio',
			secondaryValue: '58 MB',
			secondaryLabel: 'Memory used',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Memory Used', value: '58 / 512 MB', hint: 'allkeys-lru' },
				{ label: 'Hit Ratio', value: '96.8%', hint: '1.4k ops/sec' },
				{ label: 'Total Keys', value: '18,420', hint: 'DB 0-2 active' },
				{ label: 'Clients', value: '12', hint: 'Localhost only' }
			],
			resourceTitle: 'Redis Namespaces & ACL',
			addLabel: 'Add ACL User',
			addPlaceholder: 'worker_readonly',
			addFieldKey: 'aclUser',
			addFormFields: [
				{
					key: 'aclUser',
					label: 'ACL Username',
					placeholder: 'worker_readonly',
					required: true,
					mono: true
				},
				{
					key: 'keyspace',
					label: 'Allowed Key Prefix',
					placeholder: 'cache:*',
					defaultValue: 'cache:*',
					required: true,
					mono: true
				},
				{
					key: 'permissions',
					label: 'Command Permissions',
					type: 'select',
					defaultValue: '+@read +@write',
					options: ['+@read +@write', '+@read', '+@all -@dangerous'],
					mono: true
				},
				{
					key: 'clients',
					label: 'Max Clients',
					type: 'select',
					defaultValue: '0 / 32',
					options: ['0 / 16', '0 / 32', '0 / 128']
				}
			],
			columns: [
				{ key: 'aclUser', label: 'ACL User', mono: true },
				{ key: 'keyspace', label: 'Key Prefix', mono: true },
				{ key: 'permissions', label: 'Access' },
				{ key: 'clients', label: 'Connections' }
			],
			rows: [
				{
					id: 'rd-1',
					status: 'active',
					values: {
						aclUser: 'app_cache',
						keyspace: 'cache:*',
						permissions: '+@read +@write',
						clients: '8'
					}
				},
				{
					id: 'rd-2',
					status: 'active',
					values: {
						aclUser: 'bullmq_worker',
						keyspace: 'bull:*',
						permissions: '+@all -@dangerous',
						clients: '4'
					}
				}
			],
			quickConfig: [
				{
					key: 'maxmemory',
					label: 'Max Memory Policy',
					value: '512mb (allkeys-lru)',
					description: 'Safe memory cap to protect other host processes.'
				}
			]
		}
	},
	{
		id: 'fail2ban-shield',
		name: 'Fail2Ban Intrusion Shield',
		shortName: 'Fail2Ban',
		tagline: 'Automated brute-force banning for SSH, Nginx, and Mail with live ban list.',
		description:
			'Monitors auth and service logs in real time to automatically ban abusive IPs via nftables/UFW. Minimal footprint with clean per-jail configuration.',
		version: '1.1.2',
		latestVersion: '1.1.2',
		author: 'vPanel Official',
		verified: true,
		category: 'security',
		icon: 'shield-alert',
		downloadSizeMb: 3.8,
		installedSizeMb: 11.0,
		memoryFootprintMb: 24,
		status: 'installed',
		enabled: false,
		progress: 100,
		installedAt: '2026-12-20 14:05',
		permissions: {
			filesystem: ['/etc/fail2ban', '/var/log/auth.log'],
			systemdUnits: ['fail2ban.service'],
			networkPorts: [],
			osPackages: ['fail2ban'],
			requireRootHelper: true
		},
		widget: {
			title: 'Fail2Ban Shield',
			primaryValue: '17 IPs',
			primaryLabel: 'Currently banned',
			secondaryValue: '3 Jails',
			secondaryLabel: 'sshd, nginx, mail',
			status: 'idle'
		},
		workspace: {
			summaryStats: [
				{ label: 'Active Jails', value: '3', hint: 'sshd, nginx-limit, recidive' },
				{ label: 'Currently Banned', value: '17 IPs', hint: 'Last 24h: 49' },
				{ label: 'Default Ban Time', value: '1 hour', hint: 'Auto-escalate active' },
				{ label: 'Backend', value: 'nftables', hint: 'Low overhead' }
			],
			resourceTitle: 'Active Jails & Banned IPs',
			addLabel: 'Ban IP Manually',
			addPlaceholder: '185.220.101.45',
			addFieldKey: 'jailOrIp',
			addFormFields: [
				{
					key: 'jailOrIp',
					label: 'IP Address / CIDR',
					placeholder: '185.220.101.45',
					required: true,
					mono: true
				},
				{
					key: 'reason',
					label: 'Target Jail Rule',
					type: 'select',
					defaultValue: 'sshd brute-force',
					options: ['sshd brute-force', 'nginx-botsearch', 'postfix-sasl', 'manual block']
				},
				{
					key: 'expires',
					label: 'Ban Duration',
					type: 'select',
					defaultValue: '1 hour',
					options: ['1 hour', '24 hours', '7 days', 'Permanent']
				},
				{
					key: 'hits',
					label: 'Trigger',
					type: 'select',
					defaultValue: 'manual',
					options: ['manual']
				}
			],
			columns: [
				{ key: 'jailOrIp', label: 'Jail / IP', mono: true },
				{ key: 'reason', label: 'Rule' },
				{ key: 'hits', label: 'Attempts' },
				{ key: 'expires', label: 'Remaining' }
			],
			rows: [
				{
					id: 'f2b-1',
					status: 'warning',
					values: {
						jailOrIp: '45.155.205.91',
						reason: 'sshd brute-force',
						hits: '12 fails',
						expires: '42 mins'
					}
				},
				{
					id: 'f2b-2',
					status: 'warning',
					values: {
						jailOrIp: '193.142.146.35',
						reason: 'nginx-botsearch',
						hits: '28 fails',
						expires: '55 mins'
					}
				}
			],
			quickConfig: [
				{
					key: 'maxretry',
					label: 'SSH Max Retry',
					value: '5 attempts / 10m',
					description: 'Failed login threshold before automatic IP ban.'
				}
			]
		}
	},
	{
		id: 'uptime-monitor',
		name: 'Uptime & Endpoint Monitor',
		shortName: 'Uptime',
		tagline: 'Uptime Kuma-lite HTTP/HTTPS & TCP monitor for any external or internal endpoint.',
		description:
			'Monitors ANY external website, API endpoint, or TCP port (independent of Nginx) with heartbeat timelines, 24h/7d/30d uptime %, latency graphs, keyword assertions, and instant Telegram/Discord/Slack/Webhook alerts.',
		version: '1.0.0',
		latestVersion: '1.0.0',
		author: 'vPanel Official',
		verified: true,
		category: 'network',
		icon: 'activity',
		downloadSizeMb: 4.8,
		installedSizeMb: 12.0,
		memoryFootprintMb: 14,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/uptime-monitor', '/var/lib/uptime-monitor'],
			systemdUnits: ['uptime-monitor.service'],
			networkPorts: [],
			osPackages: [],
			requireRootHelper: false
		},
		widget: {
			title: 'Uptime Monitor',
			primaryValue: '99.98%',
			primaryLabel: '24h Overall Uptime',
			secondaryValue: '3 Targets',
			secondaryLabel: 'External HTTP & TCP',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Monitors Active', value: '3', hint: 'External + internal targets' },
				{ label: '24h Uptime', value: '99.98%', hint: 'Zero ongoing incidents' },
				{ label: 'Avg Latency', value: '42 ms', hint: 'HTTP/HTTPS + TCP' },
				{ label: 'Alert Channels', value: 'Ready', hint: 'Telegram, Discord, Slack, Webhook' }
			],
			resourceTitle: 'Monitored Endpoints',
			addLabel: 'Add Monitor',
			addPlaceholder: 'https://example.com/health',
			addFieldKey: 'target',
			columns: [
				{ key: 'name', label: 'Name' },
				{ key: 'target', label: 'Target', mono: true },
				{ key: 'uptime', label: 'Uptime 24h', mono: true },
				{ key: 'latency', label: 'Latency', mono: true }
			],
			rows: [],
			quickConfig: []
		}
	},
	{
		id: 'git-apps',
		name: 'Git Deploy & App Manager',
		shortName: 'Git Apps',
		tagline: 'Zero-Dockerfile Git deploy for Node.js, Next.js, SvelteKit, Python & Go.',
		description:
			'Clone public or private GitHub/GitLab repositories via Ed25519 SSH deploy keys, manage chmod 0600 .env secrets, run builds with live deploy logs, auto-configure systemd + Nginx reverse proxy SSL, and auto-redeploy on every git push via HMAC-SHA256 webhooks.',
		version: '1.0.0',
		latestVersion: '1.0.0',
		author: 'vPanel Official',
		verified: true,
		category: 'web',
		icon: 'git-branch',
		downloadSizeMb: 5.6,
		installedSizeMb: 15.0,
		memoryFootprintMb: 18,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/nginx/conf.d', '/etc/systemd/system', '/srv/vpanel-sandbox/sites/git-apps'],
			systemdUnits: ['git-apps.service'],
			networkPorts: [80, 443],
			osPackages: ['git'],
			requireRootHelper: true
		},
		widget: {
			title: 'Git Deploy & Apps',
			primaryValue: '2 Apps',
			primaryLabel: 'Running via systemd',
			secondaryValue: 'Auto-Deploy',
			secondaryLabel: 'HMAC-SHA256 push hook',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Managed Apps', value: '2', hint: 'Node.js, Python, Go, Static' },
				{ label: 'Auto-Deploy', value: 'HMAC-SHA256', hint: 'GitHub & GitLab push' },
				{ label: 'SSH Deploy Key', value: 'Ed25519', hint: 'Private repo access' },
				{ label: 'Reverse Proxy', value: 'Nginx TLS 1.3', hint: 'Auto vhost + ACME' }
			],
			resourceTitle: 'Deployed Git Applications',
			addLabel: 'Deploy Git App',
			addPlaceholder: 'https://github.com/org/repo.git',
			addFieldKey: 'repoUrl',
			columns: [
				{ key: 'name', label: 'Application' },
				{ key: 'runtime', label: 'Runtime' },
				{ key: 'domain', label: 'Domain', mono: true }
			],
			rows: [],
			quickConfig: []
		}
	},
	{
		id: 'mariadb-db',
		name: 'MariaDB / MySQL Studio',
		shortName: 'MariaDB',
		tagline: 'MariaDB 11.4 databases, least-privilege users, InnoDB tuning & Web DB Explorer.',
		description:
			'Production MySQL-compatible database engine ideal for WordPress, Laravel, and WooCommerce. Includes 1-click Adminer/phpMyAdmin SSO, InnoDB RAM presets, localhost-only TLS locking, and slow query inspection.',
		version: '1.2.0',
		latestVersion: '1.2.0',
		sdkApi: 1,
		uiBundleKb: 42,
		author: 'vPanel Official',
		verified: true,
		category: 'database',
		icon: 'database',
		downloadSizeMb: 12.6,
		installedSizeMb: 74.0,
		memoryFootprintMb: 165,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/mysql', '/var/lib/mysql'],
			systemdUnits: ['mariadb.service'],
			networkPorts: [3306],
			osPackages: ['mariadb-server', 'mariadb-client'],
			requireRootHelper: true
		},
		widget: {
			title: 'MariaDB 11.4',
			primaryValue: '3 DBs',
			primaryLabel: '127.0.0.1 locked',
			secondaryValue: '312 MB',
			secondaryLabel: 'InnoDB pool active',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Databases', value: '3', hint: 'utf8mb4_unicode_ci' },
				{ label: 'InnoDB Pool', value: '1024 MB', hint: 'WordPress Balanced' },
				{ label: 'Bind Policy', value: '127.0.0.1', hint: 'TLS enforced' },
				{ label: 'Slow Queries', value: '2', hint: '> 1.0s threshold' }
			],
			resourceTitle: 'MariaDB Databases',
			addLabel: 'Create Database',
			addPlaceholder: 'wp_store',
			addFieldKey: 'name',
			columns: [
				{ key: 'name', label: 'Database', mono: true },
				{ key: 'size', label: 'Size' }
			],
			rows: [],
			quickConfig: []
		}
	},
	{
		id: 'php-wordpress',
		name: 'PHP & WordPress Toolkit',
		shortName: 'PHP & WordPress',
		tagline: 'Multi-PHP 8.2–8.4 FPM pools, 1-click WordPress installer, Staging & LSCache.',
		description:
			'Turn any VPS into a blazing-fast cPanel/CyberPanel-class WordPress & PHP host. Provision isolated PHP-FPM pools, auto-hardened WordPress installs, 1-click Staging clones, and WP-Admin SSO.',
		version: '1.3.1',
		latestVersion: '1.3.1',
		sdkApi: 1,
		uiBundleKb: 54,
		author: 'vPanel Official',
		verified: true,
		category: 'web',
		icon: 'layers',
		downloadSizeMb: 16.2,
		installedSizeMb: 92.0,
		memoryFootprintMb: 140,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/etc/php', '/var/www/vhosts'],
			systemdUnits: ['php8.3-fpm.service', 'php8.4-fpm.service'],
			networkPorts: [],
			osPackages: ['php8.3-fpm', 'php8.4-fpm', 'wp-cli'],
			requireRootHelper: true
		},
		widget: {
			title: 'PHP & WordPress',
			primaryValue: '3 Sites',
			primaryLabel: 'PHP 8.3 / 8.4 FPM',
			secondaryValue: 'LSCache ON',
			secondaryLabel: 'Hardened & SSL',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Active Sites', value: '3', hint: 'WordPress + Laravel' },
				{ label: 'PHP Runtimes', value: '8.2 · 8.3 · 8.4', hint: 'OPcache JIT' },
				{ label: 'Page Cache', value: 'LSCache', hint: 'FastCGI / Redis' },
				{ label: 'Staging Clones', value: '1', hint: '1-click push' }
			],
			resourceTitle: 'WordPress & PHP Sites',
			addLabel: 'Install WordPress',
			addPlaceholder: 'blog.example.com',
			addFieldKey: 'domain',
			columns: [
				{ key: 'domain', label: 'Domain', mono: true },
				{ key: 'php', label: 'PHP' }
			],
			rows: [],
			quickConfig: []
		}
	},
	{
		id: 'hosting-tenants',
		name: 'Hosting Accounts & Packages (WHM)',
		shortName: 'Hosting / WHM',
		tagline: 'Multi-tenant customer accounts, disk/cgroups quotas, & WHMCS/FOSSBilling API.',
		description:
			'Offer isolated shared or agency hosting like WHM/cPanel without bloated licensing. Define reusable Hosting Packages, enforce cgroups v2 CPU/RAM limits per client account, and connect billing webhooks.',
		version: '1.0.4',
		latestVersion: '1.0.4',
		sdkApi: 1,
		uiBundleKb: 44,
		author: 'vPanel Official',
		verified: true,
		category: 'web',
		icon: 'users',
		downloadSizeMb: 5.4,
		installedSizeMb: 18.0,
		memoryFootprintMb: 22,
		status: 'available',
		enabled: false,
		progress: 0,
		permissions: {
			filesystem: ['/home', '/etc/vpanel/tenants'],
			systemdUnits: ['vpanel-tenantsd.service'],
			networkPorts: [2083],
			osPackages: ['quota'],
			requireRootHelper: true
		},
		widget: {
			title: 'Hosting Accounts',
			primaryValue: '3 Tenants',
			primaryLabel: 'cgroups v2 isolated',
			secondaryValue: '3 Plans',
			secondaryLabel: 'WHMCS API ready',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Customer Accounts', value: '3', hint: 'All active' },
				{ label: 'Packages / Plans', value: '3', hint: 'Starter · Biz · Agency' },
				{ label: 'Isolation', value: 'cgroups v2', hint: 'Per-user CPU/RAM' },
				{ label: 'Billing API', value: 'Ready', hint: 'WHMCS / FOSSBilling' }
			],
			resourceTitle: 'Hosting Tenants',
			addLabel: 'Create Account',
			addPlaceholder: 'client_acme',
			addFieldKey: 'username',
			columns: [
				{ key: 'username', label: 'Account', mono: true },
				{ key: 'domain', label: 'Domain', mono: true }
			],
			rows: [],
			quickConfig: []
		}
	}
];

export const INITIAL_SERVICES: SystemService[] = [
	{
		name: 'vpaneld.service',
		description: 'vPanel Core Rust Daemon & Embedded SPA',
		status: 'active',
		enabledAtBoot: true,
		memoryMb: 14.2,
		cpuPercent: 0.3,
		pid: 812,
		uptime: '18d 6h 27m',
		logs: [
			'Dec 29 11:40:12 vps-jkt-01 vpaneld[812]: core daemon ready on 0.0.0.0:8443 (TLS 1.3)',
			'Dec 29 11:42:05 vps-jkt-01 vpaneld[812]: plugin registry cache refreshed (8 manifests)',
			'Dec 29 11:45:00 vps-jkt-01 vpaneld[812]: metrics collector tick ok (14.2 MB RSS)'
		]
	},
	{
		name: 'ssh.service',
		description: 'OpenBSD Secure Shell Server',
		status: 'active',
		enabledAtBoot: true,
		memoryMb: 8.6,
		cpuPercent: 0.1,
		pid: 641,
		uptime: '18d 6h 27m',
		logs: [
			'Dec 29 10:15:33 vps-jkt-01 sshd[641]: Accepted publickey for deploy from 114.122.41.18 port 53124',
			'Dec 29 11:20:09 vps-jkt-01 sshd[641]: Received disconnect from 114.122.41.18: disconnected by user'
		]
	},
	{
		name: 'nginx.service',
		description: 'Nginx HTTP & Reverse Proxy (Plugin: nginx-proxy)',
		status: 'active',
		enabledAtBoot: true,
		memoryMb: 28.4,
		cpuPercent: 1.4,
		pid: 1420,
		uptime: '11d 2h 14m',
		managedByPlugin: 'nginx-proxy',
		logs: [
			'Dec 29 11:12:41 vps-jkt-01 nginx[1420]: reloaded configuration without dropping connections',
			'Dec 29 11:44:19 vps-jkt-01 nginx[1420]: TLS session ticket rotated cleanly'
		]
	},
	{
		name: 'ufw.service',
		description: 'Uncomplicated Firewall (nftables backend)',
		status: 'active',
		enabledAtBoot: true,
		memoryMb: 2.1,
		cpuPercent: 0.0,
		pid: null,
		uptime: '18d 6h 27m',
		logs: ['Dec 11 05:19:01 vps-jkt-01 systemd[1]: Finished Uncomplicated firewall.']
	},
	{
		name: 'cron.service',
		description: 'Regular background program processing daemon',
		status: 'active',
		enabledAtBoot: true,
		memoryMb: 3.4,
		cpuPercent: 0.0,
		pid: 590,
		uptime: '18d 6h 27m',
		logs: [
			'Dec 29 11:00:01 vps-jkt-01 CRON[9912]: (root) CMD (/usr/local/bin/vpanel-healthcheck.sh)',
			'Dec 29 11:30:01 vps-jkt-01 CRON[10214]: (deploy) CMD (/home/deploy/scripts/prune-tmp.sh)'
		]
	},
	{
		name: 'fail2ban.service',
		description: 'Fail2Ban Intrusion Prevention (Plugin: fail2ban-shield)',
		status: 'inactive',
		enabledAtBoot: false,
		memoryMb: 0,
		cpuPercent: 0,
		pid: null,
		uptime: '-',
		managedByPlugin: 'fail2ban-shield',
		logs: [
			'Dec 27 08:11:02 vps-jkt-01 fail2ban-server[2041]: Shutdown in progress...',
			'Dec 27 08:11:03 vps-jkt-01 systemd[1]: Stopped fail2ban.service (disabled via vPanel).'
		]
	},
	{
		name: 'systemd-journald.service',
		description: 'Systemd Journal Logging Service',
		status: 'active',
		enabledAtBoot: true,
		memoryMb: 36.8,
		cpuPercent: 0.2,
		pid: 318,
		uptime: '18d 6h 27m',
		logs: ['Dec 29 11:00:00 vps-jkt-01 systemd-journald[318]: Runtime journal (/run/log/journal) is 48.0M.']
	}
];

export const INITIAL_FILES: FileEntry[] = [
	{
		name: 'etc',
		path: '/etc',
		parent: '/',
		type: 'dir',
		sizeBytes: 4096,
		permissions: 'drwxr-xr-x',
		owner: 'root:root',
		modifiedAt: '2026-12-28 19:20'
	},
	{
		name: 'home',
		path: '/home',
		parent: '/',
		type: 'dir',
		sizeBytes: 4096,
		permissions: 'drwxr-xr-x',
		owner: 'root:root',
		modifiedAt: '2026-12-15 08:12'
	},
	{
		name: 'var',
		path: '/var',
		parent: '/',
		type: 'dir',
		sizeBytes: 4096,
		permissions: 'drwxr-xr-x',
		owner: 'root:root',
		modifiedAt: '2026-12-29 11:40'
	},
	{
		name: 'vpanel',
		path: '/etc/vpanel',
		parent: '/etc',
		type: 'dir',
		sizeBytes: 4096,
		permissions: 'drwxr-x---',
		owner: 'root:vpanel',
		modifiedAt: '2026-12-29 11:10'
	},
	{
		name: 'config.toml',
		path: '/etc/vpanel/config.toml',
		parent: '/etc/vpanel',
		type: 'file',
		sizeBytes: 642,
		permissions: '-rw-r-----',
		owner: 'root:vpanel',
		modifiedAt: '2026-12-29 11:10',
		content: `[server]
bind = "0.0.0.0:8443"
tls_auto = true
hostname = "vps-jkt-01.vpanel.dev"

[plugins]
directory = "/var/lib/vpanel/plugins"
registry = "https://registry.vpanel.dev/v1/index.json"
verify_ed25519 = true
channel = "stable"

[limits]
max_terminal_sessions = 4
metrics_interval_ms = 2000
`
	},
	{
		name: 'plugins.lock',
		path: '/etc/vpanel/plugins.lock',
		parent: '/etc/vpanel',
		type: 'file',
		sizeBytes: 388,
		permissions: '-rw-r--r--',
		owner: 'root:root',
		modifiedAt: '2026-12-28 22:14',
		content: `# Auto-generated by vpaneld
[[installed]]
id = "nginx-proxy"
version = "1.3.0"
enabled = true
sha256 = "9f84b0c7e134d2...4a91"

[[installed]]
id = "fail2ban-shield"
version = "1.1.2"
enabled = false
sha256 = "3b71a2d9c081f5...8e2c"
`
	},
	{
		name: 'nginx',
		path: '/etc/nginx',
		parent: '/etc',
		type: 'dir',
		sizeBytes: 4096,
		permissions: 'drwxr-xr-x',
		owner: 'root:root',
		modifiedAt: '2026-12-27 16:40'
	},
	{
		name: 'nginx.conf',
		path: '/etc/nginx/nginx.conf',
		parent: '/etc/nginx',
		type: 'file',
		sizeBytes: 512,
		permissions: '-rw-r--r--',
		owner: 'root:root',
		modifiedAt: '2026-12-27 16:40',
		content: `user www-data;
worker_processes auto;
pid /run/nginx.pid;

events {
    worker_connections 2048;
}

http {
    sendfile on;
    tcp_nopush on;
    gzip on;
    include /etc/nginx/sites-enabled/*;
}
`
	},
	{
		name: 'deploy',
		path: '/home/deploy',
		parent: '/home',
		type: 'dir',
		sizeBytes: 4096,
		permissions: 'drwxr-x---',
		owner: 'deploy:deploy',
		modifiedAt: '2026-12-29 09:05'
	},
	{
		name: 'deploy.sh',
		path: '/home/deploy/deploy.sh',
		parent: '/home/deploy',
		type: 'file',
		sizeBytes: 294,
		permissions: '-rwxr-xr-x',
		owner: 'deploy:deploy',
		modifiedAt: '2026-12-26 17:30',
		content: `#!/usr/bin/env bash
set -euo pipefail
echo "[deploy] pulling latest release..."
git -C /var/www/app pull --ff-only
systemctl reload nginx.service
echo "[deploy] done!"
`
	},
	{
		name: 'log',
		path: '/var/log',
		parent: '/var',
		type: 'dir',
		sizeBytes: 4096,
		permissions: 'drwxrwxr-x',
		owner: 'root:syslog',
		modifiedAt: '2026-12-29 11:45'
	},
	{
		name: 'vpanel.log',
		path: '/var/log/vpanel.log',
		parent: '/var/log',
		type: 'file',
		sizeBytes: 1420,
		permissions: '-rw-r-----',
		owner: 'root:adm',
		modifiedAt: '2026-12-29 11:45',
		content: `2026-12-29T11:30:01Z INFO  vpaneld::metrics  CPU 21% | RAM 35% | Disk 21.8%
2026-12-29T11:35:00Z INFO  vpaneld::plugins  Healthcheck passed for [nginx-proxy]
2026-12-29T11:42:05Z INFO  vpaneld::registry Index up to date (v1.2026.12)
2026-12-29T11:45:00Z INFO  vpaneld::auth     Session refreshed for owner@vpanel.dev
`
	}
];

export const INITIAL_CRON_JOBS: CronJob[] = [
	{
		id: 'cron-1',
		name: 'SSL Certificate Auto-Renew Check',
		schedule: '0 3 * * *',
		humanSchedule: 'Daily at 03:00',
		command: '/usr/local/bin/vpanel-acme renew --quiet',
		user: 'root',
		enabled: true,
		lastRun: 'Today, 03:00',
		lastStatus: 'success',
		nextRun: 'Tomorrow, 03:00',
		lastExitCode: 0,
		lastDurationMs: 1420,
		lastOutput: '[03:00:01] Checking 4 ACME certificates...\n[03:00:02] app.vpanel.dev valid (62d remaining) — skipped\n[03:00:02] All certificates healthy. Exit 0.'
	},
	{
		id: 'cron-2',
		name: 'Prune Temporary Upload Cache',
		schedule: '*/30 * * * *',
		humanSchedule: 'Every 30 minutes',
		command: '/home/deploy/scripts/prune-tmp.sh',
		user: 'deploy',
		enabled: true,
		lastRun: 'Today, 11:30',
		lastStatus: 'success',
		nextRun: 'Today, 12:00',
		lastExitCode: 0,
		lastDurationMs: 280,
		lastOutput: '[11:30:00] Removed 14 stale cache files (48.2 MB reclaimed).\nDone.'
	},
	{
		id: 'cron-3',
		name: 'Weekly Disk & SMART Health Digest',
		schedule: '0 6 * * 1',
		humanSchedule: 'Every Monday at 06:00',
		command: '/usr/local/bin/vpanel-healthcheck.sh --report',
		user: 'root',
		enabled: true,
		lastRun: 'Dec 28, 06:00',
		lastStatus: 'success',
		nextRun: 'Jan 4, 06:00',
		lastExitCode: 0,
		lastDurationMs: 640,
		lastOutput: '[06:00:00] NVMe SMART status: PASSED (wear 2%, temp 34C)\n[06:00:01] Root disk usage: 21.8% — OK'
	},
	{
		id: 'cron-4',
		name: 'Sync Staging Assets',
		schedule: '15 1 * * *',
		humanSchedule: 'Daily at 01:15',
		command: 'rsync -az /var/www/staging/ /mnt/archive/',
		user: 'deploy',
		enabled: false,
		lastRun: 'Dec 24, 01:15',
		lastStatus: 'failed',
		nextRun: 'Disabled',
		lastExitCode: 23,
		lastDurationMs: 410,
		lastOutput: 'rsync: [Receiver] mkdir "/mnt/archive" failed: Permission denied (13)\nrsync error: some files/attrs were not transferred (code 23)'
	}
];

export const INITIAL_USERS: PanelUser[] = [
	{
		id: 'usr-1',
		username: 'supardi',
		fullName: 'Supardi (Root Owner)',
		email: 'admin@vpanel.dev',
		role: 'owner',
		shell: '/bin/bash',
		sudo: true,
		lastLogin: 'Today, 11:44 · 114.122.41.18',
		status: 'active',
		twoFactorEnabled: true,
		passkeyCount: 2
	},
	{
		id: 'usr-2',
		username: 'deploy',
		fullName: 'CI/CD Deployment User',
		email: 'deploy@vpanel.dev',
		role: 'operator',
		shell: '/bin/bash',
		sudo: false,
		lastLogin: 'Today, 10:15 · GitHub Actions',
		status: 'active',
		twoFactorEnabled: false,
		passkeyCount: 0
	},
	{
		id: 'usr-3',
		username: 'ops-audit',
		fullName: 'Security Auditor',
		email: 'audit@vpanel.dev',
		role: 'admin',
		shell: '/usr/sbin/nologin',
		sudo: false,
		lastLogin: 'Dec 26, 14:22 · 103.28.11.4',
		status: 'active',
		twoFactorEnabled: true,
		passkeyCount: 1
	}
];

export const INITIAL_SESSIONS: PanelSession[] = [
	{
		id: 'ses-1',
		username: 'supardi',
		ip: '114.122.41.18',
		location: 'Jakarta, ID',
		device: 'Chrome 132 · Linux x86_64',
		createdAt: 'Today, 09:12',
		lastActive: 'Just now',
		current: true
	},
	{
		id: 'ses-2',
		username: 'supardi',
		ip: '100.64.12.8',
		location: 'Tailscale VPN',
		device: 'Safari · iOS 19',
		createdAt: 'Yesterday, 21:40',
		lastActive: '2h ago',
		current: false
	}
];

export const INITIAL_API_TOKENS: ApiToken[] = [
	{
		id: 'tok-1',
		name: 'GitHub Actions Deploy',
		prefix: 'vp_live_9f2a...4d8c',
		scopes: ['plugins:read', 'docker:deploy', 'services:reload'],
		createdAt: 'Dec 10, 2026',
		lastUsed: '18 mins ago',
		expiresAt: 'Mar 10, 2027'
	},
	{
		id: 'tok-2',
		name: 'Prometheus Metrics Scraper',
		prefix: 'vp_live_3c7e...1b02',
		scopes: ['metrics:read'],
		createdAt: 'Dec 01, 2026',
		lastUsed: '12 secs ago',
		expiresAt: 'Jun 01, 2027'
	}
];

export const INITIAL_AUDIT_LOGS: AuditLogEntry[] = [
	{
		id: 'aud-1',
		timestamp: '2026-12-29 11:44:12',
		actor: 'supardi',
		sourceIp: '114.122.41.18',
		category: 'auth',
		action: 'Passkey WebAuthn login verified',
		target: 'vPanel Control Plane',
		status: 'ok'
	},
	{
		id: 'aud-2',
		timestamp: '2026-12-29 11:32:04',
		actor: 'vpaneld',
		sourceIp: '127.0.0.1',
		category: 'security',
		action: 'Verified Ed25519 signature for plugin index',
		target: 'registry.vpanel.dev/stable',
		status: 'ok'
	},
	{
		id: 'aud-3',
		timestamp: '2026-12-29 10:18:45',
		actor: 'deploy',
		sourceIp: '140.82.115.22',
		category: 'service',
		action: 'Reloaded systemd unit',
		target: 'nginx.service',
		status: 'ok'
	},
	{
		id: 'aud-4',
		timestamp: '2026-12-29 09:05:19',
		actor: 'unknown',
		sourceIp: '185.220.101.44',
		category: 'auth',
		action: 'Rejected invalid password login attempt',
		target: 'SSH / Panel Auth',
		status: 'denied'
	},
	{
		id: 'aud-5',
		timestamp: '2026-12-29 08:40:00',
		actor: 'supardi',
		sourceIp: '114.122.41.18',
		category: 'plugin',
		action: 'Renewed ACME TLS certificates',
		target: 'nginx-proxy (4 sites)',
		status: 'ok'
	}
];

export const INITIAL_OS_UPDATES: OsPackageUpdate[] = [
	{
		id: 'os-1',
		pkg: 'openssl',
		currentVersion: '3.0.13-0ubuntu3.4',
		candidateVersion: '3.0.13-0ubuntu3.6',
		isSecurityCve: true,
		cveId: 'CVE-2025-31133',
		sizeKb: 1480
	},
	{
		id: 'os-2',
		pkg: 'openssh-server',
		currentVersion: '9.6p1-3ubuntu13.5',
		candidateVersion: '9.6p1-3ubuntu13.7',
		isSecurityCve: true,
		cveId: 'CVE-2025-26465',
		sizeKb: 640
	},
	{
		id: 'os-3',
		pkg: 'curl',
		currentVersion: '8.5.0-2ubuntu10.4',
		candidateVersion: '8.5.0-2ubuntu10.6',
		isSecurityCve: false,
		sizeKb: 228
	}
];

export const INITIAL_SYSTEM_MAILER: SystemMailerConfig = {
	mode: 'disabled',
	providerPreset: 'resend',
	host: 'smtp.resend.com',
	port: 587,
	encryption: 'starttls',
	username: 'resend',
	fromAddress: 'noreply@vpanel.dev',
	fromName: 'vPanel Control Plane'
};

export const INITIAL_ALERT_CHANNELS: AlertChannel[] = [
	{
		id: 'alrt-1',
		name: 'Ops Telegram Group',
		type: 'telegram',
		target: 'chat_id: -10029481022',
		enabled: true,
		events: ['server.offline', 'security.critical_cve', 'backup.failed'],
		lastTested: 'Today, 09:00'
	},
	{
		id: 'alrt-2',
		name: 'WhatsApp On-Call (WAHA)',
		type: 'whatsapp',
		gateway: 'waha',
		target: '6281234567890',
		enabled: true,
		events: ['server.offline', 'security.critical_cve', 'fail2ban.spike'],
		lastTested: 'Today, 10:20'
	},
	{
		id: 'alrt-3',
		name: 'Security Webhook (SIEM)',
		type: 'webhook',
		target: 'https://hooks.vpanel.dev/v1/siem-ingest',
		enabled: true,
		events: ['security.critical_cve', 'fail2ban.spike', 'plugin.permission_diff'],
		lastTested: 'Yesterday'
	}
];

export const INITIAL_FTP_ACCOUNTS: FtpAccount[] = [
	{
		id: 'ftp-1',
		username: 'sftp_tokobagus',
		protocol: 'sftp-chroot',
		rootDirectory: '/var/www/tokobagus',
		access: 'read-write',
		port: 22,
		quotaGb: 10,
		status: 'active',
		lastConnected: 'Today, 11:18 · 114.122.41.18'
	},
	{
		id: 'ftp-2',
		username: 'sftp_assets_ro',
		protocol: 'sftp-chroot',
		rootDirectory: '/var/www/docs',
		access: 'read-only',
		port: 22,
		quotaGb: 5,
		status: 'active',
		lastConnected: 'Yesterday, 19:40'
	},
	{
		id: 'ftp-3',
		username: 'ftps_legacy_client',
		protocol: 'ftps-tls',
		rootDirectory: '/home/kopikita/public_html',
		access: 'read-write',
		port: 21,
		quotaGb: 5,
		status: 'active',
		lastConnected: 'Dec 27, 15:05'
	}
];

export const INITIAL_DEPLOY_WEBHOOKS: DeployWebhook[] = [
	{
		id: 'wh-1',
		name: 'GitHub Actions — API Gateway',
		source: 'github',
		targetType: 'docker',
		targetName: 'api-gateway (core-saas)',
		branch: 'main',
		secretPrefix: 'whsec_8f2c...9a1e',
		endpointPath: '/api/v1/webhooks/deploy/wh-1-api-gateway',
		verifyHmac: true,
		enabled: true,
		lastTriggered: 'Today, 10:15',
		lastStatus: 'ok',
		deliveries: [
			{
				id: 'del-1',
				timestamp: '2026-12-29 10:15:04',
				source: 'GitHub Actions (140.82.115.22)',
				branch: 'main',
				commitSha: 'a4f92c1',
				httpStatus: 200,
				durationMs: 3840,
				message: 'HMAC verified · Pulled ghcr.io/acme/api:2.4 & recreated container cleanly'
			},
			{
				id: 'del-2',
				timestamp: '2026-12-28 22:08:41',
				source: 'Unknown (185.220.101.44)',
				branch: 'main',
				commitSha: '-',
				httpStatus: 401,
				durationMs: 12,
				message: 'Rejected: invalid X-Hub-Signature-256 HMAC digest'
			}
		]
	},
	{
		id: 'wh-2',
		name: 'GitLab CI — Laravel Portal',
		source: 'gitlab',
		targetType: 'php-wordpress',
		targetName: 'portal.acme.id',
		branch: 'production',
		secretPrefix: 'whsec_3d71...4b0c',
		endpointPath: '/api/v1/webhooks/deploy/wh-2-laravel-portal',
		verifyHmac: true,
		enabled: true,
		lastTriggered: 'Yesterday, 18:30',
		lastStatus: 'ok',
		deliveries: [
			{
				id: 'del-3',
				timestamp: '2026-12-28 18:30:11',
				source: 'GitLab Runner',
				branch: 'production',
				commitSha: '7c18e0b',
				httpStatus: 200,
				durationMs: 4120,
				message: 'git pull --ff-only && php8.4 artisan optimize && reload php8.4-fpm'
			}
		]
	}
];

export const INITIAL_SSH_KEYS: SshKey[] = [
	{
		id: 'key-1',
		label: 'ThinkPad Linux Workstation',
		username: 'supardi',
		algorithm: 'ssh-ed25519',
		fingerprint: 'SHA256:k8V9pQ2xL4mN7rT1wZ6cB3vH5jD0fG8sA2eY9uI4oP1',
		publicKey:
			'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMk8V9pQ2xL4mN7rT1wZ6cB3vH5jD0fG8sA2eY9uI4oP1 supardi@thinkpad',
		addedAt: 'Dec 12, 2026',
		lastUsed: '12 mins ago'
	},
	{
		id: 'key-2',
		label: 'GitHub Actions Deploy Key',
		username: 'deploy',
		algorithm: 'ssh-ed25519',
		fingerprint: 'SHA256:m2X7nR9qW4vB8kL1pC6dF3hJ5tY0zN2gM8sQ4wE7rA9',
		publicKey:
			'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAINm2X7nR9qW4vB8kL1pC6dF3hJ5tY0zN2gM8sQ4wE7rA9 ci@github',
		addedAt: 'Dec 18, 2026',
		lastUsed: '1 hour ago'
	}
];

export const INITIAL_FIREWALL_RULES: FirewallRule[] = [
	{
		id: 'fw-1',
		port: '22',
		protocol: 'tcp',
		direction: 'in',
		action: 'allow',
		source: 'Anywhere',
		comment: 'OpenSSH Remote Access',
		enabled: true
	},
	{
		id: 'fw-2',
		port: '8443',
		protocol: 'tcp',
		direction: 'in',
		action: 'allow',
		source: 'Anywhere',
		comment: 'vPanel WebUI (HTTPS)',
		enabled: true
	},
	{
		id: 'fw-3',
		port: '80, 443',
		protocol: 'tcp',
		direction: 'in',
		action: 'allow',
		source: 'Anywhere',
		comment: 'HTTP / HTTPS Traffic',
		enabled: true,
		managedByPlugin: 'nginx-proxy'
	},
	{
		id: 'fw-4',
		port: '5432',
		protocol: 'tcp',
		direction: 'in',
		action: 'deny',
		source: 'Anywhere',
		comment: 'Block External Postgres Exposure',
		enabled: true
	}
];

export const INITIAL_MARIADB_DATA: MariaDbData = {
	version: '11.4.4-MariaDB',
	bindLocalhostOnly: true,
	requireTls: true,
	innodbBufferPoolMb: 1024,
	preset: 'wp-shared',
	databases: [
		{
			id: 'mdb-1',
			name: 'wp_tokobagus',
			charset: 'utf8mb4_unicode_ci',
			sizeMb: 184,
			tablesCount: 42,
			assignedUser: 'wp_toko_usr',
			lastBackup: 'Today, 02:00'
		},
		{
			id: 'mdb-2',
			name: 'wp_company_blog',
			charset: 'utf8mb4_unicode_ci',
			sizeMb: 68,
			tablesCount: 24,
			assignedUser: 'wp_blog_usr',
			lastBackup: 'Today, 02:00'
		},
		{
			id: 'mdb-3',
			name: 'laravel_portal',
			charset: 'utf8mb4_unicode_ci',
			sizeMb: 60,
			tablesCount: 31,
			assignedUser: 'portal_app',
			lastBackup: 'Today, 02:00'
		}
	],
	users: [
		{
			id: 'mdu-1',
			username: 'wp_toko_usr',
			host: '127.0.0.1',
			database: 'wp_tokobagus',
			privileges: 'app-crud'
		},
		{
			id: 'mdu-2',
			username: 'wp_blog_usr',
			host: '127.0.0.1',
			database: 'wp_company_blog',
			privileges: 'app-crud'
		},
		{
			id: 'mdu-3',
			username: 'portal_app',
			host: '127.0.0.1',
			database: 'laravel_portal',
			privileges: 'full-owner'
		}
	],
	slowQueries: [
		{
			id: 'msq-1',
			timestamp: '11:38:12',
			durationSec: 2.14,
			db: 'wp_tokobagus',
			sql: 'SELECT * FROM wp_postmeta WHERE meta_key LIKE "%_price%" ORDER BY post_id DESC'
		},
		{
			id: 'msq-2',
			timestamp: '10:52:04',
			durationSec: 1.42,
			db: 'laravel_portal',
			sql: 'SELECT COUNT(*) FROM audit_events WHERE created_at >= NOW() - INTERVAL 30 DAY'
		}
	]
};

export const INITIAL_PHP_WORDPRESS_DATA: PhpWordPressData = {
	sites: [
		{
			id: 'wps-1',
			domain: 'tokobagus.id',
			type: 'wordpress',
			phpVersion: '8.3',
			wpVersion: '6.7.1',
			databaseName: 'wp_tokobagus',
			cacheMode: 'lscache',
			sslEnabled: true,
			hardened: {
				xmlRpcDisabled: true,
				fileEditDisabled: true,
				blockPhpInUploads: true,
				autoSecurityUpdates: true
			},
			stagingDomain: 'staging.tokobagus.id',
			status: 'active'
		},
		{
			id: 'wps-2',
			domain: 'blog.vpanel.dev',
			type: 'wordpress',
			phpVersion: '8.3',
			wpVersion: '6.7.1',
			databaseName: 'wp_company_blog',
			cacheMode: 'fastcgi-cache',
			sslEnabled: true,
			hardened: {
				xmlRpcDisabled: true,
				fileEditDisabled: true,
				blockPhpInUploads: true,
				autoSecurityUpdates: true
			},
			status: 'active'
		},
		{
			id: 'wps-3',
			domain: 'portal.acme.id',
			type: 'laravel',
			phpVersion: '8.4',
			databaseName: 'laravel_portal',
			cacheMode: 'fastcgi-cache',
			sslEnabled: true,
			hardened: {
				xmlRpcDisabled: true,
				fileEditDisabled: true,
				blockPhpInUploads: true,
				autoSecurityUpdates: true
			},
			status: 'active'
		}
	],
	runtimes: [
		{
			version: '8.4',
			installed: true,
			memoryLimitMb: 256,
			uploadMaxMb: 128,
			opcacheEnabled: true,
			extensions: ['intl', 'mbstring', 'pdo_mysql', 'redis', 'gd', 'curl', 'zip'],
			activePools: 1
		},
		{
			version: '8.3',
			installed: true,
			memoryLimitMb: 256,
			uploadMaxMb: 128,
			opcacheEnabled: true,
			extensions: ['intl', 'mbstring', 'pdo_mysql', 'redis', 'imagick', 'gd', 'bcmath', 'zip'],
			activePools: 2
		},
		{
			version: '8.2',
			installed: true,
			memoryLimitMb: 128,
			uploadMaxMb: 64,
			opcacheEnabled: true,
			extensions: ['mbstring', 'pdo_mysql', 'gd', 'curl'],
			activePools: 0
		}
	]
};

export const INITIAL_HOSTING_TENANTS_DATA: HostingTenantsData = {
	packages: [
		{
			id: 'pkg-starter',
			name: 'Starter Shared (5 GB)',
			diskQuotaGb: 5,
			bandwidthGb: 100,
			maxInodes: 100_000,
			maxDomains: 2,
			maxDatabases: 3,
			maxMailboxes: 5,
			cpuCoresLimit: 1,
			ramLimitGb: 1,
			features: {
				sshAccess: false,
				wpStaging: false,
				gitWebhooks: false,
				redisCache: false,
				cronJobs: true,
				webmailSso: true
			}
		},
		{
			id: 'pkg-business',
			name: 'Business WP (25 GB)',
			diskQuotaGb: 25,
			bandwidthGb: 500,
			maxInodes: 300_000,
			maxDomains: 10,
			maxDatabases: 15,
			maxMailboxes: 25,
			cpuCoresLimit: 2,
			ramLimitGb: 2,
			features: {
				sshAccess: true,
				wpStaging: true,
				gitWebhooks: true,
				redisCache: true,
				cronJobs: true,
				webmailSso: true
			}
		},
		{
			id: 'pkg-agency',
			name: 'Agency Pro (100 GB)',
			diskQuotaGb: 100,
			bandwidthGb: 2000,
			maxInodes: 1_000_000,
			maxDomains: 50,
			maxDatabases: 100,
			maxMailboxes: 150,
			cpuCoresLimit: 4,
			ramLimitGb: 4,
			features: {
				sshAccess: true,
				wpStaging: true,
				gitWebhooks: true,
				redisCache: true,
				cronJobs: true,
				webmailSso: true
			}
		}
	],
	tenants: [
		{
			id: 'ten-1',
			username: 'tokobagus',
			ownerEmail: 'owner@tokobagus.id',
			primaryDomain: 'tokobagus.id',
			addonDomains: ['promo.tokobagus.id', 'blog.tokobagus.id'],
			packageId: 'pkg-business',
			diskUsedGb: 8.4,
			bandwidthUsedGb: 142,
			inodesUsed: 64_200,
			domainsCount: 3,
			databasesCount: 2,
			mailboxesCount: 6,
			status: 'active',
			isReseller: false,
			isolatedCgroup: true,
			lastBackupArchive: 'cpmove-tokobagus-20261229.tar.zst (2.1 GB)',
			createdAt: '2026-10-12'
		},
		{
			id: 'ten-2',
			username: 'acme_agency',
			ownerEmail: 'ops@acme.id',
			primaryDomain: 'acme.id',
			addonDomains: ['portal.acme.id', 'shop.acme.id'],
			packageId: 'pkg-agency',
			diskUsedGb: 24.1,
			bandwidthUsedGb: 488,
			inodesUsed: 182_400,
			domainsCount: 11,
			databasesCount: 9,
			mailboxesCount: 18,
			status: 'active',
			isReseller: true,
			resellerMaxAccounts: 20,
			isolatedCgroup: true,
			lastBackupArchive: 'cpmove-acme_agency-20261228.tar.zst (6.4 GB)',
			createdAt: '2026-11-03'
		},
		{
			id: 'ten-3',
			username: 'kopikita',
			ownerEmail: 'hello@kopikita.co.id',
			primaryDomain: 'kopikita.co.id',
			addonDomains: [],
			packageId: 'pkg-starter',
			diskUsedGb: 1.9,
			bandwidthUsedGb: 24,
			inodesUsed: 18_500,
			domainsCount: 1,
			databasesCount: 1,
			mailboxesCount: 2,
			status: 'active',
			isReseller: false,
			isolatedCgroup: true,
			createdAt: '2026-12-08'
		}
	],
	cgroupIsolationDefault: true,
	billingWebhookUrl: 'https://billing.vpanel.dev/modules/servers/vpanel/callback',
	provisioningApiKeyPrefix: 'vp_whm_8a3f...91e2',
	billingLogs: [
		{
			id: 'blg-1',
			timestamp: '2026-12-29 09:42:11',
			provider: 'WHMCS',
			action: 'UpgradePackage → Business WP (25 GB)',
			account: 'tokobagus',
			status: 'ok'
		},
		{
			id: 'blg-2',
			timestamp: '2026-12-28 16:15:02',
			provider: 'FOSSBilling',
			action: 'CreateAccount (Starter Shared)',
			account: 'kopikita',
			status: 'ok'
		}
	]
};

export const INITIAL_HOST_SECURITY: HostSecurityConfig = {
	sshPasswordAuthDisabled: false,
	sshRootLoginDisabled: false,
	sshPort: 22,
	unattendedSecurityUpdates: false,
	kernelSysctlHardened: true,
	panelTwoFactorRequired: false,
	panelSessionTimeoutMins: 60,
	panelIpAllowlist: [],
	lastAuditAt: 'Just now'
};

export const INITIAL_SETTINGS: PanelSettings = {
	hostname: 'vps-jkt-01.vpanel.dev',
	timezone: 'Asia/Jakarta',
	panelPort: 8443,
	customerPortalPort: 2083,
	registryUrl: 'https://raw.githubusercontent.com/supardi-net/vpanel/main/registry/index.json',
	registryChannel: 'stable',
	autoVerifySignatures: true,
	autoCleanPluginCache: true,
	firewallEnabled: true,
	defaultInboundPolicy: 'deny'
};

export const INITIAL_ACTIVITIES: ActivityEvent[] = [
	{
		id: 'act-1',
		timestamp: '11:42',
		actor: 'vpaneld',
		category: 'plugin',
		message: 'Update available for Nginx & Auto-SSL plugin (v1.3.0 → v1.4.0)',
		tone: 'info'
	},
	{
		id: 'act-2',
		timestamp: '11:30',
		actor: 'cron',
		category: 'system',
		message: 'Cron job "Prune Temporary Upload Cache" completed with exit code 0',
		tone: 'ok'
	},
	{
		id: 'act-3',
		timestamp: '10:15',
		actor: 'sshd',
		category: 'security',
		message: 'SSH publickey login accepted for user deploy',
		tone: 'ok'
	},
	{
		id: 'act-4',
		timestamp: 'Yesterday',
		actor: 'supardi',
		category: 'plugin',
		message: 'Fail2Ban Intrusion Shield plugin temporarily disabled',
		tone: 'warn'
	}
];

export const INITIAL_MAIL_DATA: MailServerData = {
	domains: [
		{
			id: 'md-1',
			domain: 'vpanel.dev',
			defaultQuotaGb: 5,
			maxMailboxes: 50,
			rateLimitPerHour: 200,
			catchAll: false,
			dkimSelector: 'vp2026',
			dkimBits: 2048,
			dkimPublicKey:
				'v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA7xK9mN2p...QIDAQAB',
			dnsVerified: { mx: true, spf: true, dkim: true, dmarc: true },
			status: 'active',
			createdAt: '2026-12-12'
		},
		{
			id: 'md-2',
			domain: 'acme.id',
			defaultQuotaGb: 5,
			maxMailboxes: 25,
			rateLimitPerHour: 120,
			catchAll: true,
			dkimSelector: 'vp2026',
			dkimBits: 2048,
			dkimPublicKey:
				'v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA9pL4zR8v...QIDAQAB',
			dnsVerified: { mx: true, spf: true, dkim: true, dmarc: false },
			status: 'active',
			createdAt: '2026-12-19'
		}
	],
	mailboxes: [
		{
			id: 'mb-1',
			localPart: 'admin',
			domain: 'vpanel.dev',
			address: 'admin@vpanel.dev',
			usedMb: 1240,
			quotaGb: 5,
			status: 'active',
			createdAt: '2026-12-12'
		},
		{
			id: 'mb-2',
			localPart: 'noreply',
			domain: 'vpanel.dev',
			address: 'noreply@vpanel.dev',
			usedMb: 180,
			quotaGb: 2,
			status: 'active',
			createdAt: '2026-12-14'
		},
		{
			id: 'mb-3',
			localPart: 'billing',
			domain: 'acme.id',
			address: 'billing@acme.id',
			usedMb: 840,
			quotaGb: 5,
			status: 'active',
			createdAt: '2026-12-19'
		}
	],
	aliases: [
		{
			id: 'al-1',
			source: 'postmaster@vpanel.dev',
			destination: 'admin@vpanel.dev',
			domain: 'vpanel.dev',
			enabled: true
		},
		{
			id: 'al-2',
			source: 'finance@acme.id',
			destination: 'billing@acme.id',
			domain: 'acme.id',
			enabled: true
		}
	],
	queue: [
		{
			id: 'Q9F42A1B',
			sender: 'noreply@vpanel.dev',
			recipient: 'webhook@legacy-client.example',
			sizeKb: 42,
			status: 'deferred',
			reason: '451 4.7.1 Greylisted, please retry in 5 minutes',
			queuedAt: '11:41'
		}
	],
	antiSpam: {
		preset: 'standard',
		rspamdEnabled: true,
		greylisting: true,
		clamavEnabled: false,
		addHeaderScore: 6.0,
		rejectScore: 15.0,
		allowlist: ['trusted-partner.com', '10.0.0.0/8'],
		blocklist: ['spam-relay.bad', '185.220.101.0/24']
	},
	smtp: {
		enforceTls13: true,
		submissionPort587: true,
		smtpsPort465: true,
		imapsPort993: true,
		mtaStsEnabled: true,
		maxMessageSizeMb: 25,
		globalRateLimitPerHour: 500,
		relayEnabled: false,
		relayHost: 'email-smtp.ap-southeast-1.amazonaws.com',
		relayPort: 587,
		relayUsername: ''
	},
	logs: [
		{
			id: 'ml-1',
			timestamp: '11:46:12',
			service: 'postfix',
			level: 'info',
			message: '250 2.0.0 Ok: queued as A83C12 (admin@vpanel.dev -> ops@client.io, TLSv1.3)'
		},
		{
			id: 'ml-2',
			timestamp: '11:44:50',
			service: 'rspamd',
			level: 'warn',
			message: 'Rejected message from 193.142.146.35 (score 18.4 / 15.0, R_SPF_FAIL, BAYES_SPAM)'
		},
		{
			id: 'ml-3',
			timestamp: '11:43:09',
			service: 'dovecot',
			level: 'info',
			message: 'imap-login: Login user=<admin@vpanel.dev>, method=PLAIN, TLSv1.3'
		},
		{
			id: 'ml-4',
			timestamp: '11:41:02',
			service: 'postfix',
			level: 'warn',
			message: 'Q9F42A1B deferred: host mx.legacy-client.example said 451 4.7.1 Greylisted'
		}
	],
	spamBlockedPercent: 98.4,
	sent24h: 1284
};

export const INITIAL_NGINX_DATA: NginxData = {
	sites: [
		{
			id: 'nx-1',
			domain: 'app.vpanel.dev',
			type: 'reverse-proxy',
			upstream: '127.0.0.1:3000',
			ssl: {
				enabled: true,
				provider: 'letsencrypt',
				expiresDays: 62,
				forceHttps: true,
				hsts: true,
				http3: true
			},
			security: {
				wafEnabled: true,
				rateLimitRps: 60,
				securityHeaders: true,
				blockBadBots: true
			},
			status: 'active',
			traffic24h: '4.8 GB',
			customDirectives: 'proxy_read_timeout 60s;\nproxy_buffering off;'
		},
		{
			id: 'nx-2',
			domain: 'api.vpanel.dev',
			type: 'load-balancer',
			upstream: '127.0.0.1:8080, 127.0.0.1:8081',
			ssl: {
				enabled: true,
				provider: 'letsencrypt',
				expiresDays: 62,
				forceHttps: true,
				hsts: true,
				http3: true
			},
			security: {
				wafEnabled: true,
				rateLimitRps: 120,
				securityHeaders: true,
				blockBadBots: true
			},
			status: 'active',
			traffic24h: '11.2 GB',
			customDirectives: 'client_max_body_size 32m;'
		},
		{
			id: 'nx-3',
			domain: 'docs.vpanel.dev',
			type: 'static',
			upstream: '/var/www/docs',
			ssl: {
				enabled: true,
				provider: 'letsencrypt',
				expiresDays: 14,
				forceHttps: true,
				hsts: true,
				http3: false
			},
			security: {
				wafEnabled: false,
				rateLimitRps: 200,
				securityHeaders: true,
				blockBadBots: true
			},
			status: 'active',
			traffic24h: '890 MB',
			customDirectives: 'expires 7d;\nadd_header Cache-Control "public, immutable";'
		}
	],
	globalSecurity: {
		preset: 'recommended',
		http3Quic: true,
		brotliLevel: 5,
		serverTokensOff: true,
		tlsMinVersion: '1.3',
		clientMaxBodyMb: 32,
		defaultRateLimitRps: 60
	},
	logs: [
		{
			id: 'nxl-1',
			timestamp: '11:46:21',
			domain: 'api.vpanel.dev',
			status: 200,
			method: 'POST',
			path: '/v1/auth/session',
			ip: '114.122.41.18',
			category: 'access'
		},
		{
			id: 'nxl-2',
			timestamp: '11:45:03',
			domain: 'app.vpanel.dev',
			status: 403,
			method: 'GET',
			path: '/.env',
			ip: '193.142.146.35',
			category: 'waf',
			note: 'Blocked by WAF rule: sensitive-file-probe'
		},
		{
			id: 'nxl-3',
			timestamp: '11:44:12',
			domain: 'api.vpanel.dev',
			status: 429,
			method: 'POST',
			path: '/v1/login',
			ip: '45.155.205.91',
			category: 'waf',
			note: 'Rate limit exceeded (120 req/s)'
		},
		{
			id: 'nxl-4',
			timestamp: '11:41:50',
			domain: 'docs.vpanel.dev',
			status: 200,
			method: 'GET',
			path: '/getting-started',
			ip: '103.28.11.4',
			category: 'access'
		}
	]
};

export const INITIAL_POSTGRES_DATA: PostgresData = {
	version: '17.2',
	databases: [
		{
			id: 'pgd-1',
			name: 'saas_production',
			owner: 'saas_app',
			encoding: 'UTF8',
			sizeMb: 940,
			connections: 14,
			extensions: ['uuid-ossp', 'pg_trgm', 'pg_stat_statements'],
			lastBackup: '2 hours ago'
		},
		{
			id: 'pgd-2',
			name: 'billing_ledger',
			owner: 'billing_svc',
			encoding: 'UTF8',
			sizeMb: 380,
			connections: 4,
			extensions: ['uuid-ossp', 'pgcrypto'],
			lastBackup: '2 hours ago'
		}
	],
	roles: [
		{
			id: 'pgr-1',
			name: 'saas_app',
			canLogin: true,
			superuser: false,
			createDb: false,
			connectionLimit: 60,
			authMethod: 'scram-sha-256'
		},
		{
			id: 'pgr-2',
			name: 'billing_svc',
			canLogin: true,
			superuser: false,
			createDb: false,
			connectionLimit: 25,
			authMethod: 'scram-sha-256'
		},
		{
			id: 'pgr-3',
			name: 'postgres',
			canLogin: true,
			superuser: true,
			createDb: true,
			connectionLimit: -1,
			authMethod: 'scram-sha-256'
		}
	],
	hbaRules: [
		{
			id: 'hba-1',
			type: 'local',
			database: 'all',
			user: 'postgres',
			address: 'unix-socket',
			method: 'scram-sha-256',
			comment: 'Local superuser maintenance'
		},
		{
			id: 'hba-2',
			type: 'hostssl',
			database: 'saas_production',
			user: 'saas_app',
			address: '127.0.0.1/32',
			method: 'scram-sha-256',
			comment: 'Localhost TLS app pool'
		},
		{
			id: 'hba-3',
			type: 'hostssl',
			database: 'all',
			user: 'all',
			address: '10.10.0.0/16',
			method: 'scram-sha-256',
			comment: 'Private VPC internal cluster'
		}
	],
	backups: [
		{
			id: 'pgb-1',
			database: 'saas_production',
			filename: 'saas_production_20261229_1000.dump',
			sizeMb: 218,
			format: 'custom',
			createdAt: 'Today, 10:00'
		},
		{
			id: 'pgb-2',
			database: 'billing_ledger',
			filename: 'billing_ledger_20261229_1000.sql.gz',
			sizeMb: 64,
			format: 'sql.gz',
			createdAt: 'Today, 10:00'
		}
	],
	tuning: {
		preset: 'web-balanced',
		sharedBuffersMb: 2048,
		effectiveCacheMb: 6144,
		workMemMb: 16,
		maxConnections: 100,
		sslRequired: true,
		listenAddress: '127.0.0.1',
		logMinDurationMs: 500
	}
};

export const INITIAL_DOCKER_DATA: DockerData = {
	engineVersion: '27.4.1',
	containers: [
		{
			id: 'cnt-1',
			name: 'api-gateway',
			image: 'ghcr.io/acme/api:2.4',
			stackName: 'core-saas',
			status: 'running',
			ports: '127.0.0.1:8080->8080/tcp',
			cpuPercent: 3.2,
			memoryMb: 142,
			memoryLimitMb: 512,
			restartPolicy: 'unless-stopped',
			readOnlyRootFs: true,
			nonRootUser: true,
			envVars: [
				{ key: 'NODE_ENV', value: 'production' },
				{ key: 'PORT', value: '8080' },
				{ key: 'DATABASE_URL', value: 'postgres://saas_app:****@127.0.0.1:5432/saas_production', secret: true }
			],
			logs: [
				'2026-12-29T11:44:01Z INFO listening on 0.0.0.0:8080 (non-root uid=1000)',
				'2026-12-29T11:45:12Z INFO healthcheck /healthz 200 OK (1.8ms)'
			]
		},
		{
			id: 'cnt-2',
			name: 'worker-queue',
			image: 'ghcr.io/acme/worker:2.4',
			stackName: 'core-saas',
			status: 'running',
			ports: 'internal',
			cpuPercent: 1.8,
			memoryMb: 96,
			memoryLimitMb: 512,
			restartPolicy: 'unless-stopped',
			readOnlyRootFs: true,
			nonRootUser: true,
			envVars: [
				{ key: 'CONCURRENCY', value: '8' },
				{ key: 'REDIS_URL', value: 'redis://127.0.0.1:6379/0', secret: true }
			],
			logs: [
				'2026-12-29T11:43:00Z INFO processed 142 background jobs in 1.2s',
				'2026-12-29T11:45:00Z INFO worker heartbeat ok'
			]
		},
		{
			id: 'cnt-3',
			name: 'uptime-kuma',
			image: 'louislam/uptime-kuma:1',
			stackName: 'observability',
			status: 'running',
			ports: '127.0.0.1:3001->3001/tcp',
			cpuPercent: 0.6,
			memoryMb: 118,
			memoryLimitMb: 256,
			restartPolicy: 'unless-stopped',
			readOnlyRootFs: false,
			nonRootUser: true,
			envVars: [{ key: 'TZ', value: 'Asia/Jakarta' }],
			logs: ['2026-12-29T11:40:10Z INFO all 6 monitors UP (100% 24h)']
		}
	],
	stacks: [
		{
			id: 'stk-1',
			name: 'core-saas',
			status: 'running',
			servicesCount: 2,
			updatedAt: '2026-12-27 14:20',
			composeYaml: `services:
  api-gateway:
    image: ghcr.io/acme/api:2.4
    restart: unless-stopped
    read_only: true
    security_opt:
      - no-new-privileges:true
    ports:
      - "127.0.0.1:8080:8080"
  worker-queue:
    image: ghcr.io/acme/worker:2.4
    restart: unless-stopped
    read_only: true`
		},
		{
			id: 'stk-2',
			name: 'observability',
			status: 'running',
			servicesCount: 1,
			updatedAt: '2026-12-22 09:00',
			composeYaml: `services:
  uptime-kuma:
    image: louislam/uptime-kuma:1
    restart: unless-stopped
    ports:
      - "127.0.0.1:3001:3001"
    volumes:
      - kuma-data:/app/data`
		}
	],
	images: [
		{
			id: 'img-1',
			repository: 'ghcr.io/acme/api',
			tag: '2.4',
			sizeMb: 148,
			inUse: true,
			createdAt: '3d ago',
			scan: {
				scannedAt: 'Today, 10:15',
				scanner: 'trivy',
				critical: 0,
				high: 0,
				medium: 2,
				low: 4,
				runsAsRoot: false,
				usesLatestTag: false,
				leakedSecrets: 0,
				signedCosign: true,
				cves: [
					{
						id: 'CVE-2025-19042',
						pkg: 'musl',
						installedVersion: '1.2.4-r2',
						fixedVersion: '1.2.5-r0',
						severity: 'medium',
						title: 'Minor DNS resolver buffer handling edge case in musl libc'
					}
				]
			}
		},
		{
			id: 'img-2',
			repository: 'ghcr.io/acme/worker',
			tag: '2.4',
			sizeMb: 132,
			inUse: true,
			createdAt: '3d ago',
			scan: {
				scannedAt: 'Today, 10:15',
				scanner: 'trivy',
				critical: 0,
				high: 1,
				medium: 1,
				low: 2,
				runsAsRoot: false,
				usesLatestTag: false,
				leakedSecrets: 0,
				signedCosign: true,
				recommendedTag: '2.4.1',
				cves: [
					{
						id: 'CVE-2025-24881',
						pkg: 'undici',
						installedVersion: '6.19.2',
						fixedVersion: '6.21.1',
						severity: 'high',
						title: 'HTTP header CRLF injection on untrusted redirect targets'
					}
				]
			}
		},
		{
			id: 'img-3',
			repository: 'louislam/uptime-kuma',
			tag: '1',
			sizeMb: 412,
			inUse: true,
			createdAt: '12d ago',
			scan: {
				scannedAt: 'Today, 10:15',
				scanner: 'trivy',
				critical: 1,
				high: 2,
				medium: 5,
				low: 9,
				runsAsRoot: true,
				usesLatestTag: false,
				leakedSecrets: 0,
				signedCosign: false,
				recommendedTag: '1.23.16-alpine',
				cves: [
					{
						id: 'CVE-2025-31133',
						pkg: 'openssl',
						installedVersion: '3.0.13',
						fixedVersion: '3.0.16',
						severity: 'critical',
						title: 'Remote memory corruption in TLS certificate chain verification'
					},
					{
						id: 'CVE-2025-27210',
						pkg: 'nodejs',
						installedVersion: '20.14.0',
						fixedVersion: '20.18.2',
						severity: 'high',
						title: 'Path traversal bypass in Windows/POSIX path normalization'
					},
					{
						id: 'CVE-2025-21409',
						pkg: 'sqlite3',
						installedVersion: '3.45.1',
						fixedVersion: '3.47.2',
						severity: 'high',
						title: 'Heap overflow via crafted FTS5 query expression'
					}
				]
			}
		},
		{
			id: 'img-4',
			repository: 'ghcr.io/acme/api',
			tag: '2.3-old',
			sizeMb: 146,
			inUse: false,
			createdAt: '19d ago',
			scan: {
				scannedAt: '2d ago',
				scanner: 'trivy',
				critical: 2,
				high: 4,
				medium: 6,
				low: 8,
				runsAsRoot: false,
				usesLatestTag: false,
				leakedSecrets: 0,
				signedCosign: true,
				cves: [
					{
						id: 'CVE-2025-29927',
						pkg: 'openssl',
						installedVersion: '3.0.11',
						fixedVersion: '3.0.16',
						severity: 'critical',
						title: 'Outdated base image with unpatched OpenSSL vulnerability'
					}
				]
			}
		}
	],
	volumes: [
		{ name: 'kuma-data', driver: 'local', sizeMb: 84, inUse: true },
		{ name: 'api-uploads', driver: 'local', sizeMb: 420, inUse: true },
		{ name: 'staging-cache-old', driver: 'local', sizeMb: 215, inUse: false }
	],
	security: {
		liveRestore: true,
		blockPrivileged: true,
		iccDisabled: true,
		noNewPrivilegesDefault: true,
		logMaxSizeMb: 10,
		logMaxFiles: 3
	}
};

export const INITIAL_POWERDNS_DATA: PowerDnsData = {
	zones: [
		{
			id: 'zn-1',
			domain: 'vpanel.dev',
			dnssecEnabled: true,
			dsRecord: 'vpanel.dev. IN DS 41928 13 2 9F84B0C7E134D2A981C2E5F094B18D72A1C0E8F9B3D2A4E6C1F8B2A9D4E7C102',
			serial: '2026122901',
			records: [
				{ id: 'rec-1', type: 'A', name: '@', content: '103.184.210.42', ttl: 300 },
				{ id: 'rec-2', type: 'A', name: 'app', content: '103.184.210.42', ttl: 300 },
				{ id: 'rec-3', type: 'A', name: 'mail', content: '103.184.210.42', ttl: 300 },
				{ id: 'rec-4', type: 'MX', name: '@', content: 'mail.vpanel.dev.', ttl: 300, priority: 10 },
				{ id: 'rec-5', type: 'TXT', name: '@', content: 'v=spf1 mx ip4:103.184.210.42 -all', ttl: 300 },
				{ id: 'rec-6', type: 'CAA', name: '@', content: '0 issue "letsencrypt.org"', ttl: 3600 }
			]
		},
		{
			id: 'zn-2',
			domain: 'acme.id',
			dnssecEnabled: true,
			dsRecord: 'acme.id. IN DS 28314 13 2 3B71A2D9C081F5E489A2C1D7F3E0B8A4D2C9F1E5B7A3D8C2E6F0A4B9C1D2E3F4',
			serial: '2026122403',
			records: [
				{ id: 'rec-7', type: 'A', name: '@', content: '128.199.142.88', ttl: 300 },
				{ id: 'rec-8', type: 'CNAME', name: 'www', content: 'acme.id.', ttl: 300 },
				{ id: 'rec-9', type: 'MX', name: '@', content: 'mail.acme.id.', ttl: 300, priority: 10 }
			]
		}
	],
	config: {
		primaryNs: 'ns1.vpanel.dev',
		secondaryNs: 'ns2.vpanel.dev',
		defaultTtl: 300,
		axfrAllowedIps: ['128.199.142.88/32'],
		dnssecAlgorithm: 'ECDSAP256SHA256'
	}
};

export const INITIAL_BACKUP_DATA: S3BackupData = {
	targets: [
		{
			id: 'tgt-1',
			name: 'Cloudflare R2 (Jakarta)',
			provider: 'cloudflare-r2',
			endpoint: 'https://f91c2a.r2.cloudflarestorage.com',
			bucket: 'vpanel-prod-backups',
			status: 'connected',
			encrypted: true
		},
		{
			id: 'tgt-2',
			name: 'Backblaze B2 Offsite',
			provider: 'backblaze-b2',
			endpoint: 'https://s3.us-west-004.backblazeb2.com',
			bucket: 'vpanel-dr-archive',
			status: 'connected',
			encrypted: true
		}
	],
	policies: [
		{
			id: 'pol-1',
			name: 'nightly-full-sites',
			sources: '/var/www, /etc/nginx, /etc/vpanel',
			targetId: 'tgt-1',
			schedule: '0 2 * * *',
			retentionDaily: 7,
			retentionWeekly: 4,
			enabled: true,
			lastRun: 'Today, 02:00',
			lastSizeMb: 2140
		},
		{
			id: 'pol-2',
			name: 'hourly-postgres-dump',
			sources: 'postgres://all',
			targetId: 'tgt-1',
			schedule: '0 * * * *',
			retentionDaily: 14,
			retentionWeekly: 8,
			enabled: true,
			lastRun: 'Today, 11:00',
			lastSizeMb: 420
		}
	],
	snapshots: [
		{
			id: 'snap-1',
			shortId: '8f2c91a4',
			policyName: 'hourly-postgres-dump',
			targetName: 'Cloudflare R2 (Jakarta)',
			sizeMb: 420,
			dedupSavedPercent: 72,
			createdAt: 'Today, 11:00'
		},
		{
			id: 'snap-2',
			shortId: '3d91e7b2',
			policyName: 'nightly-full-sites',
			targetName: 'Cloudflare R2 (Jakarta)',
			sizeMb: 2140,
			dedupSavedPercent: 68,
			createdAt: 'Today, 02:00'
		},
		{
			id: 'snap-3',
			shortId: '7a40c2f8',
			policyName: 'nightly-full-sites',
			targetName: 'Backblaze B2 Offsite',
			sizeMb: 2118,
			dedupSavedPercent: 67,
			createdAt: 'Yesterday, 02:00'
		}
	],
	encryptionFingerprint: 'AES-256-GCM · KeyID: vp-restic-9f42a8c1',
	lastIntegrityCheck: 'Today, 04:15 (0 errors)'
};

export const INITIAL_REDIS_DATA: RedisData = {
	version: '7.4.1',
	memoryUsedMb: 58,
	maxMemoryMb: 512,
	evictionPolicy: 'allkeys-lru',
	hitRatioPercent: 96.8,
	totalKeys: 18420,
	persistenceMode: 'rdb',
	disableDefaultUser: true,
	bindLocalhostOnly: true,
	aclUsers: [
		{
			id: 'racl-1',
			username: 'app_cache',
			keyPattern: '~cache:*',
			permissions: '+@read +@write -@dangerous',
			enabled: true,
			connections: 8
		},
		{
			id: 'racl-2',
			username: 'bullmq_worker',
			keyPattern: '~bull:*',
			permissions: '+@all -@dangerous -@admin',
			enabled: true,
			connections: 4
		}
	],
	slowlog: [
		{
			id: 'rsl-1',
			timestamp: '11:42:18',
			durationMs: 14.2,
			command: 'KEYS cache:session:* (replace with SCAN)',
			client: '127.0.0.1:49210'
		},
		{
			id: 'rsl-2',
			timestamp: '11:31:04',
			durationMs: 11.8,
			command: 'HGETALL bull:email-queue:meta',
			client: '127.0.0.1:48802'
		}
	]
};

export const INITIAL_FAIL2BAN_DATA: Fail2BanData = {
	backend: 'nftables',
	preset: 'standard',
	recidiveEnabled: true,
	jails: [
		{
			id: 'j-1',
			name: 'sshd',
			service: 'OpenSSH (Port 22)',
			enabled: true,
			maxRetry: 5,
			findTimeMins: 10,
			banTimeMins: 60,
			currentlyBanned: 11,
			totalBanned24h: 34
		},
		{
			id: 'j-2',
			name: 'nginx-botsearch',
			service: 'Nginx HTTP / Probes',
			enabled: true,
			maxRetry: 10,
			findTimeMins: 5,
			banTimeMins: 120,
			currentlyBanned: 4,
			totalBanned24h: 12
		},
		{
			id: 'j-3',
			name: 'postfix-sasl',
			service: 'Mail SMTP Auth',
			enabled: true,
			maxRetry: 5,
			findTimeMins: 10,
			banTimeMins: 180,
			currentlyBanned: 2,
			totalBanned24h: 5
		},
		{
			id: 'j-4',
			name: 'dovecot',
			service: 'Mail IMAP Auth',
			enabled: false,
			maxRetry: 5,
			findTimeMins: 10,
			banTimeMins: 120,
			currentlyBanned: 0,
			totalBanned24h: 0
		}
	],
	bannedIps: [
		{
			id: 'ban-1',
			ip: '45.155.205.91',
			jail: 'sshd',
			attempts: 12,
			bannedAt: '11:18',
			expiresIn: '42 mins',
			country: 'RU'
		},
		{
			id: 'ban-2',
			ip: '193.142.146.35',
			jail: 'nginx-botsearch',
			attempts: 28,
			bannedAt: '11:05',
			expiresIn: '55 mins',
			country: 'NL'
		},
		{
			id: 'ban-3',
			ip: '185.220.101.45',
			jail: 'postfix-sasl',
			attempts: 9,
			bannedAt: '10:40',
			expiresIn: '1h 55m',
			country: 'DE'
		}
	],
	ignoreIps: ['127.0.0.1/8', '::1', '114.122.41.18/32'],
	logs: [
		{ id: 'fl-1', timestamp: '11:18:04', action: 'BAN', jail: 'sshd', ip: '45.155.205.91' },
		{ id: 'fl-2', timestamp: '11:05:22', action: 'BAN', jail: 'nginx-botsearch', ip: '193.142.146.35' },
		{ id: 'fl-3', timestamp: '10:52:10', action: 'UNBAN', jail: 'sshd', ip: '91.240.118.14' },
		{ id: 'fl-4', timestamp: '10:40:19', action: 'BAN', jail: 'postfix-sasl', ip: '185.220.101.45' }
	]
};

function buildPluginSet(enabledIds: string[], installedDisabledIds: string[] = []): PluginManifest[] {
	return structuredClone(INITIAL_PLUGINS).map((p) => {
		if (enabledIds.includes(p.id)) {
			return {
				...p,
				status: 'installed' as const,
				enabled: true,
				progress: 100,
				installedAt: p.installedAt ?? '2026-12-22 10:30'
			};
		}
		if (installedDisabledIds.includes(p.id)) {
			return {
				...p,
				status: 'installed' as const,
				enabled: false,
				progress: 100,
				installedAt: p.installedAt ?? '2026-12-20 14:05'
			};
		}
		return {
			...p,
			status: 'available' as const,
			enabled: false,
			progress: 0,
			installedAt: undefined
		};
	});
}

export function createBlankServerNode(input: {
	id: string;
	name: string;
	hostname: string;
	ipv4: string;
	region: string;
	os: string;
	provider?: string;
	connectionMode: ServerNodeState['connectionMode'];
}): ServerNodeState {
	const summary: SystemSummary = {
		...structuredClone(INITIAL_SYSTEM_SUMMARY),
		hostname: input.hostname,
		ipv4: input.ipv4,
		region: input.region,
		os: input.os,
		uptimeSeconds: 1840,
		cpuCores: 2,
		totalMemoryGb: 4,
		totalDiskGb: 80,
		usedDiskGb: 11.4
	};
	return {
		id: input.id,
		name: input.name,
		provider: input.provider ?? 'Custom VPS',
		status: 'online',
		connectionMode: input.connectionMode,
		agentVersion: '0.1.0-agent',
		system: summary,
		metrics: {
			cpuPercent: 9,
			ramPercent: 18,
			ramUsedGb: 0.72,
			diskPercent: 14.2,
			diskUsedGb: 11.4,
			netInMbps: 2.4,
			netOutMbps: 3.1,
			loadAvg: [0.11, 0.14, 0.12],
			history: structuredClone(INITIAL_METRIC_HISTORY).map((h) => ({
				...h,
				cpu: Math.max(4, Math.round(h.cpu * 0.45)),
				ram: Math.max(12, Math.round(h.ram * 0.5))
			}))
		},
		plugins: buildPluginSet([]),
		mail: {
			...structuredClone(INITIAL_MAIL_DATA),
			domains: [],
			mailboxes: [],
			aliases: [],
			queue: [],
			sent24h: 0
		},
		nginx: {
			...structuredClone(INITIAL_NGINX_DATA),
			sites: [],
			logs: []
		},
		postgres: {
			...structuredClone(INITIAL_POSTGRES_DATA),
			databases: [],
			backups: []
		},
		docker: {
			...structuredClone(INITIAL_DOCKER_DATA),
			containers: [],
			stacks: [],
			images: [],
			volumes: []
		},
		powerdns: {
			...structuredClone(INITIAL_POWERDNS_DATA),
			zones: []
		},
		backup: {
			...structuredClone(INITIAL_BACKUP_DATA),
			policies: [],
			snapshots: []
		},
		redis: structuredClone(INITIAL_REDIS_DATA),
		fail2ban: structuredClone(INITIAL_FAIL2BAN_DATA),
		mariadb: {
			...structuredClone(INITIAL_MARIADB_DATA),
			databases: [],
			users: [],
			slowQueries: []
		},
		phpWp: {
			...structuredClone(INITIAL_PHP_WORDPRESS_DATA),
			sites: []
		},
		hosting: {
			...structuredClone(INITIAL_HOSTING_TENANTS_DATA),
			tenants: []
		},
		services: structuredClone(INITIAL_SERVICES).filter((s) => !s.managedByPlugin),
		files: structuredClone(INITIAL_FILES),
		cronJobs: structuredClone(INITIAL_CRON_JOBS).slice(0, 2),
		users: structuredClone(INITIAL_USERS).slice(0, 2),
		sshKeys: structuredClone(INITIAL_SSH_KEYS).slice(0, 1),
		firewallRules: structuredClone(INITIAL_FIREWALL_RULES).filter((r) => !r.managedByPlugin),
		security: structuredClone(INITIAL_HOST_SECURITY),
		sessions: structuredClone(INITIAL_SESSIONS),
		apiTokens: structuredClone(INITIAL_API_TOKENS),
		auditLogs: structuredClone(INITIAL_AUDIT_LOGS),
		osUpdates: structuredClone(INITIAL_OS_UPDATES),
		alertChannels: structuredClone(INITIAL_ALERT_CHANNELS),
		mailer: structuredClone(INITIAL_SYSTEM_MAILER),
		ftpAccounts: structuredClone(INITIAL_FTP_ACCOUNTS),
		deployWebhooks: structuredClone(INITIAL_DEPLOY_WEBHOOKS),
		settings: {
			...structuredClone(INITIAL_SETTINGS),
			hostname: input.hostname
		},
		activities: [
			{
				id: `act-init-${input.id}`,
				timestamp: 'Just now',
				actor: 'vpaneld',
				category: 'system',
				message: `Connected node ${input.hostname} (${input.connectionMode}) with zero plugins installed`,
				tone: 'ok'
			}
		]
	};
}

export function createInitialPersistedState(): PersistedPanelState {
	const primaryNode: ServerNodeState = {
		id: 'srv-jkt-01',
		name: 'Jakarta Web Primary',
		provider: 'Local Primary',
		status: 'online',
		connectionMode: 'local',
		agentVersion: '0.1.0-core',
		system: structuredClone(INITIAL_SYSTEM_SUMMARY),
		metrics: {
			cpuPercent: 22,
			ramPercent: 36,
			ramUsedGb: 2.88,
			diskPercent: 21.8,
			diskUsedGb: 34.8,
			netInMbps: 14.9,
			netOutMbps: 27.6,
			loadAvg: [0.42, 0.38, 0.31],
			history: structuredClone(INITIAL_METRIC_HISTORY)
		},
		plugins: structuredClone(INITIAL_PLUGINS),
		mail: structuredClone(INITIAL_MAIL_DATA),
		nginx: structuredClone(INITIAL_NGINX_DATA),
		postgres: structuredClone(INITIAL_POSTGRES_DATA),
		docker: structuredClone(INITIAL_DOCKER_DATA),
		powerdns: structuredClone(INITIAL_POWERDNS_DATA),
		backup: structuredClone(INITIAL_BACKUP_DATA),
		redis: structuredClone(INITIAL_REDIS_DATA),
		fail2ban: structuredClone(INITIAL_FAIL2BAN_DATA),
		mariadb: structuredClone(INITIAL_MARIADB_DATA),
		phpWp: structuredClone(INITIAL_PHP_WORDPRESS_DATA),
		hosting: structuredClone(INITIAL_HOSTING_TENANTS_DATA),
		services: structuredClone(INITIAL_SERVICES),
		files: structuredClone(INITIAL_FILES),
		cronJobs: structuredClone(INITIAL_CRON_JOBS),
		users: structuredClone(INITIAL_USERS),
		sshKeys: structuredClone(INITIAL_SSH_KEYS),
		firewallRules: structuredClone(INITIAL_FIREWALL_RULES),
		security: structuredClone(INITIAL_HOST_SECURITY),
		sessions: structuredClone(INITIAL_SESSIONS),
		apiTokens: structuredClone(INITIAL_API_TOKENS),
		auditLogs: structuredClone(INITIAL_AUDIT_LOGS),
		osUpdates: structuredClone(INITIAL_OS_UPDATES),
		alertChannels: structuredClone(INITIAL_ALERT_CHANNELS),
		mailer: structuredClone(INITIAL_SYSTEM_MAILER),
		ftpAccounts: structuredClone(INITIAL_FTP_ACCOUNTS),
		deployWebhooks: structuredClone(INITIAL_DEPLOY_WEBHOOKS),
		settings: structuredClone(INITIAL_SETTINGS),
		activities: structuredClone(INITIAL_ACTIVITIES)
	};

	const mailEdgeNode: ServerNodeState = {
		id: 'srv-sgp-02',
		name: 'Singapore Mail & DNS',
		provider: 'DigitalOcean',
		status: 'online',
		connectionMode: 'mtls-agent',
		agentVersion: '0.1.0-agent',
		system: {
			...structuredClone(INITIAL_SYSTEM_SUMMARY),
			hostname: 'edge-sgp-02.vpanel.dev',
			os: 'Debian 12.8 (Bookworm)',
			kernel: '6.1.0-28-amd64',
			ipv4: '128.199.142.88',
			region: 'Singapore (sg-sin-1)',
			uptimeSeconds: 2_912_400,
			cpuModel: 'Intel Xeon Platinum 2 vCPU',
			cpuCores: 2,
			totalMemoryGb: 4,
			totalDiskGb: 80,
			usedDiskGb: 21.6
		},
		metrics: {
			cpuPercent: 14,
			ramPercent: 41,
			ramUsedGb: 1.64,
			diskPercent: 27.0,
			diskUsedGb: 21.6,
			netInMbps: 8.2,
			netOutMbps: 11.4,
			loadAvg: [0.21, 0.19, 0.17],
			history: structuredClone(INITIAL_METRIC_HISTORY).map((h) => ({
				...h,
				cpu: Math.max(6, Math.round(h.cpu * 0.65)),
				ram: Math.min(80, h.ram + 5)
			}))
		},
		plugins: buildPluginSet(['mail-suite', 'powerdns']),
		mail: structuredClone(INITIAL_MAIL_DATA),
		nginx: structuredClone(INITIAL_NGINX_DATA),
		postgres: structuredClone(INITIAL_POSTGRES_DATA),
		docker: structuredClone(INITIAL_DOCKER_DATA),
		powerdns: structuredClone(INITIAL_POWERDNS_DATA),
		backup: structuredClone(INITIAL_BACKUP_DATA),
		redis: structuredClone(INITIAL_REDIS_DATA),
		fail2ban: structuredClone(INITIAL_FAIL2BAN_DATA),
		mariadb: structuredClone(INITIAL_MARIADB_DATA),
		phpWp: structuredClone(INITIAL_PHP_WORDPRESS_DATA),
		hosting: structuredClone(INITIAL_HOSTING_TENANTS_DATA),
		services: [
			...structuredClone(INITIAL_SERVICES).filter((s) => !s.managedByPlugin),
			{
				name: 'postfix.service',
				description: 'Postfix Mail Transport Agent (Plugin: mail-suite)',
				status: 'active',
				enabledAtBoot: true,
				memoryMb: 112.0,
				cpuPercent: 0.6,
				pid: 1842,
				uptime: '33d 17h 00m',
				managedByPlugin: 'mail-suite',
				logs: ['Dec 29 11:44:02 edge-sgp-02 postfix/qmgr[1842]: queue active (0 deferred)']
			},
			{
				name: 'pdns.service',
				description: 'PowerDNS Authoritative Server (Plugin: powerdns)',
				status: 'active',
				enabledAtBoot: true,
				memoryMb: 42.0,
				cpuPercent: 0.2,
				pid: 1920,
				uptime: '33d 17h 00m',
				managedByPlugin: 'powerdns',
				logs: ['Dec 29 11:45:11 edge-sgp-02 pdns_server[1920]: DNSSEC zones verified (3/3)']
			}
		],
		files: structuredClone(INITIAL_FILES),
		cronJobs: structuredClone(INITIAL_CRON_JOBS).slice(0, 2),
		users: structuredClone(INITIAL_USERS).slice(0, 2),
		sshKeys: structuredClone(INITIAL_SSH_KEYS),
		firewallRules: [
			...structuredClone(INITIAL_FIREWALL_RULES).filter((r) => !r.managedByPlugin),
			{
				id: 'fw-sgp-mail',
				port: '25, 465, 587, 993',
				protocol: 'tcp',
				direction: 'in',
				action: 'allow',
				source: 'Anywhere',
				comment: 'Auto-rule for Mail Server plugin',
				enabled: true,
				managedByPlugin: 'mail-suite'
			},
			{
				id: 'fw-sgp-dns',
				port: '53',
				protocol: 'any',
				direction: 'in',
				action: 'allow',
				source: 'Anywhere',
				comment: 'Auto-rule for PowerDNS plugin',
				enabled: true,
				managedByPlugin: 'powerdns'
			}
		],
		security: {
			...structuredClone(INITIAL_HOST_SECURITY),
			sshPasswordAuthDisabled: true,
			unattendedSecurityUpdates: true
		},
		sessions: structuredClone(INITIAL_SESSIONS),
		apiTokens: structuredClone(INITIAL_API_TOKENS),
		auditLogs: structuredClone(INITIAL_AUDIT_LOGS),
		osUpdates: structuredClone(INITIAL_OS_UPDATES).slice(0, 1),
		alertChannels: structuredClone(INITIAL_ALERT_CHANNELS),
		mailer: structuredClone(INITIAL_SYSTEM_MAILER),
		ftpAccounts: structuredClone(INITIAL_FTP_ACCOUNTS),
		deployWebhooks: structuredClone(INITIAL_DEPLOY_WEBHOOKS),
		settings: {
			...structuredClone(INITIAL_SETTINGS),
			hostname: 'edge-sgp-02.vpanel.dev',
			timezone: 'Asia/Singapore'
		},
		activities: [
			{
				id: 'act-sgp-1',
				timestamp: '11:40',
				actor: 'rspamd',
				category: 'security',
				message: 'Blocked 42 spam attempts in the last hour on edge-sgp-02',
				tone: 'ok'
			},
			{
				id: 'act-sgp-2',
				timestamp: '09:15',
				actor: 'pdns',
				category: 'system',
				message: 'DNSSEC key rollover check passed for 3 zones',
				tone: 'info'
			}
		]
	};

	const dbNode: ServerNodeState = {
		id: 'srv-fra-03',
		name: 'Frankfurt DB Cluster',
		provider: 'Hetzner Cloud',
		status: 'online',
		connectionMode: 'mtls-agent',
		agentVersion: '0.1.0-agent',
		system: {
			...structuredClone(INITIAL_SYSTEM_SUMMARY),
			hostname: 'db-fra-03.vpanel.dev',
			os: 'Ubuntu 24.04.2 LTS',
			kernel: '6.8.0-51-generic',
			ipv4: '49.13.92.174',
			region: 'Frankfurt (eu-fra-1)',
			uptimeSeconds: 4_120_800,
			cpuModel: 'AMD EPYC 9454P 8 vCPU',
			cpuCores: 8,
			totalMemoryGb: 16,
			totalDiskGb: 320,
			usedDiskGb: 98.4
		},
		metrics: {
			cpuPercent: 34,
			ramPercent: 52,
			ramUsedGb: 8.32,
			diskPercent: 30.8,
			diskUsedGb: 98.4,
			netInMbps: 42.1,
			netOutMbps: 58.6,
			loadAvg: [1.12, 0.98, 0.87],
			history: structuredClone(INITIAL_METRIC_HISTORY).map((h) => ({
				...h,
				cpu: Math.min(88, h.cpu + 12),
				ram: Math.min(88, h.ram + 16)
			}))
		},
		plugins: buildPluginSet(['postgres-db', 's3-backup']),
		mail: structuredClone(INITIAL_MAIL_DATA),
		nginx: structuredClone(INITIAL_NGINX_DATA),
		postgres: structuredClone(INITIAL_POSTGRES_DATA),
		docker: structuredClone(INITIAL_DOCKER_DATA),
		powerdns: structuredClone(INITIAL_POWERDNS_DATA),
		backup: structuredClone(INITIAL_BACKUP_DATA),
		redis: structuredClone(INITIAL_REDIS_DATA),
		fail2ban: structuredClone(INITIAL_FAIL2BAN_DATA),
		mariadb: structuredClone(INITIAL_MARIADB_DATA),
		phpWp: structuredClone(INITIAL_PHP_WORDPRESS_DATA),
		hosting: structuredClone(INITIAL_HOSTING_TENANTS_DATA),
		services: [
			...structuredClone(INITIAL_SERVICES).filter((s) => !s.managedByPlugin),
			{
				name: 'postgresql.service',
				description: 'PostgreSQL 17 Database Server (Plugin: postgres-db)',
				status: 'active',
				enabledAtBoot: true,
				memoryMb: 2140.0,
				cpuPercent: 8.4,
				pid: 1120,
				uptime: '47d 16h 40m',
				managedByPlugin: 'postgres-db',
				logs: ['Dec 29 11:45:00 db-fra-03 postgres[1120]: checkpoint complete: wrote 412 buffers (2.5%)']
			}
		],
		files: structuredClone(INITIAL_FILES),
		cronJobs: structuredClone(INITIAL_CRON_JOBS),
		users: structuredClone(INITIAL_USERS),
		sshKeys: structuredClone(INITIAL_SSH_KEYS),
		firewallRules: structuredClone(INITIAL_FIREWALL_RULES).filter((r) => !r.managedByPlugin),
		security: structuredClone(INITIAL_HOST_SECURITY),
		sessions: structuredClone(INITIAL_SESSIONS),
		apiTokens: structuredClone(INITIAL_API_TOKENS),
		auditLogs: structuredClone(INITIAL_AUDIT_LOGS),
		osUpdates: structuredClone(INITIAL_OS_UPDATES),
		alertChannels: structuredClone(INITIAL_ALERT_CHANNELS),
		mailer: structuredClone(INITIAL_SYSTEM_MAILER),
		ftpAccounts: structuredClone(INITIAL_FTP_ACCOUNTS),
		deployWebhooks: structuredClone(INITIAL_DEPLOY_WEBHOOKS),
		settings: {
			...structuredClone(INITIAL_SETTINGS),
			hostname: 'db-fra-03.vpanel.dev',
			timezone: 'Europe/Berlin'
		},
		activities: [
			{
				id: 'act-fra-1',
				timestamp: '11:00',
				actor: 'restic',
				category: 'system',
				message: 'Encrypted PostgreSQL snapshot uploaded to Cloudflare R2 (420 MB)',
				tone: 'ok'
			}
		]
	};

	const fullStackNode: ServerNodeState = {
		id: 'srv-full-04',
		name: 'All-In-One Showcase (All Plugins)',
		provider: 'Full Stack Demo',
		status: 'online',
		connectionMode: 'mtls-agent',
		agentVersion: '0.1.0-agent',
		system: {
			...structuredClone(INITIAL_SYSTEM_SUMMARY),
			hostname: 'allinone-jkt-04.vpanel.dev',
			os: 'Ubuntu 24.04.2 LTS',
			kernel: '6.8.0-51-generic',
			ipv4: '103.184.210.99',
			region: 'Jakarta (id-jkt-2)',
			uptimeSeconds: 984_600,
			cpuModel: 'AMD EPYC 9454P 8 vCPU',
			cpuCores: 8,
			totalMemoryGb: 16,
			totalDiskGb: 320,
			usedDiskGb: 64.2
		},
		metrics: {
			cpuPercent: 38,
			ramPercent: 48,
			ramUsedGb: 7.68,
			diskPercent: 20.1,
			diskUsedGb: 64.2,
			netInMbps: 31.4,
			netOutMbps: 49.8,
			loadAvg: [1.24, 1.08, 0.95],
			history: structuredClone(INITIAL_METRIC_HISTORY).map((h) => ({
				...h,
				cpu: Math.min(90, h.cpu + 14),
				ram: Math.min(85, h.ram + 12)
			}))
		},
		plugins: buildPluginSet(INITIAL_PLUGINS.map((p) => p.id)),
		mail: structuredClone(INITIAL_MAIL_DATA),
		nginx: structuredClone(INITIAL_NGINX_DATA),
		postgres: structuredClone(INITIAL_POSTGRES_DATA),
		docker: structuredClone(INITIAL_DOCKER_DATA),
		powerdns: structuredClone(INITIAL_POWERDNS_DATA),
		backup: structuredClone(INITIAL_BACKUP_DATA),
		redis: structuredClone(INITIAL_REDIS_DATA),
		fail2ban: structuredClone(INITIAL_FAIL2BAN_DATA),
		mariadb: structuredClone(INITIAL_MARIADB_DATA),
		phpWp: structuredClone(INITIAL_PHP_WORDPRESS_DATA),
		hosting: structuredClone(INITIAL_HOSTING_TENANTS_DATA),
		services: [
			...structuredClone(INITIAL_SERVICES).filter((s) => !s.managedByPlugin),
			...INITIAL_PLUGINS.map((p, idx) => ({
				name: p.permissions.systemdUnits[0] ?? `${p.id}.service`,
				description: `${p.name} Service (Plugin: ${p.id})`,
				status: 'active' as const,
				enabledAtBoot: true,
				memoryMb: p.memoryFootprintMb,
				cpuPercent: Number((0.4 + idx * 0.3).toFixed(1)),
				pid: 2400 + idx * 113,
				uptime: '11d 9h 30m',
				managedByPlugin: p.id,
				logs: [
					`Dec 29 11:44:00 allinone-jkt-04 systemd[1]: ${p.permissions.systemdUnits[0]} healthy`,
					`Dec 29 11:45:00 allinone-jkt-04 ${p.id}: IPC socket active at /run/vpanel/plugins/${p.id}.sock`
				]
			}))
		],
		files: structuredClone(INITIAL_FILES),
		cronJobs: structuredClone(INITIAL_CRON_JOBS),
		users: structuredClone(INITIAL_USERS),
		sshKeys: structuredClone(INITIAL_SSH_KEYS),
		firewallRules: [
			...structuredClone(INITIAL_FIREWALL_RULES).filter((r) => !r.managedByPlugin),
			...INITIAL_PLUGINS.filter((p) => p.permissions.networkPorts.length > 0).map((p) => ({
				id: `fw-full-${p.id}`,
				port: p.permissions.networkPorts.join(', '),
				protocol: 'tcp' as const,
				direction: 'in' as const,
				action: 'allow' as const,
				source: 'Anywhere',
				comment: `Auto-rule for ${p.shortName} plugin`,
				enabled: true,
				managedByPlugin: p.id
			}))
		],
		security: {
			...structuredClone(INITIAL_HOST_SECURITY),
			unattendedSecurityUpdates: true
		},
		sessions: structuredClone(INITIAL_SESSIONS),
		apiTokens: structuredClone(INITIAL_API_TOKENS),
		auditLogs: structuredClone(INITIAL_AUDIT_LOGS),
		osUpdates: structuredClone(INITIAL_OS_UPDATES),
		alertChannels: structuredClone(INITIAL_ALERT_CHANNELS),
		mailer: structuredClone(INITIAL_SYSTEM_MAILER),
		ftpAccounts: structuredClone(INITIAL_FTP_ACCOUNTS),
		deployWebhooks: structuredClone(INITIAL_DEPLOY_WEBHOOKS),
		settings: {
			...structuredClone(INITIAL_SETTINGS),
			hostname: 'allinone-jkt-04.vpanel.dev',
			timezone: 'Asia/Jakarta'
		},
		activities: [
			{
				id: 'act-full-1',
				timestamp: '11:45',
				actor: 'vpaneld',
				category: 'plugin',
				message: 'All 8 official plugins running healthy on allinone-jkt-04',
				tone: 'ok'
			},
			...structuredClone(INITIAL_ACTIVITIES)
		]
	};

	return {
		activeServerId: primaryNode.id,
		servers: [primaryNode, fullStackNode, mailEdgeNode, dbNode]
	};
}
