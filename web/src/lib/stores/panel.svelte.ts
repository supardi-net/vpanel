import {
	INITIAL_METRIC_HISTORY,
	INITIAL_SYSTEM_SUMMARY,
	createInitialPersistedState
} from '#lib/api/mock-data';
import type {
	ActivityEvent,
	CronJob,
	FileEntry,
	FirewallRule,
	LiveMetrics,
	PanelSettings,
	PanelUser,
	PersistedPanelState,
	PluginManifest,
	SshKey,
	SystemService,
	SystemSummary
} from '#lib/api/types';
import { toastStore } from './toast.svelte';

const STORAGE_KEY = 'vpanel:mock-state:v1';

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

function loadState(): PersistedPanelState {
	if (typeof window === 'undefined') return createInitialPersistedState();
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (!raw) return createInitialPersistedState();
		const parsed = JSON.parse(raw) as Partial<PersistedPanelState>;
		const fallback = createInitialPersistedState();
		return {
			plugins: Array.isArray(parsed.plugins) ? parsed.plugins : fallback.plugins,
			services: Array.isArray(parsed.services) ? parsed.services : fallback.services,
			files: Array.isArray(parsed.files) ? parsed.files : fallback.files,
			cronJobs: Array.isArray(parsed.cronJobs) ? parsed.cronJobs : fallback.cronJobs,
			users: Array.isArray(parsed.users) ? parsed.users : fallback.users,
			sshKeys: Array.isArray(parsed.sshKeys) ? parsed.sshKeys : fallback.sshKeys,
			firewallRules: Array.isArray(parsed.firewallRules)
				? parsed.firewallRules
				: fallback.firewallRules,
			settings: parsed.settings ? { ...fallback.settings, ...parsed.settings } : fallback.settings,
			activities: Array.isArray(parsed.activities) ? parsed.activities : fallback.activities
		};
	} catch {
		return createInitialPersistedState();
	}
}

class PanelStore {
	system = $state<SystemSummary>(structuredClone(INITIAL_SYSTEM_SUMMARY));
	plugins = $state<PluginManifest[]>([]);
	services = $state<SystemService[]>([]);
	files = $state<FileEntry[]>([]);
	cronJobs = $state<CronJob[]>([]);
	users = $state<PanelUser[]>([]);
	sshKeys = $state<SshKey[]>([]);
	firewallRules = $state<FirewallRule[]>([]);
	settings = $state<PanelSettings>(createInitialPersistedState().settings);
	activities = $state<ActivityEvent[]>([]);

	metrics = $state<LiveMetrics>({
		cpuPercent: 22,
		ramPercent: 36,
		ramUsedGb: 2.88,
		diskPercent: 21.8,
		diskUsedGb: 34.8,
		netInMbps: 14.9,
		netOutMbps: 27.6,
		loadAvg: [0.42, 0.38, 0.31],
		history: structuredClone(INITIAL_METRIC_HISTORY)
	});

	private initialized = false;
	private metricTimer: ReturnType<typeof setInterval> | null = null;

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

	init() {
		if (this.initialized) return;
		this.initialized = true;

		const initial = loadState();
		// Clean up any mid-flight transient states after a reload
		this.plugins = initial.plugins.map((p) => {
			if (p.status === 'downloading' || p.status === 'installing') {
				return { ...p, status: 'available', progress: 0, statusText: undefined };
			}
			if (p.status === 'updating' || p.status === 'uninstalling') {
				return { ...p, status: 'installed', progress: 100, statusText: undefined };
			}
			return p;
		});
		this.services = initial.services;
		this.files = initial.files;
		this.cronJobs = initial.cronJobs;
		this.users = initial.users;
		this.sshKeys = initial.sshKeys;
		this.firewallRules = initial.firewallRules;
		this.settings = initial.settings;
		this.activities = initial.activities;
		this.system.hostname = this.settings.hostname;

		this.startMetricsTicker();
	}

	private persist() {
		if (typeof window === 'undefined') return;
		try {
			const payload: PersistedPanelState = {
				plugins: this.plugins,
				services: this.services,
				files: this.files,
				cronJobs: this.cronJobs,
				users: this.users,
				sshKeys: this.sshKeys,
				firewallRules: this.firewallRules,
				settings: this.settings,
				activities: this.activities
			};
			localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
		} catch {
			// Ignore quota errors
		}
	}

	private logActivity(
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
		this.activities = [entry, ...this.activities].slice(0, 20);
	}

