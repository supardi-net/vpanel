<script lang="ts">
	import { untrack } from 'svelte';
	import {
		bulkCompressLiveFiles,
		bulkDeleteLiveFiles,
		chmodLive,
		compressLiveFile,
		copyLiveFile,
		deleteLiveFile,
		extractLiveArchive,
		fetchLiveDiskUsage,
		fetchLiveFiles,
		liveFileDownloadUrl,
		mkdirLive,
		readLiveFile,
		renameLiveFile,
		searchLiveFiles,
		uploadLiveFileBase64,
		writeLiveFile,
		type LiveDiskUsageResponse
	} from '#lib/api/client';
	import type { FileEntry, FtpAccount } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		Archive,
		ArrowUp,
		ChevronRight,
		Copy,
		CopyPlus,
		Download,
		FileCode2,
		FilePlus2,
		Folder,
		FolderInput,
		FolderOutput,
		FolderPlus,
		HardDrive,
		Lock,
		Pencil,
		Plus,
		RefreshCw,
		Save,
		Search,
		Shield,
		ShieldCheck,
		Trash2,
		Unlock,
		Upload,
		X
	} from '@lucide/svelte';

	let activeSection = $state<'explorer' | 'disk-usage' | 'sftp'>('explorer');
	let currentPath = $state('/etc/vpanel');
	let liveRoot = $state<string | null>(null);
	let liveEntries = $state<FileEntry[]>([]);
	let liveLoading = $state(false);
	let searchQuery = $state('');
	let deepSearchActive = $state(false);
	let deepSearchLoading = $state(false);
	let deepSearchResults = $state<FileEntry[] | null>(null);
	let uploading = $state(false);
	let busyPath = $state<string | null>(null);
	let diskUsagePath = $state('');
	let diskUsageLoading = $state(false);
	let diskUsageData = $state<LiveDiskUsageResponse | null>(null);

	// Multi-select & Rename / Move / Copy state
	let selectedPaths = $state<string[]>([]);
	let bulkBusy = $state(false);
	let pathOpMode = $state<'rename' | 'move' | 'copy' | 'bulk-compress' | null>(null);
	let pathOpEntry = $state<FileEntry | null>(null);
	let pathOpTarget = $state('');
	let editingFile = $state<FileEntry | null>(null);
	let editorBuffer = $state('');
	let chmodEntry = $state<FileEntry | null>(null);
	let chmodPerm = $state('-rw-r--r--');
	let chmodOwner = $state('root:root');
	let uploadInputEl = $state<HTMLInputElement | null>(null);

	function toOctalMode(modeStr: string): string {
		const trimmed = modeStr.trim();
		if (/^0?[0-7]{3,4}$/.test(trimmed)) return trimmed.padStart(4, '0');
		const s = trimmed.length === 10 ? trimmed.slice(1) : trimmed;
		if (s.length === 9) {
			const tri = (chunk: string) =>
				(chunk[0] === 'r' ? 4 : 0) + (chunk[1] === 'w' ? 2 : 0) + (chunk[2] === 'x' ? 1 : 0);
			return `0${tri(s.slice(0, 3))}${tri(s.slice(3, 6))}${tri(s.slice(6, 9))}`;
		}
		return '0644';
	}

	let liveLoadSeq = 0;
	let lastLoadedLiveKey: string | null = null;

	async function loadLiveDir(targetPath = '') {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		const reqSeq = ++liveLoadSeq;
		const apiBase = panelStore.liveApiBase;
		const nodeId = untrack(() => panelStore.liveNodeId());
		liveLoading = true;
		const res = await fetchLiveFiles(apiBase, targetPath, nodeId);
		if (reqSeq !== liveLoadSeq) return;
		liveLoading = false;
		if (res) {
			liveRoot = res.root;
			currentPath = res.path;
			liveEntries = res.entries;
			selectedPaths = [];
		}
	}

	$effect(() => {
		const isLive = panelStore.backendMode === 'live' && panelStore.liveApiBase !== null;
		const apiBase = panelStore.liveApiBase;
		const activeSrv = panelStore.activeServerId;
		if (isLive && apiBase !== null && activeSrv) {
			const nextKey = `${apiBase}::${activeSrv}`;
			if (nextKey !== lastLoadedLiveKey) {
				lastLoadedLiveKey = nextKey;
				untrack(() => {
					void loadLiveDir('');
				});
			}
		} else {
			lastLoadedLiveKey = null;
		}
	});

	let addFtpOpen = $state(false);
	let ftpUser = $state('');
	let ftpProtocol = $state<FtpAccount['protocol']>('sftp-chroot');
	let ftpRoot = $state('/srv/vpanel-sandbox/sites');
	let ftpAccess = $state<FtpAccount['access']>('read-write');
	let ftpQuotaGb = $state(5);
	let ftpPassword = $state('');
	let createdSftpSecret = $state<{
		username: string;
		password: string;
		rootDirectory: string;
		protocol: FtpAccount['protocol'];
	} | null>(null);

	async function handleCreateFtp(e: SubmitEvent) {
		e.preventDefault();
		if (!ftpUser.trim() || !ftpRoot.trim()) return;
		const res = await panelStore.addFtpAccount({
			username: ftpUser,
			protocol: ftpProtocol,
			rootDirectory: ftpRoot,
			access: ftpAccess,
			quotaGb: ftpQuotaGb,
			password: ftpPassword
		});
		if (!res) return;
		if (res.generatedPassword) {
			createdSftpSecret = {
				username: res.account.username,
				password: res.generatedPassword,
				rootDirectory: res.account.rootDirectory,
				protocol: res.account.protocol
			};
		}
		ftpUser = '';
		ftpPassword = '';
		addFtpOpen = false;
	}

	async function copyText(text: string, label: string) {
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			// ignore in headless
		}
		toastStore.push(`${label} copied`, { tone: 'ok' });
	}

	async function copyFtpInfo(acc: FtpAccount) {
		const proto = acc.protocol === 'sftp-chroot' ? 'sftp' : 'ftpes';
		const str = `${proto}://${acc.username}@${panelStore.system.ipv4}:${acc.port} (root: ${acc.rootDirectory})`;
		try {
			await navigator.clipboard.writeText(str);
		} catch {
			// ignore in headless
		}
		toastStore.push('Connection details copied', { description: str, tone: 'ok' });
	}

	let createModalType = $state<'file' | 'dir' | null>(null);
	let newName = $state('');

	const chmodPresets = [
		{ label: '0644 · Standard Config File', perm: '-rw-r--r--' },
		{ label: '0600 · Private Key / Secret', perm: '-rw-------' },
		{ label: '0640 · Group Readable Log', perm: '-rw-r-----' },
		{ label: '0755 · Executable / Public Dir', perm: '-rwxr-xr-x' },
		{ label: '0750 · Private Dir', perm: 'drwxr-x---' }
	];

	function openChmod(entry: FileEntry) {
		chmodEntry = entry;
		chmodPerm = entry.permissions;
		chmodOwner = entry.owner;
	}

	async function saveChmod(e: SubmitEvent) {
		e.preventDefault();
		if (!chmodEntry) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const octal = toOctalMode(chmodPerm);
			const res = await chmodLive(
				panelStore.liveApiBase,
				chmodEntry.path,
				octal,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('chmod failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push(`Applied chmod ${octal}`, { description: chmodEntry.path, tone: 'ok' });
			chmodEntry = null;
			await loadLiveDir(currentPath);
			return;
		}
		panelStore.updateFilePermissions(chmodEntry.path, chmodPerm, chmodOwner);
		chmodEntry = null;
	}

	function isArchiveName(name: string): boolean {
		const lower = name.toLowerCase();
		return lower.endsWith('.tar.gz') || lower.endsWith('.tgz') || lower.endsWith('.zip');
	}

	function arrayBufferToBase64(buffer: ArrayBuffer): string {
		const bytes = new Uint8Array(buffer);
		const chunkSize = 0x8000;
		let binary = '';
		for (let i = 0; i < bytes.length; i += chunkSize) {
			binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
		}
		return btoa(binary);
	}

	async function downloadEntry(entry: FileEntry) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			try {
				const url = liveFileDownloadUrl(panelStore.liveApiBase, entry.path, panelStore.liveNodeId());
				const a = document.createElement('a');
				a.href = url;
				a.download = entry.name;
				document.body.appendChild(a);
				a.click();
				a.remove();
			} catch {
				// headless fallback
			}
			return;
		}
		const content = entry.content ?? '';
		try {
			const blob = new Blob([content], { type: 'text/plain' });
			const url = URL.createObjectURL(blob);
			const a = document.createElement('a');
			a.href = url;
			a.download = entry.name;
			a.click();
			URL.revokeObjectURL(url);
		} catch {
			// headless fallback
		}
	}

	async function handleFileUpload(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			if (file.size > 25 * 1024 * 1024) {
				toastStore.push('File too large', {
					description: 'Maximum web upload size is 25 MiB. Use SFTP for larger files.',
					tone: 'danger'
				});
				input.value = '';
				return;
			}
			uploading = true;
			const buf = await file.arrayBuffer();
			const b64 = arrayBufferToBase64(buf);
			const fullPath = `${currentPath.replace(/\/$/, '')}/${file.name}`;
			const res = await uploadLiveFileBase64(
				panelStore.liveApiBase,
				fullPath,
				b64,
				panelStore.liveNodeId()
			);
			uploading = false;
			if (!res.ok) {
				toastStore.push('Upload failed', { description: res.message, tone: 'danger' });
			} else {
				toastStore.push(`Uploaded ${file.name}`, {
					description: `${formatSize(res.entry.sizeBytes, 'file')} · ${fullPath}`,
					tone: 'ok'
				});
				await loadLiveDir(currentPath);
			}
			input.value = '';
			return;
		}
		const text = await file.text();
		panelStore.createFileOrDir(currentPath, file.name, 'file', text);
		input.value = '';
	}

	async function handleCompressEntry(entry: FileEntry) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			busyPath = entry.path;
			const res = await compressLiveFile(
				panelStore.liveApiBase,
				entry.path,
				panelStore.liveNodeId()
			);
			busyPath = null;
			if (!res.ok) {
				toastStore.push('Compress failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push(`Created ${res.entry.name}`, {
				description: formatSize(res.entry.sizeBytes, 'file'),
				tone: 'ok'
			});
			await loadLiveDir(currentPath);
			return;
		}
		panelStore.createFileOrDir(currentPath, `${entry.name}.tar.gz`, 'file', '[compressed archive]');
	}

	async function handleExtractEntry(entry: FileEntry) {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			busyPath = entry.path;
			const res = await extractLiveArchive(
				panelStore.liveApiBase,
				entry.path,
				panelStore.liveNodeId()
			);
			busyPath = null;
			if (!res.ok) {
				toastStore.push('Extract failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push('Archive extracted', { description: res.message, tone: 'ok' });
			await loadLiveDir(currentPath);
			return;
		}
		toastStore.push(`Extracted ${entry.name}`, { description: currentPath, tone: 'ok' });
	}

	async function runDeepSearch(e?: SubmitEvent) {
		e?.preventDefault();
		const q = searchQuery.trim();
		if (!q) {
			deepSearchActive = false;
			deepSearchResults = null;
			return;
		}
		deepSearchActive = true;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			deepSearchLoading = true;
			const found = await searchLiveFiles(
				panelStore.liveApiBase,
				currentPath,
				q,
				panelStore.liveNodeId()
			);
			deepSearchLoading = false;
			deepSearchResults = found ?? [];
			return;
		}
		const lower = q.toLowerCase();
		deepSearchResults = panelStore.files.filter(
			(f) => f.path.startsWith(currentPath) && f.name.toLowerCase().includes(lower)
		);
	}

	function clearDeepSearch() {
		deepSearchActive = false;
		deepSearchResults = null;
	}

	async function loadDiskUsage(targetPath = '') {
		const path = targetPath || currentPath;
		diskUsagePath = path;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			diskUsageLoading = true;
			const res = await fetchLiveDiskUsage(panelStore.liveApiBase, path, panelStore.liveNodeId());
			diskUsageLoading = false;
			if (res) {
				diskUsageData = res;
				diskUsagePath = res.path;
			}
			return;
		}
		const prefix = path.replace(/\/+$/, '');
		const direct = panelStore.files.filter((f) => f.parent === (prefix || '/'));
		let totalBytes = 0;
		const rows = direct.map((f) => {
			const bytes =
				f.type === 'dir'
					? panelStore.files
							.filter((c) => c.path.startsWith(`${f.path}/`))
							.reduce((acc, c) => acc + (c.type === 'file' ? c.sizeBytes : 4096), 4096)
					: f.sizeBytes;
			totalBytes += bytes;
			return { entry: f, bytes };
		});
		rows.sort((a, b) => b.bytes - a.bytes);
		diskUsageData = {
			ok: true,
			path,
			totalBytes,
			totalMb: Math.round((totalBytes / (1024 * 1024)) * 100) / 100,
			entries: rows.map(({ entry, bytes }) => ({
				name: entry.name,
				path: entry.path,
				entryType: entry.type,
				sizeBytes: bytes,
				sizeMb: Math.round((bytes / (1024 * 1024)) * 100) / 100,
				percent: totalBytes > 0 ? Math.round((bytes / totalBytes) * 1000) / 10 : 0,
				itemsCount: entry.type === 'dir' ? 1 : 1
			}))
		};
	}

	function goDiskUsageUp() {
		if (!diskUsagePath || diskUsagePath === '/' || (liveRoot && diskUsagePath === liveRoot)) return;
		const parts = diskUsagePath.split('/').filter(Boolean);
		parts.pop();
		const next = parts.length ? `/${parts.join('/')}` : '/';
		void loadDiskUsage(next);
	}

	const breadcrumbs = $derived.by(() => {
		if (panelStore.backendMode === 'live' && liveRoot && liveRoot !== '/') {
			const normalizedRoot = liveRoot.replace(/\/+$/, '');
			const crumbs: Array<{ label: string; path: string }> = [
				{ label: normalizedRoot, path: normalizedRoot }
			];
			const rel = currentPath.startsWith(normalizedRoot)
				? currentPath.slice(normalizedRoot.length)
				: '';
			const parts = rel.split('/').filter(Boolean);
			let acc = normalizedRoot;
			for (const part of parts) {
				acc += `/${part}`;
				crumbs.push({ label: part, path: acc });
			}
			return crumbs;
		}
		const parts = currentPath.split('/').filter(Boolean);
		const crumbs: Array<{ label: string; path: string }> = [{ label: '/', path: '/' }];
		let acc = '';
		for (const part of parts) {
			acc += `/${part}`;
			crumbs.push({ label: part, path: acc });
		}
		return crumbs;
	});

	const entries = $derived.by(() => {
		if (deepSearchActive && deepSearchResults !== null) {
			return [...deepSearchResults].sort((a, b) => {
				if (a.type !== b.type) return a.type === 'dir' ? -1 : 1;
				return a.path.localeCompare(b.path);
			});
		}
		const q = searchQuery.trim().toLowerCase();
		const source =
			panelStore.backendMode === 'live'
				? liveEntries
				: panelStore.files.filter((f) => f.parent === currentPath);
		return source
			.filter((f) => (!q ? true : f.name.toLowerCase().includes(q)))
			.sort((a, b) => {
				if (a.type !== b.type) return a.type === 'dir' ? -1 : 1;
				return a.name.localeCompare(b.name);
			});
	});

	function formatSize(bytes: number, type: 'file' | 'dir'): string {
		if (type === 'dir' && bytes === 0) return '4.0 KB';
		if (bytes < 1024) return `${bytes} B`;
		if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
		if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
		return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
	}

	function goUp() {
		if (currentPath === '/' || (liveRoot && currentPath === liveRoot)) return;
		const parts = currentPath.split('/').filter(Boolean);
		parts.pop();
		const next = parts.length ? `/${parts.join('/')}` : '/';
		if (panelStore.backendMode === 'live') {
			void loadLiveDir(next);
		} else {
			currentPath = next;
		}
	}

	async function openEntry(entry: FileEntry) {
		if (entry.type === 'dir') {
			if (panelStore.backendMode === 'live') {
				await loadLiveDir(entry.path);
			} else {
				currentPath = entry.path;
			}
			return;
		}
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await readLiveFile(panelStore.liveApiBase, entry.path, panelStore.liveNodeId());
			if (!res.ok) {
				toastStore.push('Cannot open file', { description: res.message, tone: 'warn' });
				return;
			}
			editingFile = res.entry;
			editorBuffer = res.entry.content ?? '';
			return;
		}
		editingFile = entry;
		editorBuffer = entry.content ?? '';
	}

	async function handleCreate(e: SubmitEvent) {
		e.preventDefault();
		if (!createModalType || !newName.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const fullPath = `${currentPath.replace(/\/$/, '')}/${newName.trim()}`;
			const res =
				createModalType === 'dir'
					? await mkdirLive(panelStore.liveApiBase, fullPath, panelStore.liveNodeId())
					: await writeLiveFile(panelStore.liveApiBase, fullPath, '', panelStore.liveNodeId());
			if (!res.ok) {
				toastStore.push('Create failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push(
				createModalType === 'dir' ? 'Folder created' : 'File created',
				{ description: fullPath, tone: 'ok' }
			);
			newName = '';
			createModalType = null;
			await loadLiveDir(currentPath);
			return;
		}
		panelStore.createFileOrDir(currentPath, newName, createModalType);
		newName = '';
		createModalType = null;
	}

	async function handleSaveEditor() {
		if (!editingFile) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await writeLiveFile(
				panelStore.liveApiBase,
				editingFile.path,
				editorBuffer,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Save failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push('Saved to disk', { description: editingFile.path, tone: 'ok' });
			editingFile = null;
			await loadLiveDir(currentPath);
			return;
		}
		panelStore.saveFileContent(editingFile.path, editorBuffer);
		editingFile = null;
	}

	function isSelected(path: string): boolean {
		return selectedPaths.includes(path);
	}

	function toggleSelect(path: string) {
		if (selectedPaths.includes(path)) {
			selectedPaths = selectedPaths.filter((p) => p !== path);
		} else {
			selectedPaths = [...selectedPaths, path];
		}
	}

	function toggleSelectAll() {
		if (entries.length > 0 && selectedPaths.length === entries.length) {
			selectedPaths = [];
		} else {
			selectedPaths = entries.map((e) => e.path);
		}
	}

	function openPathOp(mode: 'rename' | 'move' | 'copy', entry: FileEntry) {
		pathOpMode = mode;
		pathOpEntry = entry;
		if (mode === 'rename') {
			pathOpTarget = entry.name;
		} else if (mode === 'copy') {
			const extIdx = entry.name.lastIndexOf('.');
			const copyName =
				entry.type === 'file' && extIdx > 0
					? `${entry.name.slice(0, extIdx)}-copy${entry.name.slice(extIdx)}`
					: `${entry.name}-copy`;
			pathOpTarget = `${currentPath.replace(/\/$/, '')}/${copyName}`;
		} else {
			pathOpTarget = entry.path;
		}
	}

	function openBulkCompress() {
		pathOpMode = 'bulk-compress';
		pathOpEntry = null;
		pathOpTarget = `archive-${new Date().toISOString().slice(0, 10)}`;
	}

	async function handlePathOpSubmit(e: SubmitEvent) {
		e.preventDefault();
		if (!pathOpMode || !pathOpTarget.trim()) return;
		const targetVal = pathOpTarget.trim();

		if (pathOpMode === 'bulk-compress') {
			if (selectedPaths.length === 0) return;
			if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
				bulkBusy = true;
				const res = await bulkCompressLiveFiles(
					panelStore.liveApiBase,
					selectedPaths,
					targetVal,
					panelStore.liveNodeId()
				);
				bulkBusy = false;
				if (!res.ok) {
					toastStore.push('Bulk compress failed', { description: res.message, tone: 'danger' });
					return;
				}
				toastStore.push(`Created ${res.entry.name}`, {
					description: `${selectedPaths.length} items compressed`,
					tone: 'ok'
				});
				selectedPaths = [];
				pathOpMode = null;
				await loadLiveDir(currentPath);
				return;
			}
			const cleanArc = targetVal.endsWith('.tar.gz') ? targetVal : `${targetVal}.tar.gz`;
			panelStore.createFileOrDir(currentPath, cleanArc, 'file', '[bulk compressed archive]');
			selectedPaths = [];
			pathOpMode = null;
			return;
		}

		if (!pathOpEntry) return;
		const destPath =
			pathOpMode === 'rename'
				? `${pathOpEntry.parent.replace(/\/$/, '')}/${targetVal.replace(/^\/+/, '')}`
				: targetVal;

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			busyPath = pathOpEntry.path;
			const res =
				pathOpMode === 'copy'
					? await copyLiveFile(panelStore.liveApiBase, pathOpEntry.path, destPath, panelStore.liveNodeId())
					: await renameLiveFile(panelStore.liveApiBase, pathOpEntry.path, destPath, panelStore.liveNodeId());
			busyPath = null;
			if (!res.ok) {
				toastStore.push('Operation failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push(
				pathOpMode === 'copy' ? 'Copied entry' : pathOpMode === 'rename' ? 'Renamed entry' : 'Moved entry',
				{ description: res.entry.path, tone: 'ok' }
			);
			pathOpMode = null;
			pathOpEntry = null;
			await loadLiveDir(currentPath);
			return;
		}

		// Mock mode fallback
		const baseName = destPath.split('/').filter(Boolean).pop() ?? targetVal;
		const parentDir = destPath.slice(0, destPath.lastIndexOf('/')) || '/';
		panelStore.createFileOrDir(parentDir, baseName, pathOpEntry.type, pathOpEntry.content ?? '');
		if (pathOpMode !== 'copy') {
			panelStore.deleteFile(pathOpEntry.path);
		}
		pathOpMode = null;
		pathOpEntry = null;
	}

	async function handleBulkDelete() {
		if (selectedPaths.length === 0) return;
		const ok = await confirmStore.ask({
			title: `Delete ${selectedPaths.length} Selected Item(s)?`,
			description: 'Permanently removes all selected files and directories from disk.',
			target: `${selectedPaths.length} item(s) in ${currentPath}`,
			consequence: 'This bulk deletion cannot be undone.',
			confirmLabel: 'Hold to Delete Selected',
			mode: 'hold'
		});
		if (!ok) return;

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			bulkBusy = true;
			const res = await bulkDeleteLiveFiles(
				panelStore.liveApiBase,
				selectedPaths,
				panelStore.liveNodeId()
			);
			bulkBusy = false;
			if (!res.ok) {
				toastStore.push('Bulk delete failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push(res.message, { tone: 'info' });
			selectedPaths = [];
			await loadLiveDir(currentPath);
			return;
		}
		for (const p of selectedPaths) {
			panelStore.deleteFile(p);
		}
		selectedPaths = [];
	}

	async function handleDeleteEntry(entry: FileEntry) {
		const isDir = entry.type === 'dir';
		const ok = await confirmStore.ask({
			title: isDir ? 'Delete Directory Permanently?' : 'Delete File Permanently?',
			description: isDir
				? 'This permanently deletes the directory and everything inside it from disk.'
				: 'This permanently deletes the selected file from disk.',
			target: entry.path,
			consequence: isDir
				? 'Recursive directory deletion cannot be undone. Make sure a recent backup exists.'
				: 'Deleted files cannot be recovered from a recycle bin.',
			confirmLabel: isDir ? 'Hold to Delete Folder' : 'Delete File',
			mode: isDir ? 'hold' : 'click'
		});
		if (!ok) return;

		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await deleteLiveFile(
				panelStore.liveApiBase,
				entry.path,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Delete failed', { description: res.message, tone: 'danger' });
				return;
			}
			toastStore.push('Deleted from disk', { description: entry.path, tone: 'info' });
			await loadLiveDir(currentPath);
			return;
		}
		panelStore.deleteFile(entry.path);
	}
