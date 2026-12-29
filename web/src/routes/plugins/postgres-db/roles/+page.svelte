<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Plus, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let password = $state('');
	let createDb = $state(false);
	let superuser = $state(false);
	let connectionLimit = $state(30);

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
							<div class="flex justify-end">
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
