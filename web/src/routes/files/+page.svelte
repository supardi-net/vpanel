<script lang="ts">
	import type { FileEntry } from '#lib/api/types';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		ArrowUp,
		ChevronRight,
		FileCode2,
		FilePlus2,
		Folder,
		FolderPlus,
		Save,
		Trash2
	} from '@lucide/svelte';

	let currentPath = $state('/etc/vpanel');
	let editingFile = $state<FileEntry | null>(null);
	let editorBuffer = $state('');

	let createModalType = $state<'file' | 'dir' | null>(null);
	let newName = $state('');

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
		return panelStore.files
			.filter((f) => f.parent === currentPath)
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

		<div class="flex items-center gap-2">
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

		<span class="font-mono text-xs" style="color: var(--text-muted);">
			{t('files.itemsCount', { count: entries.length })}
		</span>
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