	private startMetricsTicker() {
		if (this.metricTimer || typeof window === 'undefined') return;
		this.metricTimer = setInterval(() => {
			const pluginMemGb = this.totalPluginMemoryMb / 1024;
			const baseRamGb = 2.6 + pluginMemGb;
			const nextCpu = Math.round(clamp(this.metrics.cpuPercent + (Math.random() * 10 - 5), 6, 84));
			const ramUsedGb = Number(
				clamp(baseRamGb + (Math.random() * 0.24 - 0.12), 1.4, this.system.totalMemoryGb - 0.5).toFixed(2)
			);
			const nextRam = Math.round((ramUsedGb / this.system.totalMemoryGb) * 100);
			const nextNetIn = Number(
				clamp(this.metrics.netInMbps + (Math.random() * 8 - 4), 2.1, 120).toFixed(1)
			);
			const nextNetOut = Number(
				clamp(this.metrics.netOutMbps + (Math.random() * 10 - 5), 4.0, 180).toFixed(1)
			);
			const diskUsedGb = Number(
				(INITIAL_SYSTEM_SUMMARY.usedDiskGb + this.totalPluginDiskMb / 1024).toFixed(2)
			);

			const point = {
				time: nowHHMM(),
				cpu: nextCpu,
				ram: nextRam,
				netInMbps: nextNetIn,
				netOutMbps: nextNetOut
			};

			this.metrics = {
				cpuPercent: nextCpu,
				ramPercent: nextRam,
				ramUsedGb,
				diskPercent: Number(((diskUsedGb / this.system.totalDiskGb) * 100).toFixed(1)),
				diskUsedGb,
				netInMbps: nextNetIn,
				netOutMbps: nextNetOut,
				loadAvg: [
					Number(clamp(nextCpu / 45, 0.12, 3.8).toFixed(2)),
					Number(clamp(nextCpu / 52, 0.15, 3.1).toFixed(2)),
					Number(clamp(nextCpu / 60, 0.18, 2.6).toFixed(2))
				],
				history: [...this.metrics.history.slice(-15), point]
			};
			this.system.uptimeSeconds += 2;
		}, 2500);
	}

	// ==================== PLUGIN LIFECYCLE ====================

	getPlugin(id: string): PluginManifest | undefined {
		return this.plugins.find((p) => p.id === id);
	}

	async installPlugin(id: string) {
		const target = this.getPlugin(id);
		if (!target || target.status !== 'available') return;

		const stages: Array<{ status: PluginManifest['status']; progress: number; text: string; delay: number }> = [
			{ status: 'downloading', progress: 18, text: `Mengunduh paket (${target.downloadSizeMb} MB)...`, delay: 320 },
			{ status: 'downloading', progress: 52, text: 'Mengunduh bundle & dependensi...', delay: 420 },
			{ status: 'downloading', progress: 78, text: 'Memverifikasi tanda tangan Ed25519 & SHA-256...', delay: 380 },
			{ status: 'installing', progress: 92, text: 'Mendaftarkan systemd unit & UI workspace...', delay: 420 }
		];

		for (const step of stages) {
			this.patchPlugin(id, {
				status: step.status,
				progress: step.progress,
				statusText: step.text
			});
			await new Promise((r) => setTimeout(r, step.delay));
		}

		this.patchPlugin(id, {
			status: 'installed',
			enabled: true,
			progress: 100,
			version: target.latestVersion,
			installedAt: nowFull(),
			statusText: undefined
		});

		this.syncPluginSideEffects(target, true);
		this.logActivity('plugin', `Plugin ${target.name} v${target.latestVersion} berhasil dipasang & diaktifkan`, 'ok');
		this.persist();
		toastStore.push(`${target.name} terpasang`, {
			description: 'Menu plugin kini tersedia di Sidebar & Dashboard.',
			tone: 'ok'
		});
	}

	async updatePlugin(id: string) {
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed' || target.version === target.latestVersion) return;

		this.patchPlugin(id, {
			status: 'updating',
			progress: 35,
			statusText: `Mengunduh v${target.latestVersion}...`
		});
		await new Promise((r) => setTimeout(r, 450));

		this.patchPlugin(id, {
			progress: 80,
			statusText: 'Menerapkan pembaruan tanpa downtime...'
		});
		await new Promise((r) => setTimeout(r, 450));

		this.patchPlugin(id, {
			status: 'installed',
			version: target.latestVersion,
			progress: 100,
			statusText: undefined
		});
		this.logActivity('plugin', `Plugin ${target.name} diperbarui ke v${target.latestVersion}`, 'ok');
		this.persist();
		toastStore.push(`${target.name} diperbarui`, {
			description: `Berhasil naik ke versi v${target.latestVersion}.`,
			tone: 'ok'
		});
	}