</script>

<div class="space-y-5">
	<!-- File Explorer vs SFTP/FTPS Accounts Tabs -->
	<div
		class="inline-flex rounded-xl border p-1 text-xs"
		style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
		role="tablist"
		aria-label="File Manager sections"
	>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'explorer'}
			class="rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'explorer'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => (activeSection = 'explorer')}
		>
			File Explorer
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'disk-usage'}
			class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'disk-usage'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => {
				activeSection = 'disk-usage';
				void loadDiskUsage(diskUsagePath || currentPath);
			}}
		>
			<HardDrive size={13} />
			Disk Usage
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'sftp'}
			class="rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'sftp'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => (activeSection = 'sftp')}
		>
			SFTP / FTPS Accounts ({panelStore.ftpAccounts.length})
		</button>
	</div>

	{#if activeSection === 'explorer'}
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<h2 class="text-lg font-semibold tracking-tight">{t('files.title')}</h2>
				{#if panelStore.backendMode === 'live'}
					<Badge tone="ok" dot>Live SafeFs</Badge>
				{/if}
			</div>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				{#if liveRoot}
					Sandbox root: <span class="font-mono">{liveRoot}</span> · {liveLoading ? 'Loading…' : `${entries.length} entries`}
				{:else}
					{t('files.subtitle')}
				{/if}
			</p>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<input
				bind:this={uploadInputEl}
				type="file"
				class="hidden"
				onchange={(e) => void handleFileUpload(e)}
			/>
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				disabled={uploading}
				onclick={() => uploadInputEl?.click()}
			>
				<Upload size={14} />
				{uploading ? 'Uploading…' : 'Upload'}
			</button>
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => {
					newName = '';
					createModalType = 'dir';
				}}
			>
				<FolderPlus size={14} />
				{t('files.newFolder')}
			</button>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => {
					newName = '';
					createModalType = 'file';
				}}
			>
				<FilePlus2 size={14} />
				{t('files.newFile')}
			</button>
		</div>
	</div>

	<!-- Path Bar -->
	<div class="vp-card flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5">
		<div class="flex flex-wrap items-center gap-1 font-mono text-xs">
			<button
				type="button"
				class="vp-btn vp-btn-ghost p-1.5"
				disabled={currentPath === '/' || (liveRoot !== null && currentPath === liveRoot)}
				aria-label="Up one directory"
				onclick={goUp}
			>
				<ArrowUp size={14} />
			</button>

			{#each breadcrumbs as crumb, idx (crumb.path)}
				{#if idx > 0}
					<ChevronRight size={13} style="color: var(--text-muted);" />
				{/if}
				<button
					type="button"
					class="rounded px-1.5 py-0.5 transition-colors hover:underline"
					style={idx === breadcrumbs.length - 1
						? 'color: var(--text-primary); font-weight: 600;'
						: 'color: var(--text-secondary);'}
					onclick={() => {
						if (panelStore.backendMode === 'live') {
							void loadLiveDir(crumb.path);
						} else {
							currentPath = crumb.path;
						}
					}}
				>
					{crumb.label}
				</button>
			{/each}
		</div>

		<form class="flex flex-wrap items-center gap-2" onsubmit={runDeepSearch}>
			<div class="relative w-44 sm:w-56">
				<Search
					size={13}
					class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					aria-label="Filter or deep search files"
					placeholder="Filter or deep search..."
					class="vp-input w-full py-1 pl-8 text-xs"
					bind:value={searchQuery}
					oninput={() => {
						if (!searchQuery.trim() && deepSearchActive) clearDeepSearch();
					}}
				/>
			</div>
			<button
				type="submit"
				class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
				disabled={!searchQuery.trim() || deepSearchLoading}
				title="Recursively search subfolders"
			>
				<Search size={12} />
				{deepSearchLoading ? 'Searching…' : 'Deep Search'}
			</button>
			{#if deepSearchActive}
				<button
					type="button"
					class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
					onclick={clearDeepSearch}
				>
					<X size={12} />
					Reset
				</button>
			{/if}
			<span class="font-mono text-xs whitespace-nowrap" style="color: var(--text-muted);">
				{t('files.itemsCount', { count: entries.length })}
			</span>
		</form>
	</div>

	<!-- Bulk Selection Action Bar -->
	{#if selectedPaths.length > 0}
		<div
			class="vp-card flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 text-xs"
			style="border-color: var(--accent); background: var(--accent-soft);"
		>
			<span class="font-medium">
				<strong>{selectedPaths.length}</strong> item(s) selected
			</span>
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
					disabled={bulkBusy}
					onclick={openBulkCompress}
				>
					<Archive size={12} />
					Compress (.tar.gz)
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
					style="color: var(--danger);"
					disabled={bulkBusy}
					onclick={() => void handleBulkDelete()}
				>
					<Trash2 size={12} />
					Delete Selected
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
					onclick={() => (selectedPaths = [])}
				>
					<X size={12} />
					Clear
				</button>
			</div>
		</div>
	{/if}

	<!-- Files Table -->
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label={t('files.title')} class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th class="w-9">
						<input
							type="checkbox"
							aria-label="Select all entries"
							class="size-3.5 accent-indigo-500"
							checked={entries.length > 0 && selectedPaths.length === entries.length}
							onchange={toggleSelectAll}
						/>
					</th>
					<th>{t('files.colName')}</th>
					<th>{t('files.colPermissions')}</th>
					<th>{t('files.colOwner')}</th>
					<th>{t('files.colSize')}</th>
					<th>{t('files.colModified')}</th>
					<th class="text-right">{t('common.actions')}</th>
				</tr>
			</thead>
			<tbody aria-busy={liveLoading}>
				{#if liveLoading && entries.length === 0}
					{#each [1, 2, 3, 4, 5] as row (row)}
						<tr aria-hidden="true">
							<td><Skeleton class="size-4 rounded" /></td>
							<th scope="row">
								<div class="flex items-center gap-2.5">
									<Skeleton class="size-4 rounded" />
									<Skeleton class="h-3.5 w-36" />
								</div>
							</th>
							<td><Skeleton class="h-3.5 w-20" /></td>
							<td><Skeleton class="h-3.5 w-16" /></td>
							<td><Skeleton class="h-3.5 w-12" /></td>
							<td><Skeleton class="h-3.5 w-28" /></td>
							<td>
								<div class="flex justify-end gap-1.5">
									<Skeleton class="h-6 w-12 rounded-md" />
									<Skeleton class="size-6 rounded-md" />
								</div>
							</td>
						</tr>
					{/each}
				{:else if entries.length === 0}
					<tr>
						<td colspan="7" class="py-10 text-center text-xs" style="color: var(--text-muted);">
							{t('files.emptyDir')}
						</td>
					</tr>
				{:else}
					{#each entries as entry (entry.path)}
						<tr>
							<td>
								<input
									type="checkbox"
									aria-label="Select {entry.name}"
									class="size-3.5 accent-indigo-500"
									checked={isSelected(entry.path)}
									onchange={() => toggleSelect(entry.path)}
								/>
							</td>
							<th scope="row">
								<button
									type="button"
									class="flex items-center gap-2.5 text-left font-medium hover:underline"
									onclick={() => openEntry(entry)}
								>
									{#if entry.type === 'dir'}
										<Folder size={16} style="color: var(--accent);" />
									{:else}
										<FileCode2 size={16} style="color: var(--text-secondary);" />
									{/if}
									<span class="font-mono text-xs">
										{entry.name}
										{#if deepSearchActive}
											<span class="block text-[10px] font-normal" style="color: var(--text-muted);">
												{entry.parent}
											</span>
										{/if}
									</span>
								</button>
							</th>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">
								{entry.permissions}
							</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{entry.owner}</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">
								{formatSize(entry.sizeBytes, entry.type)}
							</td>
							<td class="font-mono text-xs" style="color: var(--text-muted);">
								{entry.modifiedAt}
							</td>
							<td>
								<div class="flex items-center justify-end gap-1">
									<button
										type="button"
										class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
										onclick={() => openEntry(entry)}
									>
										{entry.type === 'dir' ? t('common.open') : t('common.edit')}
									</button>
									{#if entry.type === 'file' && isArchiveName(entry.name)}
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1.5"
											aria-label="Extract {entry.name}"
											title="Extract archive here (Anti-Zip-Slip)"
											disabled={busyPath === entry.path}
											onclick={() => void handleExtractEntry(entry)}
										>
											<FolderOutput size={13} style="color: var(--ok);" />
										</button>
									{/if}
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label="Rename {entry.name}"
										title="Rename"
										disabled={busyPath === entry.path}
										onclick={() => openPathOp('rename', entry)}
									>
										<Pencil size={13} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label="Move {entry.name}"
										title="Move to folder"
										disabled={busyPath === entry.path}
										onclick={() => openPathOp('move', entry)}
									>
										<FolderInput size={13} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label="Copy {entry.name}"
										title="Copy"
										disabled={busyPath === entry.path}
										onclick={() => openPathOp('copy', entry)}
									>
										<CopyPlus size={13} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label="Compress {entry.name}"
										title="Compress as .tar.gz"
										disabled={busyPath === entry.path}
										onclick={() => void handleCompressEntry(entry)}
									>
										<Archive size={13} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label="Permissions {entry.name}"
										title="chmod / chown"
										onclick={() => openChmod(entry)}
									>
										<Shield size={13} />
									</button>
									{#if entry.type === 'file'}
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1.5"
											aria-label="Download {entry.name}"
											onclick={() => downloadEntry(entry)}
										>
											<Download size={13} />
										</button>
									{/if}
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										aria-label="{t('common.delete')} {entry.name}"
										onclick={() => void handleDeleteEntry(entry)}
									>
										<Trash2 size={14} />
									</button>
								</div>
							</td>
						</tr>
					{/each}
				{/if}
			</tbody>
		</table>
	</div>
	{:else if activeSection === 'disk-usage'}
	<!-- Disk Usage Analyzer (ncdu-style) -->
	<section class="space-y-4">
		<div class="vp-card flex flex-col justify-between gap-3 p-5 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<HardDrive size={16} style="color: var(--accent);" />
					<h2 class="text-base font-semibold tracking-tight">Disk Usage Analyzer</h2>
					{#if diskUsageData}
						<Badge tone="accent">{formatSize(diskUsageData.totalBytes, 'file')} total</Badge>
					{/if}
				</div>
				<p class="mt-1 font-mono text-xs" style="color: var(--text-secondary);">
					{diskUsagePath || currentPath}
				</p>
			</div>
			<div class="flex items-center gap-2">
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					disabled={!diskUsagePath || diskUsagePath === '/' || (liveRoot !== null && diskUsagePath === liveRoot)}
					onclick={goDiskUsageUp}
				>
					<ArrowUp size={13} />
					Parent Dir
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					disabled={diskUsageLoading}
					onclick={() => void loadDiskUsage(diskUsagePath || currentPath)}
				>
					<RefreshCw size={13} class={diskUsageLoading ? 'animate-spin' : ''} />
					{diskUsageLoading ? 'Scanning…' : 'Rescan'}
				</button>
			</div>
		</div>

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Disk usage breakdown" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Entry</th>
						<th>Usage Share</th>
						<th>Size</th>
						<th>Items</th>
						<th class="text-right">Action</th>
					</tr>
				</thead>
				<tbody>
					{#if diskUsageLoading && !diskUsageData}
						{#each [1, 2, 3, 4] as row (row)}
							<tr aria-busy="true">
								<td colspan="5" class="py-3"><Skeleton class="h-4 w-full" /></td>
							</tr>
						{/each}
					{:else if !diskUsageData || diskUsageData.entries.length === 0}
						<tr>
							<td colspan="5" class="py-10 text-center text-xs" style="color: var(--text-muted);">
								Directory is empty.
							</td>
						</tr>
					{:else}
						{#each diskUsageData.entries as item (item.path)}
							<tr>
								<th scope="row">
									{#if item.entryType === 'dir'}
										<button
											type="button"
											class="flex items-center gap-2 font-mono text-xs font-medium hover:underline"
											onclick={() => void loadDiskUsage(item.path)}
										>
											<Folder size={15} style="color: var(--accent);" />
											{item.name}
										</button>
									{:else}
										<div class="flex items-center gap-2 font-mono text-xs font-normal">
											<FileCode2 size={15} style="color: var(--text-secondary);" />
											{item.name}
										</div>
									{/if}
								</th>
								<td class="w-56">
									<div class="flex items-center gap-2">
										<div
											class="h-2 flex-1 overflow-hidden rounded-full"
											style="background: var(--bg-surface-subtle);"
										>
											<div
												class="h-full rounded-full"
												style="width: {Math.max(item.percent, 2)}%; background: {item.percent >= 50 ? 'var(--warn)' : 'var(--accent)'};"
											></div>
										</div>
										<span class="w-11 text-right font-mono text-[11px]" style="color: var(--text-secondary);">
											{item.percent.toFixed(1)}%
										</span>
									</div>
								</td>
								<td class="font-mono text-xs font-medium">
									{formatSize(item.sizeBytes, 'file')}
								</td>
								<td class="font-mono text-xs" style="color: var(--text-muted);">
									{item.itemsCount}
								</td>
								<td>
									<div class="flex justify-end gap-1">
										{#if item.entryType === 'dir'}
											<button
												type="button"
												class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
												onclick={() => void loadDiskUsage(item.path)}
											>
												Inspect
											</button>
										{/if}
										<button
											type="button"
											class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
											onclick={() => {
												activeSection = 'explorer';
												const target = item.entryType === 'dir' ? item.path : diskUsagePath;
												if (panelStore.backendMode === 'live') {
													void loadLiveDir(target);
												} else {
													currentPath = target;
												}
											}}
										>
											Explorer
										</button>
									</div>
								</td>
							</tr>
						{/each}
					{/if}
				</tbody>
			</table>
		</div>
	</section>
	{:else}
	<!-- SFTP Chroot & FTPS Explicit TLS Accounts -->
	<section class="space-y-4">
		<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<ShieldCheck size={16} style="color: var(--ok);" />
					<h2 class="text-base font-semibold tracking-tight">SFTP Chroot &amp; FTPS Accounts</h2>
					<Badge tone="ok" dot>Plain FTP Blocked</Badge>
					{#if panelStore.backendMode === 'live'}
						<Badge tone="info">Live OpenSSH Drop-In</Badge>
					{/if}
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Grant developers or clients directory-jailed file transfer access (<code class="font-mono">internal-sftp</code> on port 22, or optional FTPS Explicit TLS on port 21) with zero SSH shell access.
				</p>
			</div>
			<button
				type="button"
				class="vp-btn vp-btn-primary shrink-0"
				onclick={() => (addFtpOpen = true)}
			>
				<Plus size={14} />
				Add SFTP / FTPS Account
			</button>
		</div>

		{#if createdSftpSecret}
			<div
				class="vp-card flex flex-col justify-between gap-3 p-4 sm:flex-row sm:items-center"
				style="border-color: var(--ok); background: var(--ok-soft);"
			>
				<div class="space-y-1 text-xs">
					<p class="font-semibold" style="color: var(--ok);">
						One-Time Generated Password for <code class="font-mono">{createdSftpSecret.username}</code>
					</p>
					<p style="color: var(--text-secondary);">
						Copy this password now — vPanel never stores plaintext SFTP passwords on disk.
					</p>
					<p class="font-mono text-xs font-semibold break-all" style="color: var(--text-primary);">
						{createdSftpSecret.password}
					</p>
				</div>
				<div class="flex shrink-0 items-center gap-2">
					<button
						type="button"
						class="vp-btn vp-btn-primary text-xs"
						onclick={() => createdSftpSecret && void copyText(createdSftpSecret.password, 'SFTP password')}
					>
						<Copy size={13} />
						Copy Password
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-ghost text-xs"
						onclick={() => (createdSftpSecret = null)}
					>
						Dismiss
					</button>
				</div>
			</div>
		{/if}

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="SFTP and FTPS accounts" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Username &amp; Protocol</th>
						<th>Chroot Directory</th>
						<th>Access &amp; Quota</th>
						<th>Status</th>
						<th class="text-right">Actions</th>
					</tr>
				</thead>
				<tbody>
					{#if panelStore.ftpAccounts.length === 0}
						<tr>
							<td colspan="5" class="py-10 text-center text-xs" style="color: var(--text-muted);">
								No SFTP/FTPS chroot accounts provisioned on this node yet.
							</td>
						</tr>
					{/if}
					{#each panelStore.ftpAccounts as acc (acc.id)}
						<tr>
							<th scope="row">
								<div class="font-mono text-xs font-semibold">{acc.username}</div>
								<div class="mt-0.5 flex items-center gap-1.5">
									<Badge tone={acc.protocol === 'sftp-chroot' ? 'ok' : 'accent'}>
										{acc.protocol === 'sftp-chroot' ? 'SFTP (Port 22)' : 'FTPS TLS (Port 21)'}
									</Badge>
								</div>
							</th>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">
								{acc.rootDirectory}
							</td>
							<td class="font-mono text-xs">
								<div>{acc.access === 'read-write' ? 'Read / Write' : 'Read-Only'}</div>
								<div class="text-[11px]" style="color: var(--text-muted);">
									Quota: {acc.quotaGb} GB · {acc.lastConnected}
								</div>
							</td>
							<td>
								<Badge tone={acc.status === 'active' ? 'ok' : 'danger'} dot>
									{acc.status === 'active' ? 'Active' : 'Locked'}
								</Badge>
							</td>
							<td>
								<div class="flex items-center justify-end gap-1">
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
										onclick={() => void copyFtpInfo(acc)}
									>
										<Copy size={12} />
										FileZilla URI
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label={`Lock or unlock ${acc.username}`}
										onclick={() => panelStore.toggleFtpAccountStatus(acc.id)}
									>
										{#if acc.status === 'active'}
											<Lock size={13} style="color: var(--warn);" />
										{:else}
											<Unlock size={13} style="color: var(--ok);" />
										{/if}
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										aria-label={`Delete ${acc.username}`}
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Delete SFTP / FTPS Account?',
												description:
													'Removes login access for this chrooted file transfer account. Existing files on disk remain intact.',
												target: `${acc.username} (${acc.rootDirectory})`,
												confirmLabel: 'Delete Account'
											});
											if (ok) panelStore.removeFtpAccount(acc.id);
										}}
									>
										<Trash2 size={14} />
									</button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>
	{/if}
</div>

<!-- Add SFTP / FTPS Account Modal -->
<Modal
	open={addFtpOpen}
	title="Add SFTP / FTPS Account"
	subtitle="Creates a nologin user chrooted strictly inside the assigned directory."
	onclose={() => (addFtpOpen = false)}
>
	<form id="add-ftp-form" class="space-y-4" onsubmit={handleCreateFtp}>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Username</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					placeholder="sftp_freelancer"
					class="vp-input w-full font-mono"
					bind:value={ftpUser}
				/>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Protocol</span>
				<select class="vp-input w-full" bind:value={ftpProtocol}>
					<option value="sftp-chroot">SFTP Chroot over SSH (Port 22 · Recommended)</option>
					<option value="ftps-tls">FTPS Explicit TLS Only (Port 21 · Legacy Clients)</option>
				</select>
			</label>
		</div>
		<label class="block space-y-1 text-xs font-medium">
			<span>Jailed Root Directory</span>
			<input type="text" required class="vp-input w-full font-mono" bind:value={ftpRoot} />
		</label>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Access Level</span>
				<select class="vp-input w-full" bind:value={ftpAccess}>
					<option value="read-write">Read &amp; Write</option>
					<option value="read-only">Read-Only</option>
				</select>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Disk Quota (GB)</span>
				<input type="number" min="1" max="500" class="vp-input w-full font-mono" bind:value={ftpQuotaGb} />
			</label>
		</div>
		<label class="block space-y-1 text-xs font-medium">
			<span>Password (Optional — blank auto-generates 20-char secret)</span>
			<input
				type="password"
				autocomplete="new-password"
				placeholder="Auto-generate strong password"
				class="vp-input w-full font-mono"
				bind:value={ftpPassword}
			/>
		</label>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addFtpOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="add-ftp-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Create Account
		</button>
	{/snippet}
</Modal>

<!-- Permissions (chmod / chown) Modal -->
<Modal
	open={chmodEntry !== null}
	title={chmodEntry ? `Permissions — ${chmodEntry.name}` : 'Permissions'}
	subtitle={chmodEntry ? chmodEntry.path : undefined}
	onclose={() => (chmodEntry = null)}
>
	<form id="chmod-form" class="space-y-4" onsubmit={saveChmod}>
		<div class="space-y-1.5">
			<span class="block text-xs font-medium">Quick Security Presets</span>
			<div class="flex flex-wrap gap-1.5">
				{#each chmodPresets as p (p.perm)}
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-[11px]"
						onclick={() => (chmodPerm = p.perm)}
					>
						{p.label}
					</button>
				{/each}
			</div>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>POSIX Mode</span>
				<input type="text" required class="vp-input w-full font-mono" bind:value={chmodPerm} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Owner (user:group)</span>
				<input type="text" required class="vp-input w-full font-mono" bind:value={chmodOwner} />
			</label>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (chmodEntry = null)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="chmod-form" class="vp-btn vp-btn-primary">
			Apply chmod / chown
		</button>
	{/snippet}
</Modal>

<!-- Editor Modal -->
<Modal
	open={editingFile !== null}
	title={editingFile ? editingFile.path : ''}
	subtitle={editingFile ? `${editingFile.permissions} · ${editingFile.owner}` : undefined}
	size="lg"
	onclose={() => (editingFile = null)}
>
	<textarea
		bind:value={editorBuffer}
		rows="16"
		spellcheck="false"
		aria-label="File content editor"
		class="w-full rounded-lg border p-3.5 font-mono text-xs leading-relaxed focus:outline-none"
		style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
	></textarea>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editingFile = null)}>
			{t('common.cancel')}
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-primary"
			onclick={() => void handleSaveEditor()}
		>
			<Save size={14} />
			{t('common.saveChanges')}
		</button>
	{/snippet}
</Modal>

<!-- Create File / Folder Modal -->
<Modal
	open={createModalType !== null}
	title={createModalType === 'dir' ? t('files.createFolderTitle') : t('files.createFileTitle')}
	subtitle={t('files.locationSubtitle', { path: currentPath })}
	onclose={() => (createModalType = null)}
>
	<form id="create-fs-form" onsubmit={handleCreate} class="space-y-3">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>{createModalType === 'dir' ? t('files.nameLabelFolder') : t('files.nameLabelFile')}</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={newName}
				placeholder={createModalType === 'dir' ? 'backups' : 'notes.conf'}
				class="vp-input w-full font-mono"
			/>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (createModalType = null)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="create-fs-form" class="vp-btn vp-btn-primary">
			{t('common.create')}
		</button>
	{/snippet}
</Modal>

<!-- Rename / Move / Copy / Bulk Compress Modal -->
<Modal
	open={pathOpMode !== null}
	title={pathOpMode === 'rename'
		? `Rename — ${pathOpEntry?.name ?? ''}`
		: pathOpMode === 'move'
			? `Move — ${pathOpEntry?.name ?? ''}`
			: pathOpMode === 'copy'
				? `Copy — ${pathOpEntry?.name ?? ''}`
				: `Compress ${selectedPaths.length} Selected Item(s)`}
	subtitle={pathOpEntry ? pathOpEntry.path : currentPath}
	onclose={() => {
		pathOpMode = null;
		pathOpEntry = null;
	}}
>
	<form id="path-op-form" onsubmit={handlePathOpSubmit} class="space-y-3">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>
				{pathOpMode === 'rename'
					? 'New Name'
					: pathOpMode === 'bulk-compress'
						? 'Archive Name (.tar.gz appended automatically)'
						: 'Destination Path'}
			</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={pathOpTarget}
				class="vp-input w-full font-mono"
			/>
		</label>
	</form>
	{#snippet footer()}
		<button
			type="button"
			class="vp-btn vp-btn-secondary"
			onclick={() => {
				pathOpMode = null;
				pathOpEntry = null;
			}}
		>
			{t('common.cancel')}
		</button>
		<button type="submit" form="path-op-form" class="vp-btn vp-btn-primary" disabled={bulkBusy}>
			{pathOpMode === 'rename'
				? 'Rename'
				: pathOpMode === 'move'
					? 'Move'
					: pathOpMode === 'copy'
						? 'Copy'
						: 'Create .tar.gz'}
		</button>
	{/snippet}
</Modal>
