<script lang="ts">
	import { updateLivePgRole } from '#lib/api/client';
	import type { PgRole } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { KeyRound, Plus, Save, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let password = $state('');
	let createDb = $state(false);
	let superuser = $state(false);
	let connectionLimit = $state(30);

	// Edit Role / Rotate Password modal
	let editingRole = $state<PgRole | null>(null);
	let editPassword = $state('');
	let editConnLimit = $state(30);
	let editCreateDb = $state(false);
	let savingRole = $state(false);

	function openEditRole(role: PgRole) {
		editingRole = role;
		editPassword = '';
		editConnLimit = role.connectionLimit;
		editCreateDb = role.createDb;
	}

	function generateEditPass() {
		const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%';
		editPassword = Array.from(
			{ length: 18 },
			() => chars[Math.floor(Math.random() * chars.length)]
		).join('');
	}

	async function handleSaveRole(e: SubmitEvent) {
		e.preventDefault();
		if (!editingRole) return;
		const pw = editPassword.trim();
		if (pw && pw.length < 8) {
			toastStore.push('Password must be at least 8 characters', { tone: 'warn' });
			return;
		}
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingRole = true;
			const res = await updateLivePgRole(
				panelStore.liveApiBase,
				editingRole.name,
				{
					password: pw || undefined,
					connectionLimit: Number(editConnLimit),
					createDb: editingRole.name === 'postgres' ? undefined : editCreateDb
				},
				panelStore.liveNodeId()
			);
			savingRole = false;
			if (!res.ok) {
				toastStore.push('Role update failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			editingRole = null;
			return;
		}
		const found = panelStore.postgres.roles.find((r) => r.id === editingRole?.id);
		if (found) {
			found.connectionLimit = Number(editConnLimit);
			if (found.name !== 'postgres') found.createDb = editCreateDb;
		}
		toastStore.push(`Updated PostgreSQL role '${editingRole.name}'`, {
			description: pw ? 'Password rotated with SCRAM-SHA-256.' : 'Privileges updated.',
			tone: 'ok'
		});
		editingRole = null;
	}

	function generatePass() {
		const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%';
		password = Array.from({ length: 18 }, () => chars[Math.floor(Math.random() * chars.length)]).join('');
	}

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim()) return;
		panelStore.addPgRole({ name, password, createDb, superuser, connectionLimit });
		name = '';
		password = '';
		createDb = false;
		superuser = false;
		addOpen = false;
	}
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">PostgreSQL Roles & Privileges</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Follows least-privilege defaults: non-superuser roles with SCRAM-SHA-256 and connection caps.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary self-start sm:self-auto" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Create Role
		</button>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="PostgreSQL roles" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Role Name</th>
					<th>Privileges</th>
					<th>Auth</th>
					<th>Conn Limit</th>
					<th class="text-right">Action</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.postgres.roles as role (role.id)}
					<tr>
						<th scope="row" class="font-mono text-xs">{role.name}</th>
						<td>
							<div class="flex flex-wrap gap-1.5">
								{#if role.superuser}
									<Badge tone="warn">SUPERUSER</Badge>
								{:else}
									<Badge tone="ok">Least Privilege</Badge>
								{/if}
								{#if role.createDb}
									<Badge tone="info">CREATEDB</Badge>
								{/if}
							</div>
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">{role.authMethod}</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							{role.connectionLimit < 0 ? 'Unlimited' : role.connectionLimit}
						</td>
						<td>
							<div class="flex justify-end gap-1">
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									aria-label="Edit password & limits for {role.name}"
									title="Change Password & Limits"
									onclick={() => openEditRole(role)}
								>
									<KeyRound size={14} />
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									disabled={role.name === 'postgres'}
									aria-label="Drop role {role.name}"
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Drop PostgreSQL Role?',
											description:
												'Permanently removes this database role and immediately revokes its authentication credentials.',
											target: role.name,
											consequence:
												'Any applications connecting with this PostgreSQL role will fail authentication immediately.',
											confirmLabel: 'Hold to Drop Role',
											mode: 'hold'
										});
										if (ok) panelStore.removePgRole(role.id);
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
</div>

<Modal open={addOpen} title="Create PostgreSQL Role" onclose={() => (addOpen = false)}>
	<form id="add-pg-role-form" onsubmit={handleAdd} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Role Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={name} placeholder="analytics_ro" class="vp-input w-full font-mono" />
		</label>

		<div class="space-y-1.5">
			<div class="flex items-center justify-between text-xs">
				<span class="font-medium">Password (SCRAM-SHA-256)</span>
				<button type="button" class="font-medium hover:underline" style="color: var(--accent);" onclick={generatePass}>
					Generate strong password
				</button>
			</div>
			<input type="text" required bind:value={password} class="vp-input w-full font-mono" />
		</div>

		<label class="block max-w-[12rem] space-y-1.5 text-xs font-medium">
			<span>Connection Limit</span>
			<input type="number" min="1" max="500" bind:value={connectionLimit} class="vp-input w-full font-mono" />
		</label>

		<div class="space-y-2 text-xs">
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={createDb} class="size-4 accent-indigo-500" />
				<span>Allow creating databases (CREATEDB)</span>
			</label>
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={superuser} class="size-4 accent-indigo-500" />
				<span>Superuser (not recommended for app workloads)</span>
			</label>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-pg-role-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Create Role
		</button>
	{/snippet}
</Modal>

<Modal
	open={editingRole !== null}
	title={editingRole ? `Update Role — ${editingRole.name}` : 'Update Role'}
	subtitle="Rotates SCRAM-SHA-256 password or adjusts connection caps via ALTER ROLE."
	onclose={() => (editingRole = null)}
>
	<form id="edit-pg-role-form" onsubmit={handleSaveRole} class="space-y-4">
		<div class="space-y-1.5">
			<div class="flex items-center justify-between text-xs">
				<span class="font-medium">New Password (leave blank to keep current)</span>
				<button
					type="button"
					class="font-medium hover:underline"
					style="color: var(--accent);"
					onclick={generateEditPass}
				>
					Generate strong
				</button>
			</div>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				autofocus
				bind:value={editPassword}
				placeholder="At least 8 characters"
				class="vp-input w-full font-mono"
			/>
		</div>

		<label class="block max-w-[14rem] space-y-1.5 text-xs font-medium">
			<span>Connection Limit (-1 = Unlimited)</span>
			<input type="number" min="-1" max="500" bind:value={editConnLimit} class="vp-input w-full font-mono" />
		</label>

		{#if editingRole && editingRole.name !== 'postgres'}
			<label class="flex items-center gap-2 text-xs">
				<input type="checkbox" bind:checked={editCreateDb} class="size-4 accent-indigo-500" />
				<span>Allow creating databases (CREATEDB)</span>
			</label>
		{/if}
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editingRole = null)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="edit-pg-role-form" class="vp-btn vp-btn-primary" disabled={savingRole}>
			<Save size={14} />
			{savingRole ? 'Saving…' : 'Save Changes'}
		</button>
	{/snippet}
</Modal>
