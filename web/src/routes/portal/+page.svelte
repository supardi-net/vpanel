<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import {
		addLivePortalDomain,
		addLivePortalSshKey,
		changeLivePortalMailboxPassword,
		changeLivePortalPassword,
		cloneLivePortalStaging,
		createLivePortalBackup,
		createLivePortalDatabase,
		createLivePortalMailbox,
		deleteLivePortalBackup,
		deleteLivePortalFile,
		deleteLivePortalMailbox,
		deleteLivePortalSshKey,
		dropLivePortalDatabase,
		exchangeLivePortalSso,
		extractLivePortalFile,
		fetchLivePortalApps,
		fetchLivePortalBackups,
		fetchLivePortalDomainsSsl,
		fetchLivePortalFiles,
		fetchLivePortalMailboxes,
		fetchLivePortalMe,
		fetchLivePortalResources,
		fetchLivePortalSftp,
		installLivePortalApp,
		issueLivePortalDomainSsl,
		logoutLivePortal,
		mkdirLivePortalFile,
		pushLivePortalStaging,
		readLivePortalFile,
		removeLivePortalDomain,
		renameLivePortalFile,
		resolveLiveApiBase,
		restoreLivePortalBackup,
		toggleLivePortalSftp,
		uploadLivePortalFile,
		writeLivePortalFile,
		type LivePortalAppEntry,
		type LivePortalBackupEntry,
		type LivePortalDatabase,
		type LivePortalDomainSslEntry,
		type LivePortalFileItem,
		type LivePortalMailboxEntry,
		type LivePortalSftpState
	} from '#lib/api/client';
	import type { HostingPackage, HostingTenant } from '#lib/api/types';
	import DbTableBrowser from '#lib/components/plugins/DbTableBrowser.svelte';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		AlertTriangle,
		Archive,
		ArrowLeft,
		ArrowUpRight,
		CheckCircle2,
		Copy,
		Database,
		Download,
		ExternalLink,
		FileText,
		Folder,
		FolderOpen,
		FolderPlus,
		GitBranch,
		Globe,
		KeyRound,
		Layers,
		Lock,
		LogOut,
		Mail,
		Moon,
		Pencil,
		Plus,
		RefreshCw,
		Rocket,
		RotateCcw,
		ShieldCheck,
		Sun,
		Table2,
		Terminal,
		Trash2,
		Upload,
		XCircle
	} from '@lucide/svelte';

	const tenantParam = $derived(page.url.searchParams.get('tenant') ?? 'tokobagus');
	const ssoParam = $derived(page.url.searchParams.get('sso'));

	let livePortalBase = $state<string | null>(null);
	let livePortalDetected = $state(false);
	let livePortalLoading = $state(false);
	let liveTenant = $state<HostingTenant | null>(null);
	let livePackage = $state<HostingPackage | null>(null);
	let liveImpersonated = $state(false);
	let liveServerIpv4 = $state<string | null>(null);
	let liveDatabases = $state<LivePortalDatabase[]>([]);
	let newDbSuffix = $state('');
	let creatingDb = $state(false);
	let createdDbCreds = $state<{ name: string; username: string; password: string } | null>(null);

	let fileDomain = $state('');
	let filePath = $state('');
	let fileEntries = $state<LivePortalFileItem[]>([]);
	let loadingFiles = $state(false);
	let editingFilePath = $state<string | null>(null);
	let editingFileContent = $state('');
	let savingFile = $state(false);
	let newFileName = $state('');
	let newFolderName = $state('');
	let uploadingFile = $state(false);
	let extractingPath = $state<string | null>(null);
	let renameEntry = $state<LivePortalFileItem | null>(null);
	let renameNextName = $state('');
	let renamingFile = $state(false);
	let portalBooted = false;

	// Live Feature Parity: Scoped DB Browser, Per-Domain SSL Status
	let dbBrowserOpen = $state(false);
	let dbBrowserTarget = $state('');
	let liveDomainsSsl = $state<LivePortalDomainSslEntry[]>([]);
	let loadingSsl = $state(false);
	let issuingSslDomain = $state<string | null>(null);

	// Milestone 1: Live 1-Click Apps, Tenant Mailboxes, & SFTP Chroot Jail
	let liveApps = $state<LivePortalAppEntry[]>([]);
	let installAppDomain = $state('');
	let installAppType = $state<'wordpress' | 'laravel'>('wordpress');
	let installingApp = $state(false);
	let installedAppBanner = $state<{
		domain: string;
		appType: string;
		mode: string;
		dbName: string;
		dbUser: string;
		dbPass: string;
	} | null>(null);

	let liveMailAvailable = $state(true);
	let liveMailboxes = $state<LivePortalMailboxEntry[]>([]);
	let liveMailLimit = $state(10);
	let newMbLocal = $state('');
	let newMbDomain = $state('');
	let newMbPassword = $state('');
	let creatingMb = $state(false);
	let createdMbBanner = $state<{ email: string; password?: string; recoveryKey?: string } | null>(null);

	let liveSftp = $state<LivePortalSftpState | null>(null);
	let togglingSftp = $state(false);
	let newSshKey = $state('');
	let newSshLabel = $state('');
	let addingSshKey = $state(false);

	async function loadLiveApps(base: string) {
		const res = await fetchLivePortalApps(base);
		if (!res || !res.ok) return;
		liveApps = res.apps;
		if (!installAppDomain && res.domains.length > 0) {
			installAppDomain = res.domains[0];
		}
	}

	async function loadLiveMailboxes(base: string) {
		const res = await fetchLivePortalMailboxes(base);
		if (!res || !res.ok) return;
		liveMailAvailable = res.mailServerAvailable;
		liveMailboxes = res.mailboxes;
		liveMailLimit = res.limit;
		if (!newMbDomain && res.domains.length > 0) {
			newMbDomain = res.domains[0];
		}
	}

	async function loadLiveSftp(base: string) {
		const res = await fetchLivePortalSftp(base);
		if (!res || !res.ok) return;
		liveSftp = res;
	}

	async function handleInstallPortalApp(e: SubmitEvent) {
		e.preventDefault();
		if (!livePortalBase || !installAppDomain || installingApp) return;
		installingApp = true;
		try {
			const res = await installLivePortalApp(
				{ domain: installAppDomain, appType: installAppType },
				livePortalBase
			);
			if (!res.ok) {
				toastStore.push('App installation failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.database) {
				installedAppBanner = {
					domain: installAppDomain,
					appType: installAppType,
					mode: res.installerMode ?? installAppType,
					dbName: res.database.name,
					dbUser: res.database.username,
					dbPass: res.database.password
				};
			}
			await Promise.all([loadLiveApps(livePortalBase), loadLiveResources(livePortalBase)]);
			toastStore.push(res.message, { tone: 'ok' });
		} finally {
			installingApp = false;
		}
	}

	async function handleCreatePortalMailbox(e: SubmitEvent) {
		e.preventDefault();
		if (!livePortalBase || !newMbLocal.trim() || !newMbDomain || creatingMb) return;
		creatingMb = true;
		try {
			const res = await createLivePortalMailbox(
				{
					localPart: newMbLocal.trim().toLowerCase(),
					domain: newMbDomain,
					quotaGb: 2,
					password: newMbPassword.trim() || undefined
				},
				livePortalBase
			);
			if (!res.ok) {
				toastStore.push('Cannot create mailbox', { description: res.message, tone: 'danger' });
				return;
			}
			createdMbBanner = {
				email: `${newMbLocal.trim().toLowerCase()}@${newMbDomain}`,
				password: res.password,
				recoveryKey: res.recoveryKey
			};
			newMbLocal = '';
			newMbPassword = '';
			await loadLiveMailboxes(livePortalBase);
			toastStore.push(res.message, { tone: 'ok' });
		} finally {
			creatingMb = false;
		}
	}

	async function handleRotatePortalMailboxPassword(mb: LivePortalMailboxEntry) {
		if (!livePortalBase) return;
		const res = await changeLivePortalMailboxPassword(mb.id, undefined, livePortalBase);
		if (!res.ok) {
			toastStore.push('Password rotation failed', { description: res.message, tone: 'danger' });
			return;
		}
		createdMbBanner = {
			email: mb.email,
			password: res.generatedPassword
		};
		toastStore.push(`Rotated password for ${mb.email}`, { tone: 'ok' });
	}

	async function handleDeletePortalMailbox(mb: LivePortalMailboxEntry) {
		if (!livePortalBase) return;
		const ok = await confirmStore.ask({
			title: 'Delete Mailbox?',
			description: 'Permanently deletes this mailbox and its encrypted Maildir storage.',
			target: mb.email,
			consequence: 'All emails stored in this mailbox will be erased immediately.',
			confirmLabel: 'Hold to Delete Mailbox',
			mode: 'hold'
		});
		if (!ok) return;
		const res = await deleteLivePortalMailbox(mb.id, livePortalBase);
		if (!res.ok) {
			toastStore.push('Delete failed', { description: res.message, tone: 'danger' });
			return;
		}
		await loadLiveMailboxes(livePortalBase);
		toastStore.push(res.message, { tone: 'warn' });
	}

	async function handleToggleSftp(nextEnabled: boolean) {
		if (!livePortalBase || togglingSftp) return;
		togglingSftp = true;
		try {
			const res = await toggleLivePortalSftp(nextEnabled, livePortalBase);
			toastStore.push(res.ok ? 'SFTP Chroot updated' : 'SFTP toggle failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			if (res.ok) await loadLiveSftp(livePortalBase);
		} finally {
			togglingSftp = false;
		}
	}

	async function handleAddSshKey(e: SubmitEvent) {
		e.preventDefault();
		if (!livePortalBase || !newSshKey.trim() || addingSshKey) return;
		addingSshKey = true;
		try {
			const res = await addLivePortalSshKey(
				newSshKey.trim(),
				newSshLabel.trim() || undefined,
				livePortalBase
			);
			if (!res.ok) {
				toastStore.push('Invalid SSH public key', { description: res.message, tone: 'danger' });
				return;
			}
			newSshKey = '';
			newSshLabel = '';
			await loadLiveSftp(livePortalBase);
			toastStore.push(res.message, { tone: 'ok' });
		} finally {
			addingSshKey = false;
		}
	}

	async function handleDeleteSshKey(keyId: string, label: string) {
		if (!livePortalBase) return;
		const ok = await confirmStore.ask({
			title: 'Revoke SSH Public Key?',
			description: 'Immediately removes this key from your SFTP authorized_keys file.',
			target: label,
			confirmLabel: 'Revoke Key'
		});
		if (!ok) return;
		const res = await deleteLivePortalSshKey(keyId, livePortalBase);
		if (!res.ok) {
			toastStore.push('Revoke failed', { description: res.message, tone: 'danger' });
			return;
		}
		await loadLiveSftp(livePortalBase);
		toastStore.push(res.message, { tone: 'warn' });
	}

	// Milestone 3: Per-Tenant Full Backups & 1-Click Staging Clone / Push-to-Live
	let liveBackups = $state<LivePortalBackupEntry[]>([]);
	let backupNote = $state('');
	let creatingBackup = $state(false);
	let restoringBackupId = $state<string | null>(null);
	let stagingBusyDomain = $state<string | null>(null);

	async function loadLiveBackups(base: string) {
		const res = await fetchLivePortalBackups(base);
		if (!res || !res.ok) return;
		liveBackups = res.backups;
	}

	async function handleCreatePortalBackup(e: SubmitEvent) {
		e.preventDefault();
		if (!livePortalBase || creatingBackup) return;
		creatingBackup = true;
		try {
			const res = await createLivePortalBackup(backupNote.trim() || undefined, livePortalBase);
			if (!res.ok) {
				toastStore.push('Backup failed', { description: res.message, tone: 'danger' });
				return;
			}
			backupNote = '';
			await loadLiveBackups(livePortalBase);
			toastStore.push(res.message, { tone: 'ok' });
		} finally {
			creatingBackup = false;
		}
	}

	async function handleRestorePortalBackup(bkp: LivePortalBackupEntry) {
		if (!livePortalBase || restoringBackupId) return;
		const ok = await confirmStore.ask({
			title: 'Restore Full Account Snapshot?',
			description: 'Overwrites current website files and tenant MariaDB databases from this verified SHA-256 archive.',
			target: bkp.filename,
			consequence: `Restores ${bkp.domains.length} domain(s) and ${bkp.databases.length} database(s). Unsaved edits since ${bkp.createdAt} will be replaced.`,
			confirmLabel: 'Hold to Restore Snapshot',
			mode: 'hold'
		});
		if (!ok) return;
		restoringBackupId = bkp.id;
		try {
			const res = await restoreLivePortalBackup(bkp.id, livePortalBase);
			toastStore.push(res.ok ? 'Account restored' : 'Restore failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			if (res.ok) {
				await Promise.all([loadLiveResources(livePortalBase), loadLiveApps(livePortalBase)]);
			}
		} finally {
			restoringBackupId = null;
		}
	}

	async function handleDeletePortalBackup(bkp: LivePortalBackupEntry) {
		if (!livePortalBase) return;
		const ok = await confirmStore.ask({
			title: 'Delete Backup Archive?',
			description: 'Permanently removes this .tar.gz snapshot from server storage.',
			target: bkp.filename,
			confirmLabel: 'Delete Backup'
		});
		if (!ok) return;
		const res = await deleteLivePortalBackup(bkp.id, livePortalBase);
		if (!res.ok) {
			toastStore.push('Delete failed', { description: res.message, tone: 'danger' });
			return;
		}
		await loadLiveBackups(livePortalBase);
		toastStore.push(res.message, { tone: 'warn' });
	}

	async function handleCloneStaging(sourceDomain: string) {
		if (!livePortalBase || stagingBusyDomain) return;
		stagingBusyDomain = sourceDomain;
		try {
			const res = await cloneLivePortalStaging(sourceDomain, livePortalBase);
			if (!res.ok) {
				toastStore.push('Staging clone failed', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.tenant) liveTenant = res.tenant;
			await Promise.all([loadLiveResources(livePortalBase), loadLiveApps(livePortalBase)]);
			toastStore.push(res.message, { tone: 'ok' });
		} finally {
			stagingBusyDomain = null;
		}
	}

	async function handlePushStaging(stagingDomain: string) {
		if (!livePortalBase || stagingBusyDomain) return;
		const liveTarget = stagingDomain.replace(/^staging\./, '');
		const ok = await confirmStore.ask({
			title: 'Push Staging to Live Production?',
			description: 'Promotes staging files to your live website while preserving production database credentials. An automatic pre-push backup snapshot is taken first.',
			target: `${stagingDomain} -> ${liveTarget}`,
			consequence: `Live files on https://${liveTarget} will be replaced with your staging copy.`,
			confirmLabel: 'Hold to Push Live',
			mode: 'hold'
		});
		if (!ok) return;
		stagingBusyDomain = stagingDomain;
		try {
			const res = await pushLivePortalStaging(stagingDomain, livePortalBase);
			toastStore.push(res.ok ? 'Staging promoted to live' : 'Push failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			if (res.ok) await loadLiveBackups(livePortalBase);
		} finally {
			stagingBusyDomain = null;
		}
	}

	function selectPortalTab(next: 'overview' | 'domains' | 'apps' | 'mail' | 'backups' | 'access') {
		activeTab = next;
		if (!livePortalDetected || livePortalBase === null) return;
		if (next === 'domains') void loadLiveDomainsSsl(livePortalBase);
		if (next === 'apps') void loadLiveApps(livePortalBase);
		if (next === 'mail') void loadLiveMailboxes(livePortalBase);
		if (next === 'backups') void loadLiveBackups(livePortalBase);
		if (next === 'access') void loadLiveSftp(livePortalBase);
	}

	async function loadLiveDomainsSsl(base: string) {
		loadingSsl = true;
		try {
			const res = await fetchLivePortalDomainsSsl(base);
			if (res.ok) {
				liveDomainsSsl = res.domains;
			}
		} finally {
			loadingSsl = false;
		}
	}

	function sslInfoFor(domain: string): LivePortalDomainSslEntry | null {
		return liveDomainsSsl.find((d) => d.domain.toLowerCase() === domain.toLowerCase()) ?? null;
	}

	function sslBadgeTone(status: string | undefined): 'ok' | 'warn' | 'danger' | 'neutral' {
		if (status === 'valid') return 'ok';
		if (status === 'expiring' || status === 'san-mismatch') return 'warn';
		if (status === 'expired' || status === 'missing-cert') return 'danger';
		return 'neutral';
	}

	function sslBadgeLabel(info: LivePortalDomainSslEntry | null): string {
		if (!info) return 'TLS 1.3 Active';
		if (info.status === 'valid') {
			return info.expiresDays ? `TLS Valid (${info.expiresDays}d)` : 'TLS Valid';
		}
		if (info.status === 'expiring') {
			return `Expiring (${info.expiresDays ?? 0}d)`;
		}
		if (info.status === 'san-mismatch') return 'SAN Mismatch';
		if (info.status === 'expired') return 'Cert Expired';
		if (info.status === 'missing-cert') return 'No Cert';
		return 'HTTPS Off';
	}

	async function handleIssuePortalSsl(domain: string) {
		if (!livePortalBase || issuingSslDomain) return;
		issuingSslDomain = domain;
		try {
			const res = await issueLivePortalDomainSsl(livePortalBase, domain);
			toastStore.push(res.ok ? `Auto-SSL updated for ${domain}` : 'Auto-SSL issue failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			await loadLiveDomainsSsl(livePortalBase);
		} finally {
			issuingSslDomain = null;
		}
	}

	function openPortalDbBrowser(dbName?: string) {
		if (dbName) {
			dbBrowserTarget = dbName;
		} else if (!dbBrowserTarget && portalDbNames.length > 0) {
			dbBrowserTarget = portalDbNames[0];
		}
		dbBrowserOpen = true;
		selectPortalTab('apps');
	}

	async function createNewPortalFolder(e: SubmitEvent) {
		e.preventDefault();
		const clean = newFolderName.trim().replace(/^\/+/, '');
		if (!clean || !livePortalBase || !fileDomain) return;
		const rel = filePath ? `${filePath}/${clean}` : clean;
		const res = await mkdirLivePortalFile(livePortalBase, fileDomain, rel);
		if (!res.ok) {
			toastStore.push('Failed creating folder', { description: res.message, tone: 'danger' });
			return;
		}
		newFolderName = '';
		await loadPortalFiles(fileDomain, filePath);
		toastStore.push(res.message, { tone: 'ok' });
	}

	async function handlePortalFileUpload(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file || !livePortalBase || !fileDomain) return;
		if (file.size > 25 * 1024 * 1024) {
			toastStore.push('Upload too large', {
				description: 'Maximum browser upload size is 25 MiB. Use SFTP for larger files.',
				tone: 'danger'
			});
			return;
		}
		uploadingFile = true;
		try {
			const buf = await file.arrayBuffer();
			const bytes = new Uint8Array(buf);
			let binary = '';
			const chunkSize = 0x8000;
			for (let i = 0; i < bytes.length; i += chunkSize) {
				binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
			}
			const b64 = btoa(binary);
			const res = await uploadLivePortalFile(livePortalBase, fileDomain, filePath, file.name, b64);
			toastStore.push(res.ok ? `Uploaded ${file.name}` : 'Upload failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			if (res.ok) {
				await Promise.all([loadPortalFiles(fileDomain, filePath), loadLiveResources(livePortalBase)]);
			}
		} finally {
			uploadingFile = false;
		}
	}

	function isExtractableArchive(name: string): boolean {
		const lower = name.toLowerCase();
		return lower.endsWith('.zip') || lower.endsWith('.tar.gz') || lower.endsWith('.tgz');
	}

	async function handleExtractPortalArchive(entry: LivePortalFileItem) {
		if (!livePortalBase || !fileDomain || extractingPath) return;
		extractingPath = entry.path;
		try {
			const res = await extractLivePortalFile(livePortalBase, fileDomain, entry.path);
			toastStore.push(res.ok ? 'Archive extracted' : 'Extract failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			if (res.ok) {
				await Promise.all([loadPortalFiles(fileDomain, filePath), loadLiveResources(livePortalBase)]);
			}
		} finally {
			extractingPath = null;
		}
	}

	function openRenamePortalModal(entry: LivePortalFileItem) {
		renameEntry = entry;
		renameNextName = entry.name;
	}

	async function submitRenamePortalFile(e: SubmitEvent) {
		e.preventDefault();
		if (!renameEntry || !livePortalBase || !fileDomain || !renameNextName.trim() || renamingFile) return;
		const cleanName = renameNextName.trim().replace(/^\/+/, '');
		if (cleanName.includes('/') || cleanName.includes('..')) {
			toastStore.push('Invalid filename', { description: 'Name cannot contain / or ..', tone: 'danger' });
			return;
		}
		const parentDir = renameEntry.path.includes('/')
			? renameEntry.path.slice(0, renameEntry.path.lastIndexOf('/'))
			: '';
		const nextPath = parentDir ? `${parentDir}/${cleanName}` : cleanName;
		renamingFile = true;
		try {
			const res = await renameLivePortalFile(livePortalBase, fileDomain, renameEntry.path, nextPath);
			toastStore.push(res.ok ? 'Item renamed' : 'Rename failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			if (res.ok) {
				if (editingFilePath === renameEntry.path) editingFilePath = nextPath;
				renameEntry = null;
				await loadPortalFiles(fileDomain, filePath);
			}
		} finally {
			renamingFile = false;
		}
	}

	async function loadLiveResources(base: string) {
		const res = await fetchLivePortalResources(base);
		if (!res || !res.ok) return;
		if (res.tenant) liveTenant = res.tenant;
		if (res.package !== undefined) livePackage = res.package;
		liveDatabases = res.databases ?? [];
		if (!fileDomain && res.domains.length > 0) {
			fileDomain = res.domains[0];
			void loadPortalFiles(res.domains[0], '');
		}
	}

	async function loadPortalFiles(domain: string, path: string) {
		if (!livePortalDetected || livePortalBase === null || !domain) return;
		loadingFiles = true;
		try {
			const res = await fetchLivePortalFiles(domain, path, livePortalBase);
			if (res && res.ok) {
				fileDomain = domain;
				filePath = path;
				fileEntries = res.entries;
			}
		} finally {
			loadingFiles = false;
		}
	}

	async function handleCreatePortalDb(e: SubmitEvent) {
		e.preventDefault();
		if (!newDbSuffix.trim() || creatingDb || !livePortalBase) return;
		creatingDb = true;
		try {
			const res = await createLivePortalDatabase(newDbSuffix.trim(), livePortalBase);
			if (!res.ok) {
				toastStore.push('Cannot create database', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.database && res.password) {
				createdDbCreds = {
					name: res.database.name,
					username: res.database.username,
					password: res.password
				};
			}
			newDbSuffix = '';
			await loadLiveResources(livePortalBase);
			toastStore.push(res.message, { tone: 'ok' });
		} finally {
			creatingDb = false;
		}
	}

	async function handleDropPortalDb(name: string) {
		if (!livePortalBase) return;
		const ok = await confirmStore.ask({
			title: 'Drop MariaDB Database?',
			description: 'Permanently drops this database and its scoped MariaDB user.',
			target: name,
			consequence: 'All tables and records inside this database will be erased immediately.',
			confirmLabel: 'Hold to Drop Database',
			mode: 'hold'
		});
		if (!ok) return;
		const res = await dropLivePortalDatabase(name, livePortalBase);
		if (!res.ok) {
			toastStore.push('Drop failed', { description: res.message, tone: 'danger' });
			return;
		}
		await loadLiveResources(livePortalBase);
		toastStore.push(res.message, { tone: 'warn' });
	}

	async function openPortalFile(entry: LivePortalFileItem) {
		if (entry.isDir) {
			await loadPortalFiles(fileDomain, entry.path);
			return;
		}
		if (!livePortalBase) return;
		const res = await readLivePortalFile(fileDomain, entry.path, livePortalBase);
		if (!res.ok) {
			toastStore.push('Cannot open file', { description: res.message, tone: 'warn' });
			return;
		}
		editingFilePath = entry.path;
		editingFileContent = res.content ?? '';
	}

	async function savePortalFile() {
		if (!livePortalBase || !editingFilePath) return;
		savingFile = true;
		try {
			const res = await writeLivePortalFile(
				fileDomain,
				editingFilePath,
				editingFileContent,
				livePortalBase
			);
			toastStore.push(res.ok ? 'File saved live' : 'Save failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			if (res.ok) {
				await loadPortalFiles(fileDomain, filePath);
			}
		} finally {
			savingFile = false;
		}
	}

	async function createNewPortalFile(e: SubmitEvent) {
		e.preventDefault();
		const clean = newFileName.trim().replace(/^\/+/, '');
		if (!clean || !livePortalBase || !fileDomain) return;
		const rel = filePath ? `${filePath}/${clean}` : clean;
		const res = await writeLivePortalFile(fileDomain, rel, '', livePortalBase);
		if (!res.ok) {
			toastStore.push('Failed creating file', { description: res.message, tone: 'danger' });
			return;
		}
		newFileName = '';
		await loadPortalFiles(fileDomain, filePath);
		editingFilePath = rel;
		editingFileContent = '';
	}

	async function removePortalFile(entry: LivePortalFileItem) {
		if (!livePortalBase) return;
		const ok = await confirmStore.ask({
			title: `Delete ${entry.isDir ? 'Folder' : 'File'}?`,
			description: 'Permanently removes this item from your hosting domain folder.',
			target: `${fileDomain}/${entry.path}`,
			confirmLabel: 'Delete'
		});
		if (!ok) return;
		const res = await deleteLivePortalFile(fileDomain, entry.path, livePortalBase);
		if (res.ok) {
			if (editingFilePath === entry.path) editingFilePath = null;
			await loadPortalFiles(fileDomain, filePath);
			toastStore.push(res.message, { tone: 'warn' });
		} else {
			toastStore.push('Delete failed', { description: res.message, tone: 'danger' });
		}
	}

	$effect(() => {
		if (portalBooted) return;
		portalBooted = true;
		const base = resolveLiveApiBase();
		if (base === null) return;
		const ssoToken = ssoParam;
		void (async () => {
			if (ssoToken) {
				livePortalLoading = true;
				const ex = await exchangeLivePortalSso(ssoToken, base);
				livePortalLoading = false;
				if (ex.ok && ex.tenant) {
					livePortalBase = base;
					livePortalDetected = true;
					liveTenant = ex.tenant;
					livePackage = ex.package ?? null;
					liveImpersonated = ex.impersonated ?? true;
					void loadLiveResources(base);
					toastStore.push(`Admin SSO active for ${ex.tenant.username}`, { tone: 'ok' });
					return;
				}
			}
			const me = await fetchLivePortalMe(base);
			if (!me) return;
			livePortalBase = base;
			livePortalDetected = true;
			liveServerIpv4 = me.serverIpv4;
			if (!me.authenticated || !me.tenant) {
				void goto('/portal/login');
				return;
			}
			liveTenant = me.tenant;
			livePackage = me.package;
			liveImpersonated = me.impersonated;
			void loadLiveResources(base);
		})();
	});

	const isImpersonating = $derived(
		livePortalDetected ? liveImpersonated : page.url.searchParams.get('impersonate') === '1'
	);

	const tenant = $derived(
		livePortalDetected
			? liveTenant
			: panelStore.hosting.tenants.find((t) => t.username === tenantParam) ??
					panelStore.hosting.tenants[0] ??
					null
	);

	const pkg = $derived(
		livePortalDetected
			? livePackage
			: tenant
				? panelStore.hosting.packages.find((p) => p.id === tenant.packageId) ?? null
				: null
	);

	const tenantSites = $derived(
		tenant
			? panelStore.phpWp.sites.filter(
					(s) =>
						s.domain === tenant.primaryDomain ||
						tenant.addonDomains.includes(s.domain) ||
						s.domain.endsWith(`.${tenant.primaryDomain}`)
				)
			: []
	);

	const portalDbNames = $derived(
		livePortalDetected
			? liveDatabases.map((d) => d.name)
			: tenant
				? [`tn_${tenant.username}_wp`]
				: []
	);

	let activeTab = $state<'overview' | 'domains' | 'apps' | 'mail' | 'backups' | 'access'>('overview');
	let newAddon = $state('');
	let currentPw = $state('');
	let nextPw = $state('');
	let savingPw = $state(false);
	let userMenuOpen = $state(false);
	let logoutConfirmOpen = $state(false);
	let menuWrapperEl = $state<HTMLDivElement | null>(null);

	function handleWindowClick(e: MouseEvent) {
		if (userMenuOpen && menuWrapperEl && !menuWrapperEl.contains(e.target as Node)) {
			userMenuOpen = false;
		}
	}

	async function confirmPortalLogout() {
		logoutConfirmOpen = false;
		userMenuOpen = false;
		if (livePortalDetected && livePortalBase !== null) {
			await logoutLivePortal(livePortalBase);
			liveTenant = null;
			livePackage = null;
		}
		toastStore.push('Signed out of Customer Portal', { tone: 'info' });
		await goto('/portal/login');
	}

	function pct(used: number, max: number): number {
		return Math.min(100, Math.round((used / Math.max(1, max)) * 100));
	}

	async function handleAddAddon(e: SubmitEvent) {
		e.preventDefault();
		if (!tenant || !newAddon.trim()) return;
		if (livePortalDetected && livePortalBase !== null) {
			const res = await addLivePortalDomain(newAddon.trim(), livePortalBase);
			if (!res.ok || !res.tenant) {
				toastStore.push('Cannot add domain', { description: res.message, tone: 'warn' });
				return;
			}
			liveTenant = res.tenant;
			toastStore.push(res.message, { tone: 'ok' });
			newAddon = '';
			return;
		}
		panelStore.addTenantAddonDomain(tenant.id, newAddon);
		newAddon = '';
	}

	async function handleRemoveAddon(dom: string) {
		if (!tenant) return;
		if (livePortalDetected && livePortalBase !== null) {
			const res = await removeLivePortalDomain(dom, livePortalBase);
			if (!res.ok || !res.tenant) {
				toastStore.push('Cannot remove domain', { description: res.message, tone: 'danger' });
				return;
			}
			liveTenant = res.tenant;
			toastStore.push(res.message, { tone: 'info' });
			return;
		}
		panelStore.removeTenantAddonDomain(tenant.id, dom);
	}

	async function handleChangePortalPassword(e: SubmitEvent) {
		e.preventDefault();
		if (!nextPw.trim()) return;
		savingPw = true;
		try {
			if (livePortalDetected && livePortalBase !== null) {
				const res = await changeLivePortalPassword(currentPw, nextPw, livePortalBase);
				toastStore.push(res.ok ? 'Portal password updated' : 'Password update failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				if (res.ok) {
					currentPw = '';
					nextPw = '';
				}
				return;
			}
			toastStore.push('Portal password updated (Mock Mode)', { tone: 'ok' });
			currentPw = '';
			nextPw = '';
		} finally {
			savingPw = false;
		}
	}

	async function copySftp() {
		if (!tenant) return;
		const hostIp = liveServerIpv4 ?? panelStore.system.ipv4;
		const uri = `sftp://${tenant.username}@${hostIp}:22/home/${tenant.username}/public_html`;
		try {
			await navigator.clipboard.writeText(uri);
		} catch {
			// ignore in headless
		}
		toastStore.push('SFTP connection URI copied', { description: uri, tone: 'ok' });
	}
</script>

<svelte:window
	onclick={handleWindowClick}
	onkeydown={(e) => {
		if (e.key === 'Escape' && userMenuOpen) userMenuOpen = false;
	}}
/>

<div class="min-h-dvh flex flex-col">
	<!-- Admin Impersonation Notice Bar -->
	{#if isImpersonating && tenant}
		<div
			class="flex flex-wrap items-center justify-between gap-2 px-4 py-2 text-xs font-medium lg:px-8"
			style="background: var(--accent); color: #fff;"
		>
			<span>
				Admin SSO Impersonation — Viewing isolated Customer Portal as <strong class="font-mono">{tenant.username}</strong>
			</span>
			<a
				href="/plugins/hosting-tenants/accounts/{encodeURIComponent(tenant.username)}"
				class="inline-flex items-center gap-1 rounded-md bg-white/15 px-2.5 py-1 hover:bg-white/25"
			>
				<ArrowLeft size={12} />
				Return to WHM Admin
			</a>
		</div>
	{/if}

	<!-- Customer-Scoped Topbar (No Admin Sidebar / No Server Switcher) -->
	<header
		class="sticky top-0 z-30 flex h-14 items-center justify-between gap-3 border-b px-4 backdrop-blur-md lg:px-8"
		style="background: color-mix(in srgb, var(--bg-canvas) 88%, transparent); border-color: var(--border-subtle);"
	>
		<div class="flex items-center gap-3">
			<div
				class="flex size-8 items-center justify-center rounded-lg border"
				style="background: var(--accent-soft); border-color: var(--accent-border); color: var(--accent);"
			>
				<Globe size={16} />
			</div>
			<div class="leading-tight">
				<div class="flex items-center gap-2">
					<span class="text-sm font-semibold">Hosting Portal</span>
					{#if tenant}
						<Badge tone="accent">{tenant.username}</Badge>
					{/if}
				</div>
				{#if tenant}
					<p class="font-mono text-[11px]" style="color: var(--text-muted);">
						{tenant.primaryDomain} · {pkg?.name ?? 'Hosting Plan'}
					</p>
				{/if}
			</div>
		</div>

		<div class="flex items-center gap-2">
			<button
				type="button"
				class="vp-btn vp-btn-secondary p-2"
				aria-label="Toggle theme"
				onclick={() => themeStore.toggleQuick()}
			>
				{#if themeStore.resolved === 'dark'}
					<Sun size={15} />
				{:else}
					<Moon size={15} />
				{/if}
			</button>

			{#if tenant}
				<div bind:this={menuWrapperEl} class="relative">
					<button
						type="button"
						class="vp-btn vp-btn-secondary flex items-center gap-2 py-1 pr-2.5 pl-1.5 text-xs"
						aria-haspopup="menu"
						aria-expanded={userMenuOpen}
						aria-label="Customer account menu ({tenant.username})"
						onclick={() => (userMenuOpen = !userMenuOpen)}
					>
						<span
							class="flex size-6 items-center justify-center rounded-full font-mono text-[11px] font-bold uppercase"
							style="background: var(--accent-soft); color: var(--accent);"
						>
							{tenant.username.slice(0, 1)}
						</span>
						<span class="font-mono text-xs font-medium">{tenant.username}</span>
					</button>

					{#if userMenuOpen}
						<div
							role="menu"
							aria-label="Customer account actions"
							class="absolute right-0 mt-2 w-56 rounded-xl border p-1.5 shadow-xl"
							style="background: var(--bg-surface); border-color: var(--border-strong);"
						>
							<div class="border-b px-3 py-2" style="border-color: var(--border-subtle);">
								<div class="font-mono text-xs font-semibold">{tenant.username}</div>
								<div class="truncate text-[11px]" style="color: var(--text-muted);">
									{tenant.ownerEmail}
								</div>
							</div>
							<div class="pt-1">
								<button
									type="button"
									role="menuitem"
									class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-xs font-medium transition-colors hover:bg-[var(--danger-soft)]"
									style="color: var(--danger);"
									onclick={() => {
										userMenuOpen = false;
										logoutConfirmOpen = true;
									}}
								>
									<LogOut size={14} />
									<span>Sign Out</span>
								</button>
							</div>
						</div>
					{/if}
				</div>
			{/if}
		</div>
	</header>

	<main class="mx-auto w-full max-w-6xl flex-1 px-4 py-6 space-y-6 lg:px-8">
		{#if livePortalLoading}
			<div class="vp-card p-10 text-center space-y-2">
				<p class="text-sm font-semibold">Verifying Customer Portal session…</p>
			</div>
		{:else if !tenant || !pkg}
			<div class="vp-card p-10 text-center space-y-3">
				<p class="text-sm font-semibold">No active hosting account selected</p>
				<a href="/portal/login" class="vp-btn vp-btn-primary">Sign in to Hosting Portal</a>
			</div>
		{:else}
			<!-- Quota Meters -->
			<section class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
				<div class="vp-card p-4 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Disk Storage</span>
						<span class="font-mono font-semibold">{tenant.diskUsedGb} / {pkg.diskQuotaGb} GB</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.diskUsedGb, pkg.diskQuotaGb)}%; background: var(--accent);"></div>
					</div>
				</div>
				<div class="vp-card p-4 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Monthly Bandwidth</span>
						<span class="font-mono font-semibold">{tenant.bandwidthUsedGb} / {pkg.bandwidthGb} GB</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.bandwidthUsedGb, pkg.bandwidthGb)}%; background: var(--ok);"></div>
					</div>
				</div>
				<div class="vp-card p-4 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Inodes Used</span>
						<span class="font-mono font-semibold">
							{tenant.inodesUsed.toLocaleString()} / {pkg.maxInodes.toLocaleString()}
						</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.inodesUsed, pkg.maxInodes)}%; background: var(--accent);"></div>
					</div>
				</div>
				<div class="vp-card p-4 space-y-1">
					<p class="text-xs" style="color: var(--text-secondary);">Allocated Compute</p>
					<p class="font-mono text-sm font-semibold">{pkg.cpuCoresLimit} vCPU · {pkg.ramLimitGb} GB RAM</p>
					<p class="font-mono text-[10px]" style="color: var(--ok);">Isolated cgroups v2 slice</p>
				</div>
			</section>

			<!-- Customer Navigation Tabs -->
			<div
				class="inline-flex flex-wrap rounded-xl border p-1 text-xs"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				role="tablist"
			>
				{#each [
					{ id: 'overview', label: 'Home' },
					{ id: 'domains', label: `Domains (${tenant.domainsCount}/${pkg.maxDomains})` },
					{ id: 'apps', label: 'Apps & Databases' },
					{ id: 'mail', label: 'Email & Mailboxes' },
					{ id: 'backups', label: 'Backups & Staging' },
					{ id: 'access', label: 'Files, SFTP & Security' }
				] as tab (tab.id)}
					<button
						type="button"
						role="tab"
						aria-selected={activeTab === tab.id}
						class="rounded-lg px-3 py-1.5 font-medium transition-colors"
						style={activeTab === tab.id
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
						onclick={() => selectPortalTab(tab.id as typeof activeTab)}
					>
						{tab.label}
					</button>
				{/each}
			</div>

			{#if activeTab === 'overview'}
				<!-- cPanel-style Quick Launch Grid -->
				<section class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Globe size={16} style="color: var(--accent);" />
								Websites &amp; SSL
							</div>
							<Badge tone="ok">{tenant.domainsCount} / {pkg.maxDomains}</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Primary domain <strong class="font-mono">{tenant.primaryDomain}</strong> with Auto-SSL TLS 1.3.
						</p>
						<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => selectPortalTab('domains')}>
							Manage Domains &amp; SSL →
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Mail size={16} style="color: var(--accent);" />
								Email &amp; Webmail
							</div>
							<Badge tone="neutral">{tenant.mailboxesCount} / {pkg.maxMailboxes}</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Zero-Access encrypted Webmail (sign in directly with your mailbox email &amp; password).
						</p>
						<div class="flex flex-wrap gap-2">
							<button
								type="button"
								class="vp-btn vp-btn-secondary text-xs"
								onclick={() => selectPortalTab('mail')}
							>
								Manage Mailboxes →
							</button>
							{#if pkg.features.webmailSso}
								<a href="/webmail" class="vp-btn vp-btn-primary text-xs">
									<ExternalLink size={12} />
									Open Webmail
								</a>
							{:else}
								<button type="button" class="vp-btn vp-btn-secondary text-xs" disabled>
									<Lock size={12} />
									Webmail Disabled
								</button>
							{/if}
						</div>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Database size={16} style="color: var(--accent);" />
								MariaDB &amp; Table Browser
							</div>
							<Badge tone="neutral">{tenant.databasesCount} / {pkg.maxDatabases}</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Browse tables, inspect schema, run scoped SQL queries &amp; import <code class="font-mono">.sql</code> dumps directly — zero exposed phpMyAdmin URL.
						</p>
						<button
							type="button"
							class="vp-btn vp-btn-secondary text-xs"
							onclick={() => openPortalDbBrowser()}
						>
							<Table2 size={12} />
							Open Table Browser &amp; SQL
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Layers size={16} style="color: var(--accent);" />
								WordPress Toolkit
							</div>
							<Badge tone={pkg.features.wpStaging ? 'ok' : 'neutral'}>
								{pkg.features.wpStaging ? 'Staging Included' : 'Starter Tier'}
							</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							{tenantSites.length} app(s) detected on PHP 8.3/8.4 FPM with hardened WP defaults.
						</p>
						<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => selectPortalTab('apps')}>
							Open WordPress Apps →
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<FolderOpen size={16} style="color: var(--accent);" />
								Files &amp; SFTP Chroot
							</div>
							<Badge tone="ok">Port 22 TLS</Badge>
						</div>
						<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
							/home/{tenant.username}/sites
						</p>
						<div class="flex flex-wrap gap-2">
							<button type="button" class="vp-btn vp-btn-primary text-xs" onclick={() => selectPortalTab('access')}>
								<FolderOpen size={12} />
								Open File Manager
							</button>
							<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => void copySftp()}>
								<Copy size={12} />
								Copy SFTP URI
							</button>
						</div>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<ShieldCheck size={16} style="color: var(--ok);" />
								Account Isolation
							</div>
							<Badge tone="ok" dot>Active</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Kernel UID <code class="font-mono">{tenant.username}</code> · Isolated PHP-FPM pool (<code class="font-mono">open_basedir</code> jailed) · Fail2Ban &amp; Auto-SSL.
						</p>
						<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => selectPortalTab('access')}>
							View Plan Features →
						</button>
					</div>
				</section>
			{:else if activeTab === 'domains'}
				<section class="vp-card p-5 space-y-4">
					<div class="flex flex-col justify-between gap-2 sm:flex-row sm:items-center">
						<div>
							<h3 class="text-sm font-semibold">Your Domains &amp; Auto-SSL ({tenant.domainsCount} / {pkg.maxDomains})</h3>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Add addon domains directly under <code class="font-mono">/home/{tenant.username}/sites</code> with live per-domain X.509 certificate inspection &amp; Auto-SSL.
							</p>
						</div>
						{#if livePortalDetected && livePortalBase}
							<button
								type="button"
								class="vp-btn vp-btn-secondary text-xs shrink-0 self-start sm:self-auto"
								disabled={loadingSsl}
								onclick={() => void loadLiveDomainsSsl(livePortalBase!)}
							>
								<RefreshCw size={12} class={loadingSsl ? 'animate-spin' : ''} />
								Refresh SSL Status
							</button>
						{/if}
					</div>

					<form class="flex flex-col gap-2 sm:flex-row" onsubmit={handleAddAddon}>
						<input
							type="text"
							aria-label="Add customer addon domain"
							placeholder="newsite.{tenant.primaryDomain}"
							class="vp-input flex-1 font-mono text-xs"
							required
							bind:value={newAddon}
						/>
						<button type="submit" class="vp-btn vp-btn-primary text-xs shrink-0">
							<Plus size={13} />
							Add Domain
						</button>
					</form>

					<div class="space-y-2.5">
						{#each [
							{ dom: tenant.primaryDomain, primary: true },
							...tenant.addonDomains.map((d) => ({ dom: d, primary: false }))
						] as item (item.dom)}
							<div
								class="rounded-xl border px-4 py-3 space-y-1.5"
								style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
							>
								<div class="flex flex-col justify-between gap-2 sm:flex-row sm:items-center">
									<div class="flex flex-wrap items-center gap-2">
										<a
											href={`https://${item.dom}`}
											target="_blank"
											rel="noreferrer"
											class="inline-flex items-center gap-1 font-mono text-xs font-semibold hover:underline"
										>
											{item.dom}
											<ExternalLink size={11} style="color: var(--text-muted);" />
										</a>
										{#if item.primary}
											<Badge tone="ok">Primary</Badge>
										{/if}
										<Badge tone={sslBadgeTone(sslInfoFor(item.dom)?.status)} dot>
											{sslBadgeLabel(sslInfoFor(item.dom))}
										</Badge>
										{#if sslInfoFor(item.dom)?.issuer}
											<span class="font-mono text-[11px]" style="color: var(--text-muted);">
												{sslInfoFor(item.dom)?.issuer}
											</span>
										{/if}
									</div>
									<div class="flex items-center gap-1.5 shrink-0">
										{#if livePortalDetected}
											<button
												type="button"
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
												disabled={issuingSslDomain !== null}
												onclick={() => void handleIssuePortalSsl(item.dom)}
											>
												<ShieldCheck size={12} />
												{issuingSslDomain === item.dom ? 'Issuing…' : 'Issue / Verify SSL'}
											</button>
										{/if}
										{#if !item.primary}
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												aria-label={`Remove ${item.dom}`}
												onclick={async () => {
													const ok = await confirmStore.ask({
														title: 'Remove Addon Domain?',
														description:
															'Detaches this addon domain from your hosting account immediately.',
														target: item.dom,
														confirmLabel: 'Remove Domain'
													});
													if (ok) await handleRemoveAddon(item.dom);
												}}
											>
												<Trash2 size={13} style="color: var(--danger);" />
											</button>
										{/if}
									</div>
								</div>
								{#if sslInfoFor(item.dom)?.warning}
									<p class="flex items-center gap-1.5 text-[11px]" style="color: var(--warn);">
										<AlertTriangle size={12} class="shrink-0" />
										<span>{sslInfoFor(item.dom)?.warning}</span>
									</p>
								{/if}
							</div>
						{/each}
					</div>
				</section>
			{:else if activeTab === 'apps'}
				<!-- Scoped Customer MariaDB Databases -->
				{#if livePortalDetected}
					<section class="vp-card p-5 space-y-4">
						<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
							<div>
								<h3 class="text-sm font-semibold flex items-center gap-2">
									<Database size={15} style="color: var(--accent);" />
									Your MariaDB Databases ({liveDatabases.length} / {pkg.maxDatabases})
								</h3>
								<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
									Strictly prefixed &amp; isolated to your account (<code class="font-mono">tn_{tenant.username}_*</code>).
								</p>
							</div>
							<form class="flex items-center gap-2" onsubmit={handleCreatePortalDb}>
								<input
									type="text"
									required
									placeholder="shop"
									aria-label="New database suffix"
									class="vp-input w-36 font-mono text-xs"
									bind:value={newDbSuffix}
								/>
								<button
									type="submit"
									class="vp-btn vp-btn-primary text-xs shrink-0"
									disabled={creatingDb || liveDatabases.length >= pkg.maxDatabases}
								>
									<Plus size={13} />
									{creatingDb ? 'Creating…' : 'Create DB'}
								</button>
							</form>
						</div>

						{#if createdDbCreds}
							<div
								class="rounded-xl border p-3.5 text-xs flex flex-col justify-between gap-2 sm:flex-row sm:items-center"
								style="border-color: color-mix(in srgb, var(--ok) 45%, var(--border-subtle)); background: var(--ok-soft);"
							>
								<div class="font-mono text-[11px]">
									<strong>{createdDbCreds.name}</strong> · User: <strong>{createdDbCreds.username}</strong> · Password: <strong>{createdDbCreds.password}</strong>
								</div>
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2 py-1 text-[11px] shrink-0"
									onclick={() => (createdDbCreds = null)}
								>
									Dismiss
								</button>
							</div>
						{/if}

						{#if liveDatabases.length === 0}
							<div class="rounded-xl border p-8 text-center text-xs" style="border-color: var(--border-subtle); color: var(--text-muted);">
								No databases provisioned yet. Enter a name above to create your first MariaDB database.
							</div>
						{:else}
							<div class="space-y-2">
								{#each liveDatabases as db (db.name)}
									<div
										class="flex items-center justify-between rounded-xl border px-4 py-2.5"
										style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
									>
										<div>
											<p class="font-mono text-xs font-semibold">{db.name}</p>
											<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
												{db.username}@{db.host} · {db.sizeMb} MB · {db.tablesCount} table(s)
											</p>
										</div>
										<div class="flex items-center gap-1.5 shrink-0">
											<button
												type="button"
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
												onclick={() => openPortalDbBrowser(db.name)}
											>
												<Table2 size={12} />
												Browse Tables &amp; SQL
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label={`Drop ${db.name}`}
												onclick={() => void handleDropPortalDb(db.name)}
											>
												<Trash2 size={14} />
											</button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					</section>
				{/if}

				<!-- Scoped Tenant Table Browser & SQL Runner (Adminer-lite) -->
				{#if dbBrowserOpen}
					<section class="space-y-2">
						<div class="flex items-center justify-between">
							<p class="text-xs font-medium" style="color: var(--text-secondary);">
								Tenant-isolated SQL &amp; Table Browser — restricted strictly to <code class="font-mono">tn_{tenant.username}_*</code> databases.
							</p>
							<button
								type="button"
								class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
								onclick={() => (dbBrowserOpen = false)}
							>
								Hide Browser
							</button>
						</div>
						<DbTableBrowser
							pluginId="mariadb-db"
							engineLabel="MariaDB (Tenant Scoped)"
							apiMode="portal"
							portalBase={livePortalDetected ? livePortalBase : null}
							databases={portalDbNames}
							initialDb={dbBrowserTarget}
						/>
					</section>
				{:else if !livePortalDetected}
					<section class="vp-card p-4 flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
						<div class="flex items-center gap-2.5">
							<Table2 size={16} style="color: var(--accent);" />
							<div>
								<h3 class="text-sm font-semibold">Tenant Table Browser &amp; SQL Runner</h3>
								<p class="text-xs" style="color: var(--text-secondary);">
									Inspect tables, browse rows, run SQL queries &amp; import <code class="font-mono">.sql</code> dumps scoped to <code class="font-mono">tn_{tenant.username}_*</code>.
								</p>
							</div>
						</div>
						<button
							type="button"
							class="vp-btn vp-btn-secondary text-xs shrink-0"
							onclick={() => openPortalDbBrowser()}
						>
							<Table2 size={13} />
							Open Table Browser &amp; SQL
						</button>
					</section>
				{/if}

				<section class="vp-card p-5 space-y-4">
					<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
						<div>
							<h3 class="text-sm font-semibold flex items-center gap-2">
								<Rocket size={15} style="color: var(--accent);" />
								1-Click WordPress &amp; Laravel Installer
							</h3>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Deploys isolated under Linux UID <code class="font-mono">{tenant.username}</code> with an auto-provisioned MariaDB database &amp; hardened Nginx rules.
							</p>
						</div>
					</div>

					{#if livePortalDetected}
						<form
							class="grid gap-2.5 sm:grid-cols-4 items-end rounded-xl border p-3.5"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
							onsubmit={handleInstallPortalApp}
						>
							<label class="block space-y-1 text-xs font-medium sm:col-span-2">
								<span>Target Domain</span>
								<select class="vp-input w-full font-mono text-xs" bind:value={installAppDomain}>
									<option value={tenant.primaryDomain}>{tenant.primaryDomain}</option>
									{#each tenant.addonDomains as d (d)}
										<option value={d}>{d}</option>
									{/each}
								</select>
							</label>
							<label class="block space-y-1 text-xs font-medium">
								<span>Application</span>
								<select class="vp-input w-full text-xs" bind:value={installAppType}>
									<option value="wordpress">WordPress Core</option>
									<option value="laravel">Laravel (PHP 8.x)</option>
								</select>
							</label>
							<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={installingApp}>
								<Rocket size={13} />
								{installingApp ? 'Installing…' : 'Install App'}
							</button>
						</form>

						{#if installedAppBanner}
							<div
								class="rounded-xl border p-3.5 text-xs space-y-1"
								style="border-color: color-mix(in srgb, var(--ok) 45%, var(--border-subtle)); background: var(--ok-soft);"
							>
								<div class="flex items-center justify-between gap-2">
									<strong>
										Installed {installedAppBanner.appType} ({installedAppBanner.mode}) on {installedAppBanner.domain}
									</strong>
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2 py-0.5 text-[11px]"
										onclick={() => (installedAppBanner = null)}
									>
										Dismiss
									</button>
								</div>
								<p class="font-mono text-[11px]">
									DB: <strong>{installedAppBanner.dbName}</strong> · User: <strong>{installedAppBanner.dbUser}</strong> · Password: <strong>{installedAppBanner.dbPass}</strong>
								</p>
							</div>
						{/if}

						{#if liveApps.length > 0}
							<div class="space-y-2">
								{#each liveApps as app (app.domain)}
									<div
										class="rounded-xl border p-3.5 flex flex-col justify-between gap-2 sm:flex-row sm:items-center"
										style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
									>
										<div>
											<div class="flex flex-wrap items-center gap-2">
												<a
													href={app.url}
													target="_blank"
													rel="noreferrer"
													class="font-mono text-xs font-semibold inline-flex items-center gap-1 hover:underline"
												>
													{app.domain}
													<ExternalLink size={11} style="color: var(--text-muted);" />
												</a>
												<Badge tone={app.appType === 'wordpress' || app.appType === 'laravel' ? 'ok' : 'neutral'}>
													{app.appType}{app.version ? ` ${app.version}` : ''}
												</Badge>
												{#if app.databaseName}
													<Badge tone="neutral">{app.databaseName}</Badge>
												{/if}
											</div>
											<p class="mt-1 font-mono text-[11px]" style="color: var(--text-muted);">
												{app.docRoot}
											</p>
										</div>
										<a href={app.url} target="_blank" rel="noreferrer" class="vp-btn vp-btn-secondary text-xs shrink-0">
											<ExternalLink size={12} />
											Open Site
										</a>
									</div>
								{/each}
							</div>
						{/if}
					{:else if tenantSites.length === 0}
						<p class="py-6 text-center text-xs" style="color: var(--text-muted);">
							No WordPress sites installed on {tenant.primaryDomain} yet.
						</p>
					{:else}
						<div class="space-y-3">
							{#each tenantSites as site (site.id)}
								<div
									class="rounded-xl border p-4 flex flex-col justify-between gap-3 sm:flex-row sm:items-center"
									style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
								>
									<div>
										<div class="flex items-center gap-2">
											<span class="font-mono text-xs font-semibold">{site.domain}</span>
											<Badge tone="ok">PHP {site.phpVersion}</Badge>
											<Badge tone="neutral">{site.cacheMode}</Badge>
										</div>
										<p class="mt-1 font-mono text-[11px]" style="color: var(--text-secondary);">
											Database: {site.databaseName}
										</p>
									</div>
									<div class="flex flex-wrap gap-1.5">
										<button
											type="button"
											class="vp-btn vp-btn-primary text-xs"
											onclick={() =>
												toastStore.push(`WP-Admin SSO ready for ${site.domain}`, { tone: 'ok' })}
										>
											<ExternalLink size={12} />
											WP-Admin SSO
										</button>
										{#if pkg.features.wpStaging}
											<button
												type="button"
												class="vp-btn vp-btn-secondary text-xs"
												onclick={() => panelStore.createWpStaging(site.id)}
											>
												<Layers size={12} />
												Clone Staging
											</button>
										{:else}
											<span class="inline-flex items-center gap-1 px-2 text-[11px]" style="color: var(--text-muted);">
												<Lock size={11} /> Staging (Upgrade Plan)
											</span>
										{/if}
									</div>
								</div>
							{/each}
						</div>
					{/if}
				</section>
			{:else if activeTab === 'mail'}
				<section class="vp-card p-5 space-y-4">
					<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
						<div>
							<h3 class="text-sm font-semibold flex items-center gap-2">
								<Mail size={15} style="color: var(--accent);" />
								Domain Mailboxes ({liveMailboxes.length} / {liveMailLimit})
							</h3>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Provision encrypted Postfix/Dovecot (<code class="font-mono">mail_crypt</code> EC P-256) mailboxes strictly scoped to your domains.
							</p>
						</div>
						{#if pkg.features.webmailSso}
							<a href="/webmail" class="vp-btn vp-btn-primary text-xs shrink-0">
								<ExternalLink size={12} />
								Open Encrypted Webmail
							</a>
						{/if}
					</div>

					{#if !livePortalDetected}
						<div class="rounded-xl border p-8 text-center text-xs" style="color: var(--text-muted); border-color: var(--border-subtle);">
							Sign in to the live Customer Portal (<code class="font-mono">:2083</code>) to manage real domain mailboxes.
						</div>
					{:else if !liveMailAvailable}
						<div class="rounded-xl border p-8 text-center text-xs space-y-2" style="color: var(--text-muted); border-color: var(--border-subtle);">
							<Mail size={24} class="mx-auto" style="color: var(--accent);" />
							<p class="font-semibold" style="color: var(--text-primary);">Mail Server plugin is not active</p>
							<p>Ask your server administrator to enable the official Mail Server plugin to provision real mailboxes.</p>
						</div>
					{:else}
						<form
							class="grid gap-2.5 sm:grid-cols-4 items-end rounded-xl border p-3.5"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
							onsubmit={handleCreatePortalMailbox}
						>
							<label class="block space-y-1 text-xs font-medium">
								<span>Username</span>
								<input
									type="text"
									required
									placeholder="support"
									class="vp-input w-full font-mono text-xs"
									bind:value={newMbLocal}
								/>
							</label>
							<label class="block space-y-1 text-xs font-medium">
								<span>Domain</span>
								<select class="vp-input w-full font-mono text-xs" bind:value={newMbDomain}>
									<option value={tenant.primaryDomain}>@{tenant.primaryDomain}</option>
									{#each tenant.addonDomains as d (d)}
										<option value={d}>@{d}</option>
									{/each}
								</select>
							</label>
							<label class="block space-y-1 text-xs font-medium">
								<span>Password (optional)</span>
								<input
									type="password"
									placeholder="Auto-generate"
									class="vp-input w-full text-xs"
									bind:value={newMbPassword}
								/>
							</label>
							<button
								type="submit"
								class="vp-btn vp-btn-primary text-xs"
								disabled={creatingMb || liveMailboxes.length >= liveMailLimit}
							>
								<Plus size={13} />
								{creatingMb ? 'Creating…' : 'Create Mailbox'}
							</button>
						</form>

						{#if createdMbBanner}
							<div
								class="rounded-xl border p-3.5 text-xs space-y-1"
								style="border-color: color-mix(in srgb, var(--ok) 45%, var(--border-subtle)); background: var(--ok-soft);"
							>
								<div class="flex items-center justify-between gap-2">
									<strong class="font-mono">{createdMbBanner.email}</strong>
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2 py-0.5 text-[11px]"
										onclick={() => (createdMbBanner = null)}
									>
										Dismiss
									</button>
								</div>
								{#if createdMbBanner.password}
									<p class="font-mono text-[11px]">
										Password: <strong>{createdMbBanner.password}</strong>
									</p>
								{/if}
								{#if createdMbBanner.recoveryKey}
									<p class="font-mono text-[11px]">
										Zero-Access Recovery Key: <strong>{createdMbBanner.recoveryKey}</strong>
									</p>
								{/if}
							</div>
						{/if}

						{#if liveMailboxes.length === 0}
							<div class="rounded-xl border p-10 text-center space-y-2" style="border-color: var(--border-subtle);">
								<Mail size={26} class="mx-auto" style="color: var(--accent);" />
								<p class="text-sm font-semibold">No mailboxes yet</p>
								<p class="text-xs" style="color: var(--text-muted);">
									Create your first mailbox above — your domain is automatically configured in Postfix &amp; Dovecot.
								</p>
							</div>
						{:else}
							<div class="space-y-2">
								{#each liveMailboxes as mb (mb.id)}
									<div
										class="flex flex-col justify-between gap-2 rounded-xl border px-4 py-3 sm:flex-row sm:items-center"
										style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
									>
										<div>
											<div class="flex items-center gap-2">
												<span class="font-mono text-xs font-semibold">{mb.email}</span>
												<Badge tone="ok">{mb.quotaGb} GB</Badge>
												{#if mb.mailCryptEnabled}
													<Badge tone="neutral">EC P-256 Encrypted</Badge>
												{/if}
											</div>
											<p class="mt-0.5 font-mono text-[11px]" style="color: var(--text-muted);">
												IMAP 993 (TLS) / 143 (STARTTLS) · SMTP 465 / 587
											</p>
										</div>
										<div class="flex items-center gap-1.5">
											<button
												type="button"
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
												onclick={() => void handleRotatePortalMailboxPassword(mb)}
											>
												<RefreshCw size={12} />
												Reset Password
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label={`Delete ${mb.email}`}
												onclick={() => void handleDeletePortalMailbox(mb)}
											>
												<Trash2 size={14} />
											</button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					{/if}
				</section>
			{:else if activeTab === 'backups'}
				<!-- Per-Tenant Full Account Backup & 1-Click Restore -->
				<section class="vp-card p-5 space-y-4">
					<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
						<div>
							<h3 class="text-sm font-semibold flex items-center gap-2">
								<Archive size={15} style="color: var(--accent);" />
								Full Account Backups &amp; 1-Click Restore
							</h3>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Creates a SHA-256 verified <code class="font-mono">.tar.gz</code> snapshot of <code class="font-mono">/home/{tenant.username}/sites</code> plus every <code class="font-mono">tn_{tenant.username}_*</code> MariaDB database.
							</p>
						</div>
					</div>

					{#if !livePortalDetected}
						<div class="rounded-xl border p-8 text-center text-xs" style="color: var(--text-muted); border-color: var(--border-subtle);">
							Sign in to the live Customer Portal (<code class="font-mono">:2083</code>) to create and restore verified account backups.
						</div>
					{:else}
						<form
							class="flex flex-col gap-2 sm:flex-row"
							onsubmit={handleCreatePortalBackup}
						>
							<input
								type="text"
								placeholder="Snapshot note (e.g. Before WordPress plugin update)"
								aria-label="Backup note"
								class="vp-input flex-1 text-xs"
								bind:value={backupNote}
							/>
							<button type="submit" class="vp-btn vp-btn-primary text-xs shrink-0" disabled={creatingBackup}>
								<Archive size={13} />
								{creatingBackup ? 'Snapshotting…' : 'Create Full Backup'}
							</button>
						</form>

						{#if liveBackups.length === 0}
							<div class="rounded-xl border p-10 text-center space-y-2" style="border-color: var(--border-subtle);">
								<Archive size={26} class="mx-auto" style="color: var(--accent);" />
								<p class="text-sm font-semibold">No backups created yet</p>
								<p class="text-xs" style="color: var(--text-muted);">
									Create your first full snapshot above — stored outside your public webroot with <code class="font-mono">0600</code> permissions.
								</p>
							</div>
						{:else}
							<div class="space-y-2">
								{#each liveBackups as bkp (bkp.id)}
									<div
										class="flex flex-col justify-between gap-3 rounded-xl border px-4 py-3 sm:flex-row sm:items-center"
										style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
									>
										<div class="min-w-0 space-y-1">
											<div class="flex flex-wrap items-center gap-2">
												<span class="font-mono text-xs font-semibold truncate">{bkp.filename}</span>
												<Badge tone="ok">{bkp.sizeMb} MB</Badge>
												<Badge tone="neutral">{bkp.domains.length} domain(s) · {bkp.databases.length} DB(s)</Badge>
											</div>
											<p class="text-[11px]" style="color: var(--text-secondary);">
												{bkp.note} · {bkp.createdAt}
											</p>
											<p class="font-mono text-[10px]" style="color: var(--text-muted);">
												SHA-256: {bkp.sha256.slice(0, 24)}…
											</p>
										</div>
										<div class="flex flex-wrap items-center gap-1.5 shrink-0">
											<a
												href={`${livePortalBase}/api/portal/v1/backups/${encodeURIComponent(bkp.id)}/download`}
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
											>
												<Download size={12} />
												Download
											</a>
											<button
												type="button"
												class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
												disabled={restoringBackupId === bkp.id}
												onclick={() => void handleRestorePortalBackup(bkp)}
											>
												<RotateCcw size={12} />
												{restoringBackupId === bkp.id ? 'Restoring…' : 'Restore'}
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label={`Delete ${bkp.filename}`}
												onclick={() => void handleDeletePortalBackup(bkp)}
											>
												<Trash2 size={14} />
											</button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					{/if}
				</section>

				<!-- 1-Click Staging Clone & Push-to-Live -->
				<section class="vp-card p-5 space-y-4">
					<div class="flex flex-col justify-between gap-2 sm:flex-row sm:items-center">
						<div>
							<h3 class="text-sm font-semibold flex items-center gap-2">
								<GitBranch size={15} style="color: var(--accent);" />
								1-Click Staging Environments &amp; Push-to-Live
							</h3>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Clone any production domain to an isolated <code class="font-mono">staging.&lt;domain&gt;</code> copy (with cloned MariaDB DB), then promote to live with an automatic pre-push backup.
							</p>
						</div>
						<Badge tone={pkg.features.wpStaging ? 'ok' : 'warn'}>
							{pkg.features.wpStaging ? 'Included in Plan' : 'Upgrade Required'}
						</Badge>
					</div>

					{#if livePortalDetected}
						<div class="space-y-2">
							{#each [tenant.primaryDomain, ...tenant.addonDomains] as dom (dom)}
								<div
									class="flex flex-col justify-between gap-2 rounded-xl border px-4 py-3 sm:flex-row sm:items-center"
									style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
								>
									<div class="flex flex-wrap items-center gap-2">
										<a
											href={`https://${dom}`}
											target="_blank"
											rel="noreferrer"
											class="font-mono text-xs font-semibold inline-flex items-center gap-1 hover:underline"
										>
											{dom}
											<ExternalLink size={11} style="color: var(--text-muted);" />
										</a>
										<Badge tone={dom.startsWith('staging.') ? 'warn' : 'ok'}>
											{dom.startsWith('staging.') ? 'Staging Copy' : 'Production'}
										</Badge>
									</div>
									<div class="flex items-center gap-1.5">
										{#if dom.startsWith('staging.')}
											<button
												type="button"
												class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
												disabled={stagingBusyDomain !== null}
												onclick={() => void handlePushStaging(dom)}
											>
												<ArrowUpRight size={12} />
												{stagingBusyDomain === dom ? 'Promoting…' : 'Push Staging -> Live'}
											</button>
										{:else if pkg.features.wpStaging}
											<button
												type="button"
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
												disabled={stagingBusyDomain !== null}
												onclick={() => void handleCloneStaging(dom)}
											>
												<GitBranch size={12} />
												{stagingBusyDomain === dom ? 'Cloning…' : 'Clone to Staging'}
											</button>
										{:else}
											<span class="inline-flex items-center gap-1 text-[11px]" style="color: var(--text-muted);">
												<Lock size={11} /> Upgrade plan for staging
											</span>
										{/if}
									</div>
								</div>
							{/each}
						</div>
					{/if}
				</section>
			{:else}
				{#if livePortalDetected}
					<!-- Real Sandboxed Customer File Manager -->
					<section class="vp-card p-5 space-y-4">
						<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
							<div>
								<h3 class="text-sm font-semibold flex items-center gap-2">
									<FolderOpen size={15} style="color: var(--accent);" />
									Sandboxed File Manager
								</h3>
								<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
									Strictly jailed to <code class="font-mono">/home/{tenant.username}/sites</code> (Linux UID <code class="font-mono">{tenant.username}</code>, <code class="font-mono">0750</code>) — changes go live immediately on HTTPS.
								</p>
							</div>
							<div class="flex flex-wrap items-center gap-2">
								<select
									aria-label="Select domain folder"
									class="vp-input font-mono text-xs"
									value={fileDomain || tenant.primaryDomain}
									onchange={(e) => {
										editingFilePath = null;
										void loadPortalFiles((e.currentTarget as HTMLSelectElement).value, '');
									}}
								>
									<option value={tenant.primaryDomain}>{tenant.primaryDomain}</option>
									{#each tenant.addonDomains as d (d)}
										<option value={d}>{d}</option>
									{/each}
								</select>
								<form class="flex items-center gap-1.5" onsubmit={createNewPortalFile}>
									<input
										type="text"
										placeholder="newfile.html"
										aria-label="New file name"
										class="vp-input w-28 font-mono text-xs"
										bind:value={newFileName}
									/>
									<button type="submit" class="vp-btn vp-btn-secondary text-xs">
										<Plus size={12} />
										File
									</button>
								</form>
								<form class="flex items-center gap-1.5" onsubmit={createNewPortalFolder}>
									<input
										type="text"
										placeholder="assets"
										aria-label="New folder name"
										class="vp-input w-24 font-mono text-xs"
										bind:value={newFolderName}
									/>
									<button type="submit" class="vp-btn vp-btn-secondary text-xs">
										<FolderPlus size={12} />
										Folder
									</button>
								</form>
								<label class="vp-btn vp-btn-primary text-xs cursor-pointer">
									<Upload size={12} />
									{uploadingFile ? 'Uploading…' : 'Upload'}
									<input
										type="file"
										class="sr-only"
										disabled={uploadingFile}
										onchange={handlePortalFileUpload}
									/>
								</label>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									aria-label="Refresh files"
									disabled={loadingFiles}
									onclick={() => void loadPortalFiles(fileDomain || tenant.primaryDomain, filePath)}
								>
									<RefreshCw size={13} class={loadingFiles ? 'animate-spin' : ''} />
								</button>
							</div>
						</div>

						{#if filePath}
							<div class="flex items-center gap-2 font-mono text-xs">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2 py-1 text-[11px]"
									onclick={() => {
										const parent = filePath.split('/').slice(0, -1).join('/');
										void loadPortalFiles(fileDomain, parent);
									}}
								>
									← Up
								</button>
								<span style="color: var(--text-secondary);">/{fileDomain}/{filePath}</span>
							</div>
						{/if}

						{#if loadingFiles}
							<p class="py-4 text-center text-xs" style="color: var(--text-muted);">Loading files…</p>
						{:else if fileEntries.length === 0}
							<p class="py-6 text-center text-xs" style="color: var(--text-muted);">
								This directory is empty. Create a file above to get started.
							</p>
						{:else}
							<div class="divide-y rounded-xl border" style="border-color: var(--border-subtle);">
								{#each fileEntries as entry (entry.path)}
									<div class="flex items-center justify-between gap-3 px-3.5 py-2 text-xs">
										<button
											type="button"
											class="flex min-w-0 flex-1 items-center gap-2 text-left font-mono hover:underline"
											onclick={() => void openPortalFile(entry)}
										>
											<span
												class="inline-flex min-w-0 items-center gap-1.5"
												style="color: {entry.isDir ? 'var(--accent)' : 'var(--text-primary)'};"
											>
												{#if entry.isDir}
													<Folder size={14} class="shrink-0" />
												{:else}
													<FileText size={14} class="shrink-0" style="color: var(--text-muted);" />
												{/if}
												<span class="truncate">{entry.name}</span>
											</span>
											{#if !entry.isDir}
												<span class="text-[10px]" style="color: var(--text-muted);">
													({entry.sizeBytes} B)
												</span>
											{/if}
										</button>
										<div class="flex items-center gap-1 shrink-0">
											{#if !entry.isDir && isExtractableArchive(entry.name)}
												<button
													type="button"
													class="vp-btn vp-btn-secondary px-2 py-1 text-[11px]"
													disabled={extractingPath !== null}
													onclick={() => void handleExtractPortalArchive(entry)}
												>
													<Archive size={12} />
													{extractingPath === entry.path ? 'Extracting…' : 'Extract'}
												</button>
											{/if}
											{#if !entry.isDir && livePortalBase}
												<a
													href={`${livePortalBase}/api/portal/v1/files/download?domain=${encodeURIComponent(fileDomain)}&path=${encodeURIComponent(entry.path)}`}
													class="vp-btn vp-btn-ghost p-1"
													title={`Download ${entry.name}`}
													aria-label={`Download ${entry.name}`}
												>
													<Download size={13} />
												</a>
											{/if}
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1"
												title={`Rename ${entry.name}`}
												aria-label={`Rename ${entry.name}`}
												onclick={() => openRenamePortalModal(entry)}
											>
												<Pencil size={13} />
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1"
												style="color: var(--danger);"
												aria-label={`Delete ${entry.name}`}
												onclick={() => void removePortalFile(entry)}
											>
												<Trash2 size={13} />
											</button>
										</div>
									</div>
								{/each}
							</div>
						{/if}

						{#if editingFilePath}
							<div class="space-y-2 rounded-xl border p-3.5" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
								<div class="flex items-center justify-between gap-2">
									<span class="font-mono text-xs font-semibold">Editing: {fileDomain}/{editingFilePath}</span>
									<div class="flex items-center gap-1.5">
										<button
											type="button"
											class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
											onclick={() => (editingFilePath = null)}
										>
											Close
										</button>
										<button
											type="button"
											class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
											disabled={savingFile}
											onclick={() => void savePortalFile()}
										>
											{savingFile ? 'Saving…' : 'Save Live'}
										</button>
									</div>
								</div>
								<textarea
									rows="8"
									class="vp-input w-full font-mono text-xs"
									bind:value={editingFileContent}
								></textarea>
							</div>
						{/if}
					</section>

					<!-- Real OpenSSH SFTP Chroot Jail & Authorized SSH Keys -->
					<section class="vp-card p-5 space-y-4">
						<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
							<div>
								<h3 class="text-sm font-semibold flex items-center gap-2">
									<Terminal size={15} style="color: var(--accent);" />
									SFTP Chroot Jail &amp; SSH Public Keys
								</h3>
								<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
									Key-only OpenSSH <code class="font-mono">internal-sftp</code> locked inside <code class="font-mono">/home/{tenant.username}</code> (<code class="font-mono">0750 root:{tenant.username}</code>).
								</p>
							</div>
							<div class="flex items-center gap-2">
								<Badge tone={liveSftp?.enabled ? 'ok' : 'neutral'} dot={liveSftp?.enabled}>
									{liveSftp?.enabled ? 'SFTP Chroot Active' : 'SFTP Disabled'}
								</Badge>
								{#if pkg.features.sshAccess}
									<button
										type="button"
										class="vp-btn {liveSftp?.enabled ? 'vp-btn-secondary' : 'vp-btn-primary'} text-xs"
										disabled={togglingSftp}
										onclick={() => void handleToggleSftp(!(liveSftp?.enabled ?? false))}
									>
										{liveSftp?.enabled ? 'Disable SFTP' : 'Enable SFTP Chroot'}
									</button>
								{:else}
									<Badge tone="warn">Upgrade Plan for SFTP</Badge>
								{/if}
							</div>
						</div>

						{#if liveSftp?.enabled}
							<div
								class="flex flex-col justify-between gap-2 rounded-xl border px-3.5 py-2.5 text-xs sm:flex-row sm:items-center"
								style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
							>
								<span class="font-mono text-[11px]">
									sftp://{liveSftp.username}@{liveSftp.host}:{liveSftp.port}/sites
								</span>
								<button type="button" class="vp-btn vp-btn-secondary px-2.5 py-1 text-[11px]" onclick={() => void copySftp()}>
									<Copy size={12} />
									Copy SFTP URI
								</button>
							</div>
						{/if}

						<form class="space-y-2.5" onsubmit={handleAddSshKey}>
							<div class="grid gap-2 sm:grid-cols-4">
								<input
									type="text"
									placeholder="Key label (e.g. macbook-pro)"
									aria-label="SSH key label"
									class="vp-input text-xs"
									bind:value={newSshLabel}
								/>
								<input
									type="text"
									required
									placeholder="ssh-ed25519 AAAA... user@host"
									aria-label="SSH public key"
									class="vp-input font-mono text-xs sm:col-span-2"
									bind:value={newSshKey}
								/>
								<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={addingSshKey}>
									<Plus size={13} />
									{addingSshKey ? 'Adding…' : 'Authorize Key'}
								</button>
							</div>
						</form>

						{#if !liveSftp || liveSftp.keys.length === 0}
							<p class="py-3 text-center text-xs" style="color: var(--text-muted);">
								No SSH public keys authorized yet. Paste an <code class="font-mono">ssh-ed25519</code> or <code class="font-mono">ssh-rsa</code> key above.
							</p>
						{:else}
							<div class="space-y-2">
								{#each liveSftp.keys as k (k.id)}
									<div
										class="flex items-center justify-between gap-2 rounded-xl border px-3.5 py-2.5 text-xs"
										style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
									>
										<div class="min-w-0">
											<div class="flex items-center gap-2">
												<span class="font-mono font-semibold">{k.comment}</span>
												<Badge tone="neutral">{k.keyType}</Badge>
											</div>
											<p class="truncate font-mono text-[11px]" style="color: var(--text-muted);">
												{k.fingerprint}
											</p>
										</div>
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1.5 shrink-0"
											style="color: var(--danger);"
											aria-label={`Revoke ${k.comment}`}
											onclick={() => void handleDeleteSshKey(k.id, k.comment)}
										>
											<Trash2 size={13} />
										</button>
									</div>
								{/each}
							</div>
						{/if}
					</section>
				{/if}

				<section class="vp-card p-5 space-y-4">
					<h3 class="text-sm font-semibold">Included Plan Features ({pkg.name})</h3>
					<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 text-xs">
						{#each [
							{ label: 'SSH & SFTP Chroot Access', ok: pkg.features.sshAccess },
							{ label: 'WordPress 1-Click Staging', ok: pkg.features.wpStaging },
							{ label: 'GitHub / GitLab Auto-Deploy', ok: pkg.features.gitWebhooks },
							{ label: 'Redis Object Cache', ok: pkg.features.redisCache },
							{ label: 'Scheduled Cron Jobs', ok: pkg.features.cronJobs },
							{ label: 'Webmail SSO (SnappyMail)', ok: pkg.features.webmailSso }
						] as feat (feat.label)}
							<div
								class="flex items-center justify-between rounded-xl border p-3.5"
								style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
							>
								<span class="font-medium">{feat.label}</span>
								{#if feat.ok}
									<CheckCircle2 size={15} style="color: var(--ok);" />
								{:else}
									<XCircle size={15} style="color: var(--text-muted);" />
								{/if}
							</div>
						{/each}
					</div>
				</section>

				<section class="vp-card p-5 space-y-4">
					<div class="flex items-center justify-between gap-2">
						<div>
							<h3 class="text-sm font-semibold flex items-center gap-2">
								<KeyRound size={15} style="color: var(--accent);" />
								Account Security &amp; Password
							</h3>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Rotate your Customer Hosting Portal password (stored as Argon2id hash in isolated SQLite).
							</p>
						</div>
						{#if livePortalDetected}
							<Badge tone="ok" dot>Live SQLite Auth</Badge>
						{/if}
					</div>
					<form class="grid gap-3 sm:grid-cols-3 items-end" onsubmit={handleChangePortalPassword}>
						{#if !isImpersonating}
							<label class="block space-y-1 text-xs font-medium">
								<span>Current Password</span>
								<input
									type="password"
									autocomplete="current-password"
									required
									class="vp-input w-full"
									bind:value={currentPw}
								/>
							</label>
						{/if}
						<label class="block space-y-1 text-xs font-medium">
							<span>New Password (min 8 chars)</span>
							<input
								type="password"
								autocomplete="new-password"
								minlength="8"
								required
								class="vp-input w-full"
								bind:value={nextPw}
							/>
						</label>
						<button type="submit" disabled={savingPw} class="vp-btn vp-btn-primary text-xs">
							<Lock size={13} />
							{savingPw ? 'Updating…' : 'Update Portal Password'}
						</button>
					</form>
				</section>
			{/if}
		{/if}
	</main>
</div>

<Modal
	open={renameEntry !== null}
	title={renameEntry ? `Rename ${renameEntry.isDir ? 'Folder' : 'File'}` : 'Rename'}
	subtitle={renameEntry ? `${fileDomain}/${renameEntry.path}` : undefined}
	onclose={() => (renameEntry = null)}
>
	<form id="portal-rename-form" class="space-y-3" onsubmit={submitRenamePortalFile}>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>New Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				class="vp-input w-full font-mono text-xs"
				bind:value={renameNextName}
			/>
		</label>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (renameEntry = null)}>
			Cancel
		</button>
		<button type="submit" form="portal-rename-form" class="vp-btn vp-btn-primary" disabled={renamingFile}>
			<Pencil size={13} />
			{renamingFile ? 'Renaming…' : 'Rename'}
		</button>
	{/snippet}
</Modal>

<Modal
	open={logoutConfirmOpen}
	title="Confirm Sign Out"
	subtitle={tenant ? `Hosting account: ${tenant.username} (${tenant.primaryDomain})` : undefined}
	onclose={() => (logoutConfirmOpen = false)}
>
	<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
		Are you sure you want to sign out of your Customer Hosting Portal session?
	</p>
	{#snippet footer()}
		<button
			type="button"
			class="vp-btn vp-btn-secondary"
			onclick={() => (logoutConfirmOpen = false)}
		>
			Cancel
		</button>
		<button type="button" class="vp-btn vp-btn-danger" onclick={() => void confirmPortalLogout()}>
			<LogOut size={14} />
			Sign Out
		</button>
	{/snippet}
</Modal>
