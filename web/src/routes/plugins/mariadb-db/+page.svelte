<script lang="ts">
	import { goto } from '$app/navigation';
	import type { MariaDbDatabase } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Database, Download, ExternalLink, Plus, ShieldCheck, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let dbName = $state('');
	let dbUser = $state('');
	let explorerDb = $state<MariaDbDatabase | null>(null);

	function handleCreate(e: SubmitEvent) {
		e.preventDefault();
		if (!dbName.trim()) return;
		panelStore.addMariaDbDatabase({ name: dbName, username: dbUser });
		dbName = '';
		dbUser = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Database size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">MariaDB / MySQL Databases</h3>
				<Badge tone="ok" dot>utf8mb4</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Auto-provisions a least-privilege database user bound to <code class="font-mono">127.0.0.1</code> — ready for WordPress, Laravel, or WooCommerce.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Create Database
		</button>
	</div>

	{#if panelStore.mariadb.databases.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<Database size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No MariaDB databases yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Create an isolated <code class="font-mono">utf8mb4</code> schema with a least-privilege application user bound to <code class="font-mono">127.0.0.1</code>.
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Create First Database
			</button>
		</div>
	{:else}
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="MariaDB databases" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Database &amp; Charset</th>
					<th>Assigned User</th>
					<th>Size / Tables</th>
					<th>Last Dump</th>
					<th class="text-right">Actions</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.mariadb.databases as db (db.id)}
					<tr>
						<th scope="row">
							<div class="font-mono text-xs font-semibold">{db.name}</div>
							<div class="font-mono text-[11px] font-normal" style="color: var(--text-muted);">
								{db.charset}
							</div>
						</th>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">{db.assignedUser}@127.0.0.1</td>
						<td class="font-mono text-xs">
							{db.sizeMb} MB <span style="color: var(--text-muted);">({db.tablesCount} tables)</span>
						</td>
						<td>
							<Badge tone="neutral">{db.lastBackup}</Badge>
						</td>
						<td>
							<div class="flex items-center justify-end gap-1.5">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									onclick={() => (explorerDb = db)}
								>
									<ExternalLink size={12} />
									Web DB Explorer
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									title="SQL Dump"
									aria-label={`Dump ${db.name}`}
									onclick={() => panelStore.dumpMariaDbDatabase(db.id)}
								>
									<Download size={14} />
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									aria-label={`Drop ${db.name}`}
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Drop MariaDB Database?',
											description:
												'Executes DROP DATABASE permanently, erasing all tables and application data.',
											target: `${db.name} (${db.sizeMb} MB · ${db.tablesCount} tables)`,
											consequence:
												'This action cannot be undone. Verify a fresh SQL dump exists before proceeding.',
											confirmLabel: 'Hold to Drop Database',
											mode: 'hold'
										});
										if (ok) panelStore.removeMariaDbDatabase(db.id);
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
	{/if}
</div>

<!-- Create Database Modal -->
<Modal
	open={addOpen}
	title="Create MariaDB Database"
	subtitle="Creates an isolated utf8mb4 database and least-privilege user."
	onclose={() => (addOpen = false)}
>
	<form id="add-mdb-form" class="space-y-4" onsubmit={handleCreate}>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Database Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				placeholder="wp_store_prod"
				class="vp-input w-full font-mono"
				bind:value={dbName}
			/>
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Database User (optional, auto-generated if empty)</span>
			<input
				type="text"
				placeholder="wp_store_usr"
				class="vp-input w-full font-mono"
				bind:value={dbUser}
			/>
		</label>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="add-mdb-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Create Database
		</button>
	{/snippet}
</Modal>

<!-- 1-Click Adminer / phpMyAdmin SSO Launch Preview -->
<Modal
	open={explorerDb !== null}
	title={explorerDb ? `Web DB Explorer SSO — ${explorerDb.name}` : 'Web DB Explorer'}
	subtitle="Short-lived ephemeral SSO session (Adminer / phpMyAdmin) — zero exposed public login URL."
	onclose={() => (explorerDb = null)}
>
	{#if explorerDb}
		<div class="space-y-4 text-xs">
			<div
				class="rounded-xl border p-4 space-y-2"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			>
				<div class="flex items-center gap-2 font-semibold">
					<ShieldCheck size={15} style="color: var(--ok);" />
					<span>Zero-Exposure Ephemeral DB Explorer</span>
				</div>
				<p style="color: var(--text-secondary);">
					Unlike cPanel/phpMyAdmin exposed at <code class="font-mono">/phpmyadmin</code> (constantly scanned by bots), vPanel proxies an isolated Adminer session authenticated only through your signed vPanel admin session.
				</p>
			</div>
			<div class="vp-card-subtle divide-y font-mono text-xs" style="border-color: var(--border-subtle);">
				<div class="flex justify-between p-3">
					<span style="color: var(--text-muted);">Database</span>
					<span>{explorerDb.name}</span>
				</div>
				<div class="flex justify-between p-3">
					<span style="color: var(--text-muted);">Scoped User</span>
					<span>{explorerDb.assignedUser}@127.0.0.1</span>
				</div>
				<div class="flex justify-between p-3">
					<span style="color: var(--text-muted);">SSO Token TTL</span>
					<span>15 minutes (single-use)</span>
				</div>
			</div>
		</div>
	{/if}
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (explorerDb = null)}>
			Close
		</button>
		<button
			type="button"
			class="vp-btn vp-btn-primary"
			onclick={async () => {
				const name = explorerDb?.name ?? 'database';
				explorerDb = null;
				toastStore.push(`Opened Table Browser for ${name}`, {
					description: 'Connected via isolated sidecar Unix socket.',
					tone: 'ok'
				});
				await goto(`/plugins/mariadb-db/browser?db=${encodeURIComponent(name)}`);
			}}
		>
			<ExternalLink size={13} />
			Launch Adminer SSO
		</button>
	{/snippet}
</Modal>
