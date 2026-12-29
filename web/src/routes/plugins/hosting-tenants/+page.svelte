<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { ExternalLink, Lock, Plus, ShieldCheck, Trash2, Unlock, Users } from '@lucide/svelte';

	let addOpen = $state(false);
	let username = $state('');
	let ownerEmail = $state('');
	let primaryDomain = $state('');
	let packageId = $state(panelStore.hosting.packages[0]?.id ?? 'pkg-starter');

	function getPkg(id: string) {
		return panelStore.hosting.packages.find((p) => p.id === id);
	}

	function handleCreate(e: SubmitEvent) {
		e.preventDefault();
		if (!username.trim() || !primaryDomain.trim()) return;
		panelStore.addHostingTenant({ username, ownerEmail, primaryDomain, packageId });
		username = '';
		ownerEmail = '';
		primaryDomain = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Users size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">Customer Hosting Accounts (Tenants)</h3>
				<Badge tone="ok" dot>cgroups v2 Isolated</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Each customer account gets its own Linux UID, chrooted home directory, PHP-FPM pool, disk quota, and cgroups CPU/RAM cap (like WHM/cPanel without per-account fees).
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Create Hosting Account
		</button>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="Hosting tenant accounts" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Account &amp; Domain</th>
					<th>Package &amp; Isolation</th>
					<th>Disk &amp; Bandwidth</th>
					<th>Status</th>
					<th class="text-right">Actions</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.hosting.tenants as tenant (tenant.id)}
					<tr>
						<th scope="row">
							<div class="font-mono text-xs font-semibold">{tenant.username}</div>
							<div class="font-mono text-[11px] font-normal" style="color: var(--text-secondary);">
								{tenant.primaryDomain} · {tenant.ownerEmail}
							</div>
						</th>
						<td>
							<div class="text-xs font-medium">{getPkg(tenant.packageId)?.name ?? 'Custom'}</div>
							<div class="mt-0.5 inline-flex items-center gap-1 font-mono text-[10px]" style="color: var(--ok);">
								<ShieldCheck size={11} />
								{getPkg(tenant.packageId)?.cpuCoresLimit ?? 1} vCPU · {getPkg(tenant.packageId)?.ramLimitGb ?? 1} GB RAM cap
							</div>
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							<div>Disk: {tenant.diskUsedGb} / {getPkg(tenant.packageId)?.diskQuotaGb ?? 10} GB</div>
							<div class="text-[11px]" style="color: var(--text-muted);">
								BW: {tenant.bandwidthUsedGb} / {getPkg(tenant.packageId)?.bandwidthGb ?? 100} GB
							</div>
						</td>
						<td>
							<Badge tone={tenant.status === 'active' ? 'ok' : 'danger'} dot>
								{tenant.status === 'active' ? 'Active' : 'Suspended'}
							</Badge>
						</td>
						<td>
							<div class="flex items-center justify-end gap-1.5">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
									disabled={tenant.status !== 'active'}
									onclick={() =>
										toastStore.push(`Impersonating customer panel for ${tenant.username}`, {
											description: `Scoped SSO session for ${tenant.primaryDomain} (mock).`,
											tone: 'info'
										})}
								>
									<ExternalLink size={12} />
									cPanel SSO
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									title={tenant.status === 'active' ? 'Suspend Account' : 'Unsuspend Account'}
									aria-label={`Suspend or unsuspend ${tenant.username}`}
									onclick={() => panelStore.toggleHostingTenantStatus(tenant.id)}
								>
									{#if tenant.status === 'active'}
										<Lock size={14} style="color: var(--warn);" />
									{:else}
										<Unlock size={14} style="color: var(--ok);" />
									{/if}
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									aria-label={`Terminate ${tenant.username}`}
									onclick={() => panelStore.removeHostingTenant(tenant.id)}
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

<Modal
	open={addOpen}
	title="Provision Customer Hosting Account"
	subtitle="Creates an isolated Linux account, home quota, and cgroups v2 resource slice."
	onclose={() => (addOpen = false)}
>
	<form id="add-tenant-form" class="space-y-4" onsubmit={handleCreate}>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Account Username</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					placeholder="client_studio"
					class="vp-input w-full font-mono"
					bind:value={username}
				/>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Primary Domain</span>
				<input
					type="text"
					required
					placeholder="clientstudio.id"
					class="vp-input w-full font-mono"
					bind:value={primaryDomain}
				/>
			</label>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Customer Email</span>
				<input
					type="email"
					placeholder="owner@clientstudio.id"
					class="vp-input w-full"
					bind:value={ownerEmail}
				/>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Hosting Package</span>
				<select class="vp-input w-full" bind:value={packageId}>
					{#each panelStore.hosting.packages as pkg (pkg.id)}
						<option value={pkg.id}>{pkg.name}</option>
					{/each}
				</select>
			</label>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="add-tenant-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Provision Account
		</button>
	{/snippet}
</Modal>
