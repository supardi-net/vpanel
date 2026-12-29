<script lang="ts">
	import { page } from '$app/state';
	import { deleteLivePgBackup, restoreLivePgBackup } from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Archive, ArrowLeft, Copy, Database, KeyRound, Puzzle, Trash2 } from '@lucide/svelte';

	const dbParam = $derived(decodeURIComponent(page.params.name ?? ''));
	const db = $derived(panelStore.postgres.databases.find((d) => d.name === dbParam) ?? null);
	const backups = $derived(panelStore.postgres.backups.filter((b) => b.database === dbParam));

	let activeTab = $state<'extensions' | 'backups' | 'connect'>('extensions');

	const availableExtensions = [
		{ name: 'uuid-ossp', desc: 'Generate universally unique identifiers (UUID v1/v4).' },
		{ name: 'pg_trgm', desc: 'Trigram matching for fast ILIKE and fuzzy search indexes.' },
		{ name: 'pgcrypto', desc: 'Cryptographic hashing & encryption functions inside SQL.' },
		{ name: 'pgvector', desc: 'Vector similarity search for AI/LLM embeddings.' },
		{ name: 'pg_stat_statements', desc: 'Track execution statistics of all SQL statements.' },
		{ name: 'postgis', desc: 'Spatial and geographic objects for location queries.' }
	];

	let busyBackupId = $state<string | null>(null);

	async function handleRestoreBackup(id: string, filename: string, database: string) {
		const ok = await confirmStore.ask({
			title: 'Restore PostgreSQL Backup?',
			description: `Restores ${filename} into database '${database}' using pg_restore --clean --if-exists.`,
			target: `${database} ← ${filename}`,
			consequence: 'Existing tables and rows in this database will be overwritten by the backup snapshot.',
			confirmLabel: 'Hold to Restore DB',
			mode: 'hold'
		});
		if (!ok) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			busyBackupId = id;
			const res = await restoreLivePgBackup(
				panelStore.liveApiBase,
				id,
				panelStore.liveNodeId()
			);
			busyBackupId = null;
			if (!res.ok) {
				toastStore.push('Restore failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		toastStore.push(`Restored ${filename} into ${database}`, { tone: 'ok' });
	}

	async function handleDeleteBackup(id: string, filename: string) {
		const ok = await confirmStore.ask({
			title: 'Delete Backup Archive?',
			description: 'Permanently deletes this PostgreSQL dump file from disk.',
			target: filename,
			confirmLabel: 'Delete Backup'
		});
		if (!ok) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await deleteLivePgBackup(
				panelStore.liveApiBase,
				id,
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Delete failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'info' });
			return;
		}
		panelStore.postgres.backups = panelStore.postgres.backups.filter((b) => b.id !== id);
		toastStore.push(`Deleted backup ${filename}`, { tone: 'info' });
	}

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push(`${label} copied`, { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}
</script>

{#if !db}
	<div class="vp-card p-10 text-center">
		<p class="text-sm font-semibold">Database not found</p>
		<a href="/plugins/postgres-db" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			Back to Databases
		</a>
	</div>
{:else}
	<div class="space-y-5">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="space-y-1">
				<div class="flex items-center gap-2 text-xs" style="color: var(--text-muted);">
					<a href="/plugins/postgres-db" class="inline-flex items-center gap-1 hover:underline">
						<ArrowLeft size={13} />
						Databases
					</a>
					<span>/</span>
					<span class="font-mono" style="color: var(--text-primary);">{db.name}</span>
				</div>
				<div class="flex items-center gap-2">
					<h3 class="font-mono text-base font-semibold">{db.name}</h3>
					<Badge tone="ok" dot>{db.sizeMb} MB</Badge>
					<span class="font-mono text-xs" style="color: var(--text-muted);">owner: {db.owner}</span>
				</div>
			</div>

			<button
				type="button"
				class="vp-btn vp-btn-primary self-start sm:self-auto"
				onclick={() => panelStore.createPgBackup(db.name)}
			>
				<Archive size={14} />
				Create Backup Dump
			</button>
		</div>

		<div
			class="inline-flex flex-wrap rounded-lg border p-0.5 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			role="tablist"
		>
			{#each [
				{ id: 'extensions', label: `Extensions (${db.extensions.length})`, icon: Puzzle },
				{ id: 'backups', label: `Backups (${backups.length})`, icon: Archive },
				{ id: 'connect', label: 'Connection Strings', icon: KeyRound }
			] as tab (tab.id)}
				<button
					type="button"
					role="tab"
					aria-selected={activeTab === tab.id}
					onclick={() => (activeTab = tab.id as typeof activeTab)}
					class="inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium"
					style={activeTab === tab.id
						? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
						: 'color: var(--text-secondary);'}
				>
					<tab.icon size={13} />
					{tab.label}
				</button>
			{/each}
		</div>

		{#if activeTab === 'extensions'}
			<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
				{#each availableExtensions as ext (ext.name)}
					<div class="vp-card flex items-start justify-between gap-3 p-4">
						<div>
							<p class="font-mono text-xs font-semibold">{ext.name}</p>
							<p class="mt-1 text-xs" style="color: var(--text-secondary);">{ext.desc}</p>
						</div>
						<button
							type="button"
							class={['vp-btn shrink-0 px-2.5 py-1 text-xs', db.extensions.includes(ext.name) ? 'vp-btn-primary' : 'vp-btn-secondary']}
							onclick={() => panelStore.togglePgExtension(db.id, ext.name)}
						>
							{db.extensions.includes(ext.name) ? 'Enabled' : 'Enable'}
						</button>
					</div>
				{/each}
			</div>
		{:else if activeTab === 'backups'}
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Database backups" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>Snapshot File</th>
							<th>Format</th>
							<th>Size</th>
							<th>Created</th>
							<th class="text-right">Action</th>
						</tr>
					</thead>
					<tbody>
						{#if backups.length === 0}
							<tr>
								<td colspan="5" class="py-8 text-center text-xs" style="color: var(--text-muted);">
									No backups yet. Click <strong>Create Backup Dump</strong> above.
								</td>
							</tr>
						{:else}
							{#each backups as b (b.id)}
								<tr>
									<th scope="row" class="font-mono text-xs">{b.filename}</th>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">{b.format}</td>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">{b.sizeMb} MB</td>
									<td class="text-xs" style="color: var(--text-muted);">{b.createdAt}</td>
									<td>
										<div class="flex justify-end gap-1">
											<button
												type="button"
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
												disabled={busyBackupId === b.id}
												onclick={() => void handleRestoreBackup(b.id, b.filename, b.database)}
											>
												<Database size={12} />
												{busyBackupId === b.id ? 'Restoring…' : 'Restore'}
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label="Delete backup {b.filename}"
												onclick={() => void handleDeleteBackup(b.id, b.filename)}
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
		{:else}
			<div class="space-y-3 text-xs">
				{#each [
					{
						label: 'URI (Rust sqlx / Prisma / Drizzle)',
						value: `postgresql://${db.owner}:<PASSWORD>@${panelStore.postgres.tuning.listenAddress}:5432/${db.name}?sslmode=require`
					},
					{
						label: 'psql CLI Command',
						value: `psql "host=${panelStore.postgres.tuning.listenAddress} port=5432 dbname=${db.name} user=${db.owner} sslmode=require"`
					}
				] as snippet (snippet.label)}
					<div class="vp-card space-y-2 p-4">
						<div class="flex items-center justify-between">
							<span class="font-semibold">{snippet.label}</span>
							<button
								type="button"
								class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
								onclick={() => void copyText(snippet.value, snippet.label)}
							>
								<Copy size={12} />
								Copy
							</button>
						</div>
						<code
							class="block overflow-x-auto rounded-lg px-3 py-2 font-mono text-[11px]"
							style="background: var(--bg-surface-subtle); color: var(--text-primary);"
						>
							{snippet.value}
						</code>
					</div>
				{/each}
			</div>
		{/if}
	</div>
{/if}