	togglePluginEnabled(id: string) {
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed') return;

		const nextEnabled = !target.enabled;
		this.patchPlugin(id, { enabled: nextEnabled });

		// Update matching systemd services
		this.services = this.services.map((svc) =>
			svc.managedByPlugin === id
				? {
						...svc,
						status: nextEnabled ? 'active' : 'inactive',
						enabledAtBoot: nextEnabled,
						memoryMb: nextEnabled ? Math.max(12, Math.round(target.memoryFootprintMb / 2)) : 0,
						pid: nextEnabled ? 2000 + Math.floor(Math.random() * 4000) : null,
						uptime: nextEnabled ? 'baru saja' : '-'
					}
				: svc
		);

		this.logActivity(
			'plugin',
			`Plugin ${target.name} ${nextEnabled ? 'diaktifkan' : 'dinonaktifkan'}`,
			nextEnabled ? 'ok' : 'warn'
		);
		this.persist();
		toastStore.push(`${target.shortName} ${nextEnabled ? 'diaktifkan' : 'dinonaktifkan'}`, {
			tone: nextEnabled ? 'ok' : 'warn'
		});
	}

	async uninstallPlugin(id: string) {
		const target = this.getPlugin(id);
		if (!target || target.status !== 'installed') return;

		this.patchPlugin(id, {
			status: 'uninstalling',
			progress: 50,
			statusText: 'Menghentikan service & membersihkan paket...'
		});
		await new Promise((r) => setTimeout(r, 520));

		this.patchPlugin(id, {
			status: 'available',
			enabled: false,
			progress: 0,
			installedAt: undefined,
			statusText: undefined
		});

		this.services = this.services.filter((s) => s.managedByPlugin !== id);
		this.firewallRules = this.firewallRules.filter((r) => r.managedByPlugin !== id);

		this.logActivity(
			'plugin',
			`Plugin ${target.name} dicopot (${target.installedSizeMb} MB ruang disk dibebaskan)`,
			'warn'
		);
		this.persist();
		toastStore.push(`${target.name} dicopot`, {
			description: `${target.installedSizeMb} MB ruang disk telah dibebaskan.`,
			tone: 'info'
		});
	}

	addPluginResourceRow(pluginId: string, primaryValue: string) {
		const trimmed = primaryValue.trim();
		if (!trimmed) return;
		const plugin = this.getPlugin(pluginId);
		if (!plugin) return;

		const values: Record<string, string> = {};
		for (const col of plugin.workspace.columns) {
			if (col.key === plugin.workspace.addFieldKey) {
				values[col.key] = trimmed;
			} else if (col.key === 'domain') {
				values[col.key] = trimmed.includes('@') ? trimmed.split('@')[1] : trimmed;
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
				values[col.key] = `ghcr.io/vpanel/${trimmed}:latest`;
			} else if (col.key === 'ports') {
				values[col.key] = 'internal';
			} else {
				values[col.key] = 'Aktif';
			}
		}

		const nextRow = {
			id: `res-${Date.now()}`,
			status: 'active' as const,
			values
		};

		this.patchPlugin(pluginId, {
			workspace: {
				...plugin.workspace,
				rows: [nextRow, ...plugin.workspace.rows]
			}
		});
		this.persist();
		toastStore.push(`Item ditambahkan di ${plugin.shortName}`, {
			description: trimmed,
			tone: 'ok'
		});
	}

	removePluginResourceRow(pluginId: string, rowId: string) {
		const plugin = this.getPlugin(pluginId);
		if (!plugin) return;
		this.patchPlugin(pluginId, {
			workspace: {
				...plugin.workspace,
				rows: plugin.workspace.rows.filter((r) => r.id !== rowId)
			}
		});
		this.persist();
		toastStore.push('Item dihapus', { tone: 'info' });
	}

	private syncPluginSideEffects(plugin: PluginManifest, installed: boolean) {
		if (!installed) return;
		const primaryUnit = plugin.permissions.systemdUnits[0];
		if (primaryUnit && !this.services.some((s) => s.name === primaryUnit)) {
			this.services = [
				...this.services,
				{
					name: primaryUnit,
					description: `${plugin.name} Service (Plugin: ${plugin.id})`,
					status: 'active',
					enabledAtBoot: true,
					memoryMb: plugin.memoryFootprintMb,
					cpuPercent: 0.4,
					pid: 3100 + Math.floor(Math.random() * 5000),
					uptime: 'baru saja',
					managedByPlugin: plugin.id,
					logs: [
						`${nowFull()} vps-jkt-01 systemd[1]: Started ${primaryUnit} via vPanel Plugin Engine.`,
						`${nowFull()} vps-jkt-01 ${plugin.id}: IPC socket ready at /run/vpanel/plugins/${plugin.id}.sock`
					]
				}
			];
		}

		if (plugin.permissions.networkPorts.length > 0) {
			const portStr = plugin.permissions.networkPorts.join(', ');
			if (!this.firewallRules.some((r) => r.managedByPlugin === plugin.id)) {
				this.firewallRules = [
					...this.firewallRules,
					{
						id: `fw-plugin-${plugin.id}`,
						port: portStr,
						protocol: 'tcp',
						direction: 'in',
						action: 'allow',
						source: 'Anywhere',
						comment: `Auto-rule untuk plugin ${plugin.shortName}`,
						enabled: true,
						managedByPlugin: plugin.id
					}
				];
			}
		}
	}

