import type {
	ActivityEvent,
	CronJob,
	FileEntry,
	FirewallRule,
	MetricSample,
	PanelSettings,
	PanelUser,
	PersistedPanelState,
	PluginManifest,
	SshKey,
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
		tagline: 'Postfix, Dovecot, Rspamd, DKIM/SPF & manajemen mailbox penuh.',
		description:
			'Tambahkan kapabilitas email server produksi ke VPS Anda secara on-demand. Mencakup SMTP/IMAP TLS, generasi key DKIM otomatis, DNS record helper (SPF/DMARC), spam filter Rspamd, dan kuota mailbox per domain.',
		version: '1.4.2',
		latestVersion: '1.4.2',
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
			primaryLabel: 'Email dikirim (24j)',
			secondaryValue: '0',
			secondaryLabel: 'Antrian tertunda',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Active Domains', value: '2', hint: 'DKIM & SPF valid' },
				{ label: 'Mailboxes', value: '6', hint: '4.1 GB terpakai' },
				{ label: 'Spam Blocked', value: '98.4%', hint: 'Rspamd aktif' },
				{ label: 'Mail Queue', value: '0', hint: 'SMTP lancar' }
			],
			resourceTitle: 'Mail Domains & Mailboxes',
			addLabel: 'Tambah Mailbox',
			addPlaceholder: 'support@vpanel.dev',
			addFieldKey: 'address',
			columns: [
				{ key: 'address', label: 'Mailbox', mono: true },
				{ key: 'domain', label: 'Domain', mono: true },
				{ key: 'quota', label: 'Kuota' },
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
					description: 'Wajibkan enkripsi TLS 1.3 untuk pengiriman SMTP keluar.'
				},
				{
					key: 'rspamd_reject',
					label: 'Rspamd Reject Score',
					value: '15.0',
					description: 'Skor ambang batas penolakan otomatis email spam.'
				}
			]
		}
	},
	{
		id: 'nginx-proxy',
		name: 'Nginx & Auto-SSL',
		shortName: 'Web / Nginx',
		tagline: 'Reverse proxy, Virtual Hosts, HTTP/3, & sertifikat Let’s Encrypt otomatis.',
		description:
			'Kelola domain, reverse proxy ke layanan lokal/container, rate limiting, gzip/brotli, serta penerbitan dan perpanjangan otomatis sertifikat TLS ACME tanpa perlu mengedit file konfigurasi secara manual.',
		version: '1.3.0',
		latestVersion: '1.4.0',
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
			primaryLabel: 'SSL aktif (A+)',
			secondaryValue: '342 req/s',
			secondaryLabel: 'Traffic saat ini',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Virtual Hosts', value: '4', hint: 'Semua SSL aktif' },
				{ label: 'Requests / min', value: '20.5k', hint: '0.02% 5xx rate' },
				{ label: 'HTTP/3 QUIC', value: 'Active', hint: 'TLS 1.3' },
				{ label: 'Cert Renewal', value: '62 hari', hint: 'Auto-renew aktif' }
			],
			resourceTitle: 'Virtual Hosts & Reverse Proxies',
			addLabel: 'Tambah Site',
			addPlaceholder: 'api.domainbaru.com',
			addFieldKey: 'domain',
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
					description: 'Kompresi otomatis respon HTML, JSON, CSS, dan JS.'
				},
				{
					key: 'hsts',
					label: 'HSTS & Force HTTPS',
					value: 'Enabled',
					description: 'Alihkan semua trafik HTTP port 80 ke HTTPS secara otomatis.'
				}
			]
		}
	},
	{
		id: 'postgres-db',
		name: 'PostgreSQL Studio',
		shortName: 'PostgreSQL',
		tagline: 'Manajemen PostgreSQL 17, database, role, koneksi & backup terjadwal.',
		description:
			'Pasang dan kelola instance PostgreSQL dengan optimasi memori otomatis sesuai RAM VPS Anda. Mendukung pembuatan database, role, pembatasan akses pg_hba, serta snapshot SQL cepat.',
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
			primaryLabel: '18 koneksi aktif',
			secondaryValue: '1.4 GB',
			secondaryLabel: 'Total ukuran data',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Engine', value: 'PG 17.2', hint: 'Local Unix + TLS' },
				{ label: 'Databases', value: '3', hint: '1.4 GB total' },
				{ label: 'Active Conns', value: '18 / 100', hint: 'Pool sehat' },
				{ label: 'Cache Hit', value: '99.2%', hint: 'shared_buffers 2GB' }
			],
			resourceTitle: 'Databases & Owners',
			addLabel: 'Buat Database',
			addPlaceholder: 'analytics_prod',
			addFieldKey: 'database',
			columns: [
				{ key: 'database', label: 'Database', mono: true },
				{ key: 'owner', label: 'Owner Role', mono: true },
				{ key: 'size', label: 'Ukuran' },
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
					description: 'Auto-tuned 25% dari total RAM sistem (8 GB).'
				},
				{
					key: 'remote_access',
					label: 'Listen Address',
					value: '127.0.0.1 only',
					description: 'Hanya menerima koneksi lokal demi keamanan.'
				}
			]
		}
	},
	{
		id: 'docker-engine',
		name: 'Docker & Compose',
		shortName: 'Docker',
		tagline: 'Kelola container, Compose stacks, images, volumes, & live logs.',
		description:
			'Tambahkan orkestrasi container lengkap ke vPanel tanpa harus menginstal Docker di server yang tidak membutuhkannya. Mendukung deploy Compose YAML, prune image otomatis, dan inspeksi resource per container.',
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
					description: 'Mencegah log container memenuhi disk VPS.'
				}
			]
		}
	},
	{
		id: 'powerdns',
		name: 'PowerDNS Authoritative',
		shortName: 'DNS Server',
		tagline: 'Authoritative DNS server, manajemen zone records, & DNSSEC.',
		description:
			'Kelola zona DNS domain langsung dari VPS Anda dengan dukungan A, AAAA, CNAME, MX, TXT, SRV, CAA, serta penandatanganan DNSSEC otomatis.',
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
			primaryLabel: '42 records aktif',
			secondaryValue: '0.8 ms',
			secondaryLabel: 'Avg lookup',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'DNS Zones', value: '3', hint: 'DNSSEC enabled' },
				{ label: 'Total Records', value: '42', hint: 'A/MX/TXT/CNAME' },
				{ label: 'Queries / min', value: '4.1k', hint: 'Cache hit 94%' },
				{ label: 'Nameservers', value: '2', hint: 'ns1 & ns2 synced' }
			],
			resourceTitle: 'DNS Zones',
			addLabel: 'Tambah Zone',
			addPlaceholder: 'example.co.id',
			addFieldKey: 'zone',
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
					description: 'TTL standar untuk record baru.'
				}
			]
		}
	},
	{
		id: 's3-backup',
		name: 'S3 / R2 Cloud Backup',
		shortName: 'Cloud Backup',
		tagline: 'Backup terenkripsi incremental (Restic) ke Cloudflare R2, S3, atau SFTP.',
		description:
			'Jadwalkan snapshot deduplikasi dan terenkripsi AES-256 untuk file proyek, konfigurasi `/etc`, dan dump database ke storage S3-compatible dengan kebijakan retensi otomatis.',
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
			secondaryValue: '3j lalu',
			secondaryLabel: 'Backup terakhir',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Target Bucket', value: 'R2 Jakarta', hint: 'AES-256 encrypted' },
				{ label: 'Snapshots', value: '14', hint: 'Retensi 30 hari' },
				{ label: 'Deduplicated Size', value: '6.4 GB', hint: 'Hemat 68% ruang' },
				{ label: 'Last Run', value: 'Sukses', hint: 'Durasi 42 detik' }
			],
			resourceTitle: 'Backup Policies',
			addLabel: 'Tambah Policy',
			addPlaceholder: 'daily-etc-config',
			addFieldKey: 'policy',
			columns: [
				{ key: 'policy', label: 'Nama Policy', mono: true },
				{ key: 'target', label: 'Path / Sumber', mono: true },
				{ key: 'schedule', label: 'Jadwal', mono: true },
				{ key: 'lastSize', label: 'Ukuran Terakhir' }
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
					description: 'Prune snapshot lama otomatis setelah backup selesai.'
				}
			]
		}
	},
	{
		id: 'redis-cache',
		name: 'Redis In-Memory Cache',
		shortName: 'Redis',
		tagline: 'Key-value cache & queue broker ringan dengan proteksi ACL & memory cap.',
		description:
			'Tambahkan Redis 7 untuk caching aplikasi, session store, dan background job queue lengkap dengan pemantauan hit-rate, maxmemory eviction policy, dan manajemen password ACL.',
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
			secondaryLabel: 'Memori dipakai',
			status: 'healthy'
		},
		workspace: {
			summaryStats: [
				{ label: 'Memory Used', value: '58 / 512 MB', hint: 'allkeys-lru' },
				{ label: 'Hit Ratio', value: '96.8%', hint: '1.4k ops/sec' },
				{ label: 'Total Keys', value: '18,420', hint: 'DB 0-2 aktif' },
				{ label: 'Clients', value: '12', hint: 'Localhost only' }
			],
			resourceTitle: 'Redis Namespaces & ACL',
			addLabel: 'Tambah ACL User',
			addPlaceholder: 'worker_readonly',
			addFieldKey: 'aclUser',
			columns: [
				{ key: 'aclUser', label: 'ACL User', mono: true },
				{ key: 'keyspace', label: 'Key Prefix', mono: true },
				{ key: 'permissions', label: 'Akses' },
				{ key: 'clients', label: 'Koneksi' }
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
					description: 'Batas memori aman agar tidak mengganggu proses lain.'
				}
			]
		}
	},
	{
		id: 'fail2ban-shield',
		name: 'Fail2Ban Intrusion Shield',
		shortName: 'Fail2Ban',
		tagline: 'Proteksi otomatis brute-force SSH, Nginx, dan Mail dengan daftar ban live.',
		description:
			'Memantau log auth dan layanan secara real-time untuk memblokir IP penyerang melalui nftables/UFW secara otomatis. Ringan dan mudah dikonfigurasi per jail.',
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
			primaryLabel: 'Sedang diblokir',
			secondaryValue: '3 Jails',
			secondaryLabel: 'sshd, nginx, mail',
			status: 'idle'
		},
		workspace: {
			summaryStats: [
				{ label: 'Active Jails', value: '3', hint: 'sshd, nginx-limit, recidive' },
				{ label: 'Currently Banned', value: '17 IPs', hint: '24j terakhir: 49' },
				{ label: 'Default Ban Time', value: '1 jam', hint: 'Auto-escalate aktif' },
				{ label: 'Backend', value: 'nftables', hint: 'Low overhead' }
			],
			resourceTitle: 'Active Jails & Banned IPs',
			addLabel: 'Ban IP Manual',
			addPlaceholder: '185.220.101.45',
			addFieldKey: 'jailOrIp',
			columns: [
				{ key: 'jailOrIp', label: 'Jail / IP', mono: true },
				{ key: 'reason', label: 'Rule' },
				{ key: 'hits', label: 'Percobaan' },
				{ key: 'expires', label: 'Sisa Ban' }
			],
			rows: [
				{
					id: 'f2b-1',
					status: 'warning',
					values: {
						jailOrIp: '45.155.205.91',
						reason: 'sshd brute-force',
						hits: '12 fails',
						expires: '42 menit'
					}
				},
				{
					id: 'f2b-2',
					status: 'warning',
					values: {
						jailOrIp: '193.142.146.35',
						reason: 'nginx-botsearch',
						hits: '28 fails',
						expires: '55 menit'
					}
				}
			],
			quickConfig: [
				{
					key: 'maxretry',
					label: 'SSH Max Retry',
					value: '5 attempts / 10m',
					description: 'Jumlah gagal login sebelum IP diblokir otomatis.'
				}
			]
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
		humanSchedule: 'Setiap hari pukul 03:00',
		command: '/usr/local/bin/vpanel-acme renew --quiet',
		user: 'root',
		enabled: true,
		lastRun: 'Hari ini, 03:00',
		lastStatus: 'success',
		nextRun: 'Besok, 03:00'
	},
	{
		id: 'cron-2',
		name: 'Prune Temporary Upload Cache',
		schedule: '*/30 * * * *',
		humanSchedule: 'Setiap 30 menit',
		command: '/home/deploy/scripts/prune-tmp.sh',
		user: 'deploy',
		enabled: true,
		lastRun: 'Hari ini, 11:30',
		lastStatus: 'success',
		nextRun: 'Hari ini, 12:00'
	},
	{
		id: 'cron-3',
		name: 'Weekly Disk & SMART Health Digest',
		schedule: '0 6 * * 1',
		humanSchedule: 'Setiap Senin pukul 06:00',
		command: '/usr/local/bin/vpanel-healthcheck.sh --report',
		user: 'root',
		enabled: true,
		lastRun: '28 Des, 06:00',
		lastStatus: 'success',
		nextRun: '4 Jan, 06:00'
	},
	{
		id: 'cron-4',
		name: 'Sync Staging Assets',
		schedule: '15 1 * * *',
		humanSchedule: 'Setiap hari pukul 01:15',
		command: 'rsync -az /var/www/staging/ /mnt/archive/',
		user: 'deploy',
		enabled: false,
		lastRun: '24 Des, 01:15',
		lastStatus: 'failed',
		nextRun: 'Nonaktif'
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
		lastLogin: 'Hari ini, 11:44 · 114.122.41.18',
		status: 'active'
	},
	{
		id: 'usr-2',
		username: 'deploy',
		fullName: 'CI/CD Deployment User',
		email: 'deploy@vpanel.dev',
		role: 'operator',
		shell: '/bin/bash',
		sudo: false,
		lastLogin: 'Hari ini, 10:15 · GitHub Actions',
		status: 'active'
	},
	{
		id: 'usr-3',
		username: 'ops-audit',
		fullName: 'Security Auditor',
		email: 'audit@vpanel.dev',
		role: 'admin',
		shell: '/usr/sbin/nologin',
		sudo: false,
		lastLogin: '26 Des, 14:22 · 103.28.11.4',
		status: 'active'
	}
];

