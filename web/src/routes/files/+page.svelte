<script lang="ts">
	import type { FileEntry } from '#lib/api/types';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		ArrowUp,
		ChevronRight,
		Download,
		FileCode2,
		FilePlus2,
		Folder,
		FolderPlus,
		Save,
		Search,
		Shield,
		Trash2,
		Upload
	} from '@lucide/svelte';

	let currentPath = $state('/etc/vpanel');
	let searchQuery = $state('');
	let editingFile = $state<FileEntry | null>(null);
	let editorBuffer = $state('');
	let chmodEntry = $state<FileEntry | null>(null);
	let chmodPerm = $state('-rw-r--r--');
	let chmodOwner = $state('root:root');
	let uploadInputEl = $state<HTMLInputElement | null>(null);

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

	function saveChmod(e: SubmitEvent) {
		e.preventDefault();
		if (!chmodEntry) return;
		panelStore.updateFilePermissions(chmodEntry.path, chmodPerm, chmodOwner);
		chmodEntry = null;
	}

	function downloadEntry(entry: FileEntry) {
		try {
			const blob = new Blob([entry.content ?? ''], { type: 'text/plain' });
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
		const text = await file.text();
		panelStore.createFileOrDir(currentPath, file.name, 'file', text);
		input.value = '';
	}

	const breadcrumbs = $derived.by(() => {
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
		const q = searchQuery.trim().toLowerCase();
		return panelStore.files
			.filter((f) => f.parent === currentPath)
			.filter((f) => (!q ? true : f.name.toLowerCase().includes(q)))
			.sort((a, b) => {
				if (a.type !== b.type) return a.type === 'dir' ? -1 : 1;
				return a.name.localeCompare(b.name);
			});
	});

	function formatSize(bytes: number, type: 'file' | 'dir'): string {
		if (type === 'dir') return '4.0 KB';
		if (bytes < 1024) return `${bytes} B`;
		return `${(bytes / 1024).toFixed(1)} KB`;
	}

	function goUp() {
		if (currentPath === '/') return;
		const parts = currentPath.split('/').filter(Boolean);
		parts.pop();
		currentPath = parts.length ? `/${parts.join('/')}` : '/';
	}

	function openEntry(entry: FileEntry) {
		if (entry.type === 'dir') {
			currentPath = entry.path;
		} else {
			editingFile = entry;
			editorBuffer = entry.content ?? '';
		}
	}

	function handleCreate(e: SubmitEvent) {
		e.preventDefault();
		if (!createModalType || !newName.trim()) return;
		panelStore.createFileOrDir(currentPath, newName, createModalType);
		newName = '';
		createModalType = null;
	}
</script>

<div class="space-y-5">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h2 class="text-lg font-semibold tracking-tight">{t('files.title')}</h2>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				{t('files.subtitle')}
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
				onclick={() => uploadInputEl?.click()}
			>
				<Upload size={14} />
				Upload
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
				disabled={currentPath === '/'}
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
					onclick={() => (currentPath = crumb.path)}
				>
					{crumb.label}
				</button>
			{/each}
		</div>

		<div class="flex items-center gap-3">
			<div class="relative w-44 sm:w-56">
				<Search
					size={13}
					class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					aria-label="Filter files in directory"
					placeholder="Filter files..."
					class="vp-input w-full py-1 pl-8 text-xs"
					bind:value={searchQuery}
				/>
			</div>
			<span class="font-mono text-xs whitespace-nowrap" style="color: var(--text-muted);">
				{t('files.itemsCount', { count: entries.length })}
			</span>
		</div>
	</div>

	<!-- Files Table -->
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label={t('files.title')} class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>{t('files.colName')}</th>
					<th>{t('files.colPermissions')}</th>
					<th>{t('files.colOwner')}</th>
					<th>{t('files.colSize')}</th>
					<th>{t('files.colModified')}</th>
					<th class="text-right">{t('common.actions')}</th>
				</tr>
			</thead>
			<tbody>
				{#if entries.length === 0}
					<tr>
						<td colspan="6" class="py-10 text-center text-xs" style="color: var(--text-muted);">
							{t('files.emptyDir')}
						</td>
					</tr>
				{:else}
					{#each entries as entry (entry.path)}
						<tr>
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
									<span class="font-mono text-xs">{entry.name}</span>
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
										onclick={() => panelStore.deleteFile(entry.path)}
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
</div>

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
			onclick={() => {
				if (editingFile) {
					panelStore.saveFileContent(editingFile.path, editorBuffer);
					editingFile = null;
				}
			}}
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