	private patchPlugin(id: string, patch: Partial<PluginManifest>) {
		this.plugins = this.plugins.map((p) => (p.id === id ? { ...p, ...patch } : p));
	}

	// ==================== SERVICES ====================

	controlService(name: string, action: 'start' | 'stop' | 'restart' | 'toggleBoot') {
		this.services = this.services.map((svc) => {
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
				uptime: 'baru saja',
				logs: [
					...svc.logs,
					`${nowFull()} systemd[1]: ${action === 'restart' ? 'Restarted' : 'Started'} ${svc.name} (PID ${nextPid}).`
				]
			};
		});

		const labelMap = {
			start: 'dijalankan',
			stop: 'dihentikan',
			restart: 'di-restart',
			toggleBoot: 'boot flag diperbarui'
		};
		this.logActivity('service', `Service ${name} ${labelMap[action]}`, action === 'stop' ? 'warn' : 'ok');
		this.persist();
		toastStore.push(`${name} ${labelMap[action]}`, { tone: action === 'stop' ? 'warn' : 'ok' });
	}

	// ==================== FILES ====================

	createFileOrDir(parent: string, name: string, type: 'file' | 'dir', content = '') {
		const cleanName = name.trim().replace(/^\/+|\/+$/g, '');
		if (!cleanName) return;
		const fullPath = parent === '/' ? `/${cleanName}` : `${parent}/${cleanName}`;
		if (this.files.some((f) => f.path === fullPath)) {
			toastStore.push('Nama sudah ada', { description: fullPath, tone: 'warn' });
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
		this.files = [...this.files, entry];
		this.persist();
		toastStore.push(`${type === 'dir' ? 'Folder' : 'File'} dibuat`, {
			description: fullPath,
			tone: 'ok'
		});
	}

	saveFileContent(path: string, content: string) {
		this.files = this.files.map((f) =>
			f.path === path
				? { ...f, content, sizeBytes: new Blob([content]).size, modifiedAt: nowFull() }
				: f
		);
		this.persist();
		toastStore.push('File disimpan', { description: path, tone: 'ok' });
	}

	deleteFile(path: string) {
		this.files = this.files.filter((f) => f.path !== path && !f.path.startsWith(`${path}/`));
		this.persist();
		toastStore.push('Berhasil dihapus', { description: path, tone: 'info' });
	}

	// ==================== CRON JOBS ====================

	addCronJob(job: Omit<CronJob, 'id' | 'lastRun' | 'lastStatus' | 'nextRun'>) {
		const next: CronJob = {
			...job,
			id: `cron-${Date.now()}`,
			lastRun: 'Belum pernah',
			lastStatus: 'never',
			nextRun: job.enabled ? 'Terjadwal' : 'Nonaktif'
		};
		this.cronJobs = [next, ...this.cronJobs];
		this.logActivity('system', `Cron job baru "${job.name}" ditambahkan`, 'ok');
		this.persist();
		toastStore.push('Cron job ditambahkan', { description: job.name, tone: 'ok' });
	}

	toggleCronJob(id: string) {
		this.cronJobs = this.cronJobs.map((c) =>
			c.id === id ? { ...c, enabled: !c.enabled, nextRun: !c.enabled ? 'Terjadwal' : 'Nonaktif' } : c
		);
		this.persist();
	}

	runCronJobNow(id: string) {
		const target = this.cronJobs.find((c) => c.id === id);
		if (!target) return;
		this.cronJobs = this.cronJobs.map((c) =>
			c.id === id ? { ...c, lastRun: `Hari ini, ${nowHHMM()}`, lastStatus: 'success' } : c
		);
		this.logActivity('system', `Cron job "${target.name}" dijalankan manual (exit 0)`, 'ok');
		this.persist();
		toastStore.push(`Eksekusi "${target.name}" sukses`, { description: 'Exit code: 0', tone: 'ok' });
	}

	deleteCronJob(id: string) {
		this.cronJobs = this.cronJobs.filter((c) => c.id !== id);
		this.persist();
		toastStore.push('Cron job dihapus', { tone: 'info' });
	}

	// ==================== USERS & SSH KEYS ====================

	addUser(user: Omit<PanelUser, 'id' | 'lastLogin' | 'status'>) {
		const next: PanelUser = {
			...user,
			id: `usr-${Date.now()}`,
			lastLogin: 'Belum pernah login',
			status: 'active'
		};
		this.users = [...this.users, next];
		this.logActivity('security', `User "${user.username}" (${user.role}) dibuat`, 'ok');
		this.persist();
		toastStore.push(`User ${user.username} ditambahkan`, { tone: 'ok' });
	}

	toggleUserStatus(id: string) {
		this.users = this.users.map((u) =>
			u.id === id ? { ...u, status: u.status === 'active' ? 'locked' : 'active' } : u
		);
		this.persist();
	}

	addSshKey(input: { label: string; username: string; publicKey: string }) {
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
			addedAt: 'Hari ini',
			lastUsed: 'Belum digunakan'
		};
		this.sshKeys = [key, ...this.sshKeys];
		this.logActivity('security', `SSH key "${key.label}" ditambahkan untuk ${key.username}`, 'ok');
		this.persist();
		toastStore.push('SSH public key ditambahkan', { description: key.label, tone: 'ok' });
	}

	deleteSshKey(id: string) {
		this.sshKeys = this.sshKeys.filter((k) => k.id !== id);
		this.persist();
		toastStore.push('SSH key dicabut', { tone: 'warn' });
	}

	// ==================== FIREWALL ====================

	toggleFirewallGlobal() {
		this.settings = { ...this.settings, firewallEnabled: !this.settings.firewallEnabled };
		this.logActivity(
			'security',
			`Firewall global ${this.settings.firewallEnabled ? 'diaktifkan' : 'dinonaktifkan'}`,
			this.settings.firewallEnabled ? 'ok' : 'danger'
		);
		this.persist();
		toastStore.push(`Firewall ${this.settings.firewallEnabled ? 'aktif' : 'nonaktif'}`, {
			tone: this.settings.firewallEnabled ? 'ok' : 'warn'
		});
	}

	addFirewallRule(rule: Omit<FirewallRule, 'id' | 'enabled'>) {
		const next: FirewallRule = {
			...rule,
			id: `fw-${Date.now()}`,
			enabled: true
		};
		this.firewallRules = [next, ...this.firewallRules];
		this.logActivity(
			'security',
			`Rule firewall ${rule.action.toUpperCase()} port ${rule.port}/${rule.protocol} ditambahkan`,
			'info'
		);
		this.persist();
		toastStore.push('Aturan firewall ditambahkan', {
			description: `${rule.action.toUpperCase()} ${rule.port}/${rule.protocol}`,
			tone: 'ok'
		});
	}

	toggleFirewallRule(id: string) {
		this.firewallRules = this.firewallRules.map((r) =>
			r.id === id ? { ...r, enabled: !r.enabled } : r
		);
		this.persist();
	}

	deleteFirewallRule(id: string) {
		this.firewallRules = this.firewallRules.filter((r) => r.id !== id);
		this.persist();
		toastStore.push('Aturan firewall dihapus', { tone: 'info' });
	}

	// ==================== SETTINGS & RESET ====================

	updateSettings(patch: Partial<PanelSettings>) {
		this.settings = { ...this.settings, ...patch };
		if (patch.hostname) {
			this.system = { ...this.system, hostname: patch.hostname };
		}
		this.logActivity('system', 'Pengaturan panel & sistem diperbarui', 'info');
		this.persist();
		toastStore.push('Pengaturan disimpan', { tone: 'ok' });
	}

	resetDemoState() {
		const fresh = createInitialPersistedState();
		this.plugins = fresh.plugins;
		this.services = fresh.services;
		this.files = fresh.files;
		this.cronJobs = fresh.cronJobs;
		this.users = fresh.users;
		this.sshKeys = fresh.sshKeys;
		this.firewallRules = fresh.firewallRules;
		this.settings = fresh.settings;
		this.activities = fresh.activities;
		this.system = structuredClone(INITIAL_SYSTEM_SUMMARY);
		if (typeof window !== 'undefined') {
			try {
				localStorage.removeItem(STORAGE_KEY);
			} catch {
				// ignore
			}
		}
		toastStore.push('Demo state direset', {
			description: 'Semua plugin dan data kembali ke kondisi awal.',
			tone: 'info'
		});
	}
}

export const panelStore = new PanelStore();
