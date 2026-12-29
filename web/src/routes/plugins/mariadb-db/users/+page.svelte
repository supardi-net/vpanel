<script lang="ts">
	import type { MariaDbUser } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { KeyRound, Plus, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let username = $state('');
	let database = $state(panelStore.mariadb.databases[0]?.name ?? 'wp_tokobagus');
	let host = $state<MariaDbUser['host']>('127.0.0.1');
	let privileges = $state<MariaDbUser['privileges']>('app-crud');

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!username.trim()) return;
		panelStore.addMariaDbUser({ username, host, database, privileges });
		username = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">MariaDB Users &amp; Least-Privilege Grants</h3>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Each application receives its own database-scoped account restricted to localhost (<code class="font-mono">127.0.0.1</code>).
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Add User
		</button>
	</div>

	{#if panelStore.mariadb.users.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<KeyRound size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No MariaDB users yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Provision least-privilege database users restricted to <code class="font-mono">127.0.0.1</code> or Unix socket.
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Add First User
			</button>
		</div>
	{:else}
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="MariaDB users" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Username</th>
					<th>Host Bind</th>
					<th>Database Scope</th>
					<th>Privileges</th>
					<th class="text-right">Action</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.mariadb.users as u (u.id)}
					<tr>
						<th scope="row" class="font-mono text-xs font-semibold">
							<span class="inline-flex items-center gap-1.5">
								<KeyRound size={12} style="color: var(--accent);" />
								{u.username}
							</span>
						</th>
						<td>
							<Badge tone={u.host === '%' ? 'warn' : 'ok'}>{u.host}</Badge>
						</td>
						<td class="font-mono text-xs">{u.database}</td>
						<td>
							<Badge tone="neutral">{u.privileges}</Badge>
						</td>
						<td class="text-right">
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label={`Remove ${u.username}`}
								onclick={async () => {
									const ok = await confirmStore.ask({
										title: 'Drop MariaDB User?',
										description:
											'Revokes all privileges and drops this MariaDB account immediately.',
										target: `${u.username}@${u.host} (${u.database})`,
										consequence:
											'Websites or apps authenticating with this user will lose database connectivity immediately.',
										confirmLabel: 'Hold to Drop User',
										mode: 'hold'
									});
									if (ok) panelStore.removeMariaDbUser(u.id);
								}}
							>
								<Trash2 size={14} />
							</button>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	{/if}
</div>

<Modal open={addOpen} title="Add MariaDB User" onclose={() => (addOpen = false)}>
	<form id="add-mdu-form" class="space-y-4" onsubmit={handleAdd}>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Username</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input type="text" required autofocus placeholder="shop_reader" class="vp-input w-full font-mono" bind:value={username} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Database</span>
				<select class="vp-input w-full font-mono" bind:value={database}>
					{#each panelStore.mariadb.databases as db (db.id)}
						<option value={db.name}>{db.name}</option>
					{/each}
				</select>
			</label>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Allowed Host</span>
				<select class="vp-input w-full font-mono" bind:value={host}>
					<option value="127.0.0.1">127.0.0.1 (Recommended)</option>
					<option value="localhost">localhost (Unix socket)</option>
					<option value="%">% (Remote — TLS required)</option>
				</select>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Grant Preset</span>
				<select class="vp-input w-full" bind:value={privileges}>
					<option value="app-crud">App CRUD (SELECT/INSERT/UPDATE/DELETE)</option>
					<option value="read-only">Read-Only Analytics</option>
					<option value="full-owner">Full Database Owner (DDL + DML)</option>
				</select>
			</label>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="add-mdu-form" class="vp-btn vp-btn-primary">Create User</button>
	{/snippet}
</Modal>
