<script lang="ts">
	import { goto } from '$app/navigation';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Archive, ChevronRight, Database, Plus, Table2, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let dbName = $state('');
	let owner = $state('');
	let encoding = $state('UTF8');
	let enableUuid = $state(true);
	let enableTrgm = $state(true);
	let enableVector = $state(false);

	const totalSizeMb = $derived(
		panelStore.postgres.databases.reduce((sum, d) => sum + d.sizeMb, 0)
	);
	const totalConns = $derived(
		panelStore.postgres.databases.reduce((sum, d) => sum + d.connections, 0)
	);

	function openAdd() {
		dbName = '';
		owner = panelStore.postgres.roles.find((r) => !r.superuser)?.name ?? 'postgres';
		addOpen = true;
	}

	async function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!dbName.trim()) return;
		const extensions = [
			...(enableUuid ? ['uuid-ossp'] : []),
			...(enableTrgm ? ['pg_trgm'] : []),
			...(enableVector ? ['pgvector'] : [])
		];
		const created = panelStore.addPgDatabase({
			name: dbName,
			owner,
			encoding,
			extensions
		});
		addOpen = false;
		if (created) {
			await goto(`/plugins/postgres-db/databases/${encodeURIComponent(created.name)}`);
		}
	}
</script>

<div class="space-y-5">
	<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Databases</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.postgres.databases.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">PG {panelStore.postgres.version}</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Total Storage</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{(totalSizeMb / 1024).toFixed(2)} GB
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">{panelStore.postgres.backups.length} snapshots</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Active Connections</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{totalConns} / {panelStore.postgres.tuning.maxConnections}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
				{panelStore.postgres.tuning.listenAddress}
			</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Shared Buffers</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{panelStore.postgres.tuning.sharedBuffersMb} MB
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
				Preset: {panelStore.postgres.tuning.preset}
			</p>
		</div>
	</section>

	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">PostgreSQL Databases</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Click any database to manage extensions, one-click SQL dumps, and TLS connection strings.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary self-start sm:self-auto" onclick={openAdd}>
			<Plus size={14} />
			Create Database
		</button>
	</div>

	{#if panelStore.postgres.databases.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<Database size={24} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No databases yet</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={openAdd}>
				<Plus size={14} />
				Create First Database
			</button>
		</div>
	{:else}
		<div class="space-y-3">
			{#each panelStore.postgres.databases as db (db.id)}
				<article class="vp-card p-4">
					<div class="flex flex-col justify-between gap-4 lg:flex-row lg:items-center">
						<div class="space-y-2">
							<div class="flex flex-wrap items-center gap-2">
								<a
									href="/plugins/postgres-db/databases/{encodeURIComponent(db.name)}"
									class="font-mono text-sm font-semibold hover:underline"
								>
									{db.name}
								</a>
								<Badge tone="neutral">{db.encoding}</Badge>
								<span class="font-mono text-xs" style="color: var(--text-muted);">
									owner: {db.owner}
								</span>
							</div>
							<div
								class="flex flex-wrap items-center gap-x-4 gap-y-1 font-mono text-xs"
								style="color: var(--text-secondary);"
							>
								<span>Size: {db.sizeMb} MB</span>
								<span>Conns: {db.connections}</span>
								<span>Last backup: {db.lastBackup}</span>
							</div>
							<div class="flex flex-wrap gap-1.5">
								{#each db.extensions as ext (ext)}
									<span
										class="rounded px-1.5 py-0.5 font-mono text-[10px]"
										style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
									>
										{ext}
									</span>
								{/each}
							</div>
						</div>

						<div class="flex shrink-0 items-center gap-1.5">
							<a
								href="/plugins/postgres-db/browser?db={encodeURIComponent(db.name)}"
								class="vp-btn vp-btn-secondary px-2.5 py-1.5 text-xs"
							>
								<Table2 size={13} />
								Browse Tables
							</a>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2.5 py-1.5 text-xs"
								onclick={() => panelStore.createPgBackup(db.name)}
							>
								<Archive size={13} />
								Dump
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-2"
								style="color: var(--danger);"
								aria-label="Drop {db.name}"
								onclick={async () => {
									const ok = await confirmStore.ask({
										title: 'Drop PostgreSQL Database?',
										description:
											'Executes DROP DATABASE permanently, terminating active connections and deleting all tables, schemas, and rows.',
										target: `${db.name} (${db.sizeMb} MB · owner: ${db.owner})`,
										consequence:
											'This action is irreversible. Make sure you have created and verified a pg_dump backup first.',
										confirmLabel: 'Hold to Drop Database',
										mode: 'hold'
									});
									if (ok) panelStore.removePgDatabase(db.id);
								}}
							>
								<Trash2 size={14} />
							</button>
							<a
								href="/plugins/postgres-db/databases/{encodeURIComponent(db.name)}"
								class="vp-btn vp-btn-secondary"
							>
								<span>Manage</span>
								<ChevronRight size={14} />
							</a>
						</div>
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>

<Modal
	open={addOpen}
	title="Create PostgreSQL Database"
	subtitle="Uses UTF-8 encoding and SCRAM-SHA-256 role authentication by default."
	onclose={() => (addOpen = false)}
>
	<form id="create-pg-db-form" onsubmit={handleAdd} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Database Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={dbName}
				placeholder="analytics_prod"
				class="vp-input w-full font-mono"
			/>
		</label>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Owner Role</span>
				<select bind:value={owner} class="vp-input w-full font-mono">
					{#each panelStore.postgres.roles as r (r.id)}
						<option value={r.name}>{r.name}</option>
					{/each}
				</select>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Encoding</span>
				<select bind:value={encoding} class="vp-input w-full font-mono">
					<option value="UTF8">UTF8 (Recommended)</option>
					<option value="SQL_ASCII">SQL_ASCII</option>
				</select>
			</label>
		</div>

		<div class="space-y-2 pt-1 text-xs">
			<span class="block font-medium">Starter Extensions</span>
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={enableUuid} class="size-4 accent-indigo-500" />
				<span class="font-mono">uuid-ossp</span>
				<span style="color: var(--text-muted);">— UUID generation</span>
			</label>
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={enableTrgm} class="size-4 accent-indigo-500" />
				<span class="font-mono">pg_trgm</span>
				<span style="color: var(--text-muted);">— Fast full-text & fuzzy search</span>
			</label>
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={enableVector} class="size-4 accent-indigo-500" />
				<span class="font-mono">pgvector</span>
				<span style="color: var(--text-muted);">— AI embeddings & vector similarity</span>
			</label>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="create-pg-db-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Create Database
		</button>
	{/snippet}
</Modal>