export const INITIAL_SSH_KEYS: SshKey[] = [
	{
		id: 'key-1',
		label: 'ThinkPad Linux Workstation',
		username: 'supardi',
		algorithm: 'ssh-ed25519',
		fingerprint: 'SHA256:k8V9pQ2xL4mN7rT1wZ6cB3vH5jD0fG8sA2eY9uI4oP1',
		publicKey: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMk8V9pQ2xL4mN7rT1wZ6cB3vH5jD0fG8sA2eY9uI4oP1 supardi@thinkpad',
		addedAt: '12 Des 2026',
		lastUsed: '12 menit lalu'
	},
	{
		id: 'key-2',
		label: 'GitHub Actions Deploy Key',
		username: 'deploy',
		algorithm: 'ssh-ed25519',
		fingerprint: 'SHA256:m2X7nR9qW4vB8kL1pC6dF3hJ5tY0zN2gM8sQ4wE7rA9',
		publicKey: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAINm2X7nR9qW4vB8kL1pC6dF3hJ5tY0zN2gM8sQ4wE7rA9 ci@github',
		addedAt: '18 Des 2026',
		lastUsed: '1 jam lalu'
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

export const INITIAL_SETTINGS: PanelSettings = {
	hostname: 'vps-jkt-01.vpanel.dev',
	timezone: 'Asia/Jakarta',
	panelPort: 8443,
	registryUrl: 'https://registry.vpanel.dev/v1/index.json',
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
		message: 'Pembaruan tersedia untuk plugin Nginx & Auto-SSL (v1.3.0 → v1.4.0)',
		tone: 'info'
	},
	{
		id: 'act-2',
		timestamp: '11:30',
		actor: 'cron',
		category: 'system',
		message: 'Cron job "Prune Temporary Upload Cache" selesai tanpa error',
		tone: 'ok'
	},
	{
		id: 'act-3',
		timestamp: '10:15',
		actor: 'sshd',
		category: 'security',
		message: 'Login SSH publickey berhasil untuk user deploy',
		tone: 'ok'
	},
	{
		id: 'act-4',
		timestamp: 'Kemarin',
		actor: 'supardi',
		category: 'plugin',
		message: 'Plugin Fail2Ban Intrusion Shield dinonaktifkan sementara',
		tone: 'warn'
	}
];

export function createInitialPersistedState(): PersistedPanelState {
	return structuredClone({
		plugins: INITIAL_PLUGINS,
		services: INITIAL_SERVICES,
		files: INITIAL_FILES,
		cronJobs: INITIAL_CRON_JOBS,
		users: INITIAL_USERS,
		sshKeys: INITIAL_SSH_KEYS,
		firewallRules: INITIAL_FIREWALL_RULES,
		settings: INITIAL_SETTINGS,
		activities: INITIAL_ACTIVITIES
	});
}
