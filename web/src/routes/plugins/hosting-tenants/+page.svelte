<script lang="ts">
	import { goto } from '$app/navigation';
	import type { HostingTenant } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		CheckCircle2,
		ChevronRight,
		ExternalLink,
		Lock,
		Plus,
		Search,
		ShieldCheck,
		Trash2,
		Unlock,
		Users,
		XCircle
	} from '@lucide/svelte';

	let search = $state('');
	let filter = $state<'all' | 'active' | 'suspended' | 'reseller'>('all');

	let addOpen = $state(false);
	let username = $state('');
	let ownerEmail = $state('');
	let primaryDomain = $state('');
	let packageId = $state(panelStore.hosting.packages[0]?.id ?? 'pkg-starter');
	let isReseller = $state(false);
	let resellerMaxAccounts = $state(10);

	let suspendingTenant = $state<HostingTenant | null>(null);
	let suspendReason = $state('Overdue invoice');

	let portalPreviewTenant = $state<HostingTenant | null>(null);

	function getPkg(id: string) {
		return panelStore.hosting.packages.find((p) => p.id === id);
	}

	const filteredTenants = $derived.by(() => {
		const q = search.trim().toLowerCase();
		return panelStore.hosting.tenants.filter((t) => {
			if (filter === 'active' && t.status !== 'active') return false;
			if (filter === 'suspended' && t.status !== 'suspended') return false;
			if (filter === 'reseller' && !t.isReseller) return false;
			if (q && !`${t.username} ${t.primaryDomain} ${t.ownerEmail}`.toLowerCase().includes(q)) {
				return false;
			}
			return true;
		});
	});

	const totalDiskUsedGb = $derived(
		panelStore.hosting.tenants.reduce((sum, t) => sum + t.diskUsedGb, 0).toFixed(1)
	);

	async function handleCreate(e: SubmitEvent) {
		e.preventDefault();
		if (!username.trim() || !primaryDomain.trim()) return;
		const created = panelStore.addHostingTenant({
			username,
			ownerEmail,
			primaryDomain,
			packageId,
			isReseller,
			resellerMaxAccounts
		});
		username = '';
		ownerEmail = '';
		primaryDomain = '';
		isReseller = false;
		addOpen = false;
		if (created) {
			await goto(`/plugins/hosting-tenants/accounts/${encodeURIComponent(created.username)}`);
		}
	}

	function confirmSuspend(e: SubmitEvent) {
		e.preventDefault();
		if (!suspendingTenant) return;
		panelStore.suspendHostingTenant(suspendingTenant.id, suspendReason);
		suspendingTenant = null;
	}
</script>

<div class="space-y-5">
	<!-- WHM KPI Summary -->
	<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Total Accounts</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.hosting.tenants.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
				{panelStore.hosting.tenants.filter((t) => t.isReseller).length} Reseller(s)
			</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Active / Suspended</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{panelStore.hosting.tenants.filter((t) => t.status === 'active').length} /
				<span style="color: var(--warn);">
					{panelStore.hosting.tenants.filter((t) => t.status === 'suspended').length}
				</span>
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">cgroups v2 enforced</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Disk Used (Tenants)</p>
			<p class="mt-1 font-mono text-xl font-semibold">{totalDiskUsedGb} GB</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Per-user ext4/XFS quotas</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Hosting Packages</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.hosting.packages.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Feature Lists active</p>
		</div>
	</section>

	<!-- Header & Filter Bar -->
	<div class="vp-card p-5 space-y-4">
		<div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<Users size={16} style="color: var(--accent);" />
					<h3 class="text-sm font-semibold">Customer Hosting Accounts (Tenants)</h3>
					<Badge tone="ok" dot>cgroups v2 Isolated</Badge>
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Click any customer account to inspect disk/bandwidth/inode quotas, upgrade packages, manage addon domains, or create migration archives.
				</p>
			</div>
			<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Create Hosting Account
			</button>
		</div>

		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="relative flex-1 sm:max-w-xs">
				<Search
					size={13}
					class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					aria-label="Search customer accounts"
					placeholder="Search username, domain, email..."
					class="vp-input w-full pl-9 text-xs"
					bind:value={search}
				/>
			</div>

			<div
				class="inline-flex rounded-lg border p-0.5 text-xs"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			>
				{#each [
					{ id: 'all', label: 'All' },
					{ id: 'active', label: 'Active' },
					{ id: 'suspended', label: 'Suspended' },
					{ id: 'reseller', label: 'Resellers' }
				] as tab (tab.id)}
					<button
						type="button"
						class="rounded-md px-2.5 py-1 font-medium"
						style={filter === tab.id
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
						onclick={() => (filter = tab.id as typeof filter)}
					>
						{tab.label}
					</button>
				{/each}
			</div>
		</div>
	</div>

	<!-- Accounts Table -->
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="Hosting tenant accounts" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Account &amp; Domain</th>
					<th>Package &amp; Isolation</th>
					<th>Disk / Bandwidth</th>
					<th>Status</th>
					<th class="text-right">Actions</th>
				</tr>
			</thead>
			<tbody>
				{#each filteredTenants as tenant (tenant.id)}
					<tr>
						<th scope="row">
							<div class="flex items-center gap-2">
								<a
									href="/plugins/hosting-tenants/accounts/{encodeURIComponent(tenant.username)}"
									class="font-mono text-xs font-semibold hover:underline"
								>
									{tenant.username}
								</a>
								{#if tenant.isReseller}
									<Badge tone="accent">Reseller</Badge>
								{/if}
							</div>
							<div class="font-mono text-[11px] font-normal" style="color: var(--text-secondary);">
								{tenant.primaryDomain} · {tenant.ownerEmail}
							</div>
						</th>
						<td>
							<div class="text-xs font-medium">{getPkg(tenant.packageId)?.name ?? 'Custom'}</div>
							<div class="mt-0.5 inline-flex items-center gap-1 font-mono text-[10px]" style="color: var(--ok);">
								<ShieldCheck size={11} />
								{getPkg(tenant.packageId)?.cpuCoresLimit ?? 1} vCPU · {getPkg(tenant.packageId)?.ramLimitGb ?? 1} GB RAM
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
							{#if tenant.suspendReason}
								<div class="mt-0.5 text-[10px]" style="color: var(--danger);">
									{tenant.suspendReason}
								</div>
							{/if}
						</td>
						<td>
							<div class="flex items-center justify-end gap-1.5">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
									disabled={tenant.status !== 'active'}
									onclick={() => (portalPreviewTenant = tenant)}
								>
									<ExternalLink size={12} />
									cPanel SSO
								</button>
								<a
									href="/plugins/hosting-tenants/accounts/{encodeURIComponent(tenant.username)}"
									class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
								>
									Manage
									<ChevronRight size={12} />
								</a>
								{#if tenant.status === 'active'}
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										title="Suspend Account"
										aria-label={`Suspend ${tenant.username}`}
										onclick={() => {
											suspendingTenant = tenant;
											suspendReason = 'Overdue invoice';
										}}
									>
										<Lock size={14} style="color: var(--warn);" />
									</button>
								{:else}
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										title="Unsuspend Account"
										aria-label={`Unsuspend ${tenant.username}`}
										onclick={() => panelStore.unsuspendHostingTenant(tenant.id)}
									>
										<Unlock size={14} style="color: var(--ok);" />
									</button>
								{/if}
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									aria-label={`Terminate ${tenant.username}`}
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Terminate Customer Hosting Account?',
											description:
												'Permanently deletes this Linux tenant, its web files, PHP-FPM pool, databases, and email accounts.',
											target: `${tenant.username} (${tenant.primaryDomain})`,
											consequence:
												'This termination is irreversible and wipes all customer data from this node.',
											confirmLabel: 'Hold to Terminate Account',
											mode: 'hold'
										});
										if (ok) panelStore.removeHostingTenant(tenant.id);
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

<!-- Create Hosting Account Modal -->
<Modal
	open={addOpen}
	title="Provision Customer Hosting Account"
	subtitle="Creates an isolated Linux account, home quota, PHP-FPM pool, and cgroups v2 resource slice."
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
		<div
			class="rounded-xl border p-3.5 space-y-2.5"
			style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
		>
			<label class="flex items-center gap-2 text-xs font-medium cursor-pointer">
				<input type="checkbox" class="size-4 accent-indigo-500" bind:checked={isReseller} />
				<span>Enable Reseller Privileges (allow creating sub-accounts)</span>
			</label>
			{#if isReseller}
				<label class="block space-y-1 text-xs font-medium">
					<span>Max Reseller Sub-Accounts</span>
					<input type="number" min="2" max="200" class="vp-input w-32 font-mono" bind:value={resellerMaxAccounts} />
				</label>
			{/if}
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

<!-- Suspend Reason Modal -->
<Modal
	open={suspendingTenant !== null}
	title={suspendingTenant ? `Suspend Account — ${suspendingTenant.username}` : 'Suspend Account'}
	subtitle="Freezes web, PHP-FPM, SFTP, and outbound mail while preserving all data."
	onclose={() => (suspendingTenant = null)}
>
	<form id="suspend-tenant-form" class="space-y-4" onsubmit={confirmSuspend}>
		<div class="flex flex-wrap gap-1.5">
			{#each ['Overdue invoice', 'CPU / RAM abuse', 'Malware detected', 'Requested by customer'] as preset (preset)}
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-[11px]"
					onclick={() => (suspendReason = preset)}
				>
					{preset}
				</button>
			{/each}
		</div>
		<label class="block space-y-1 text-xs font-medium">
			<span>Suspension Reason (logged to Audit Trail)</span>
			<input type="text" required class="vp-input w-full" bind:value={suspendReason} />
		</label>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (suspendingTenant = null)}>
			Cancel
		</button>
		<button type="submit" form="suspend-tenant-form" class="vp-btn vp-btn-danger">
			Confirm Suspend
		</button>
	{/snippet}
</Modal>

<!-- Customer Portal Preview (Impersonated cPanel SSO View) -->
<Modal
	open={portalPreviewTenant !== null}
	title={portalPreviewTenant ? `Customer Portal SSO — ${portalPreviewTenant.username}` : 'Customer Portal'}
	subtitle={portalPreviewTenant
		? `Scoped customer view for ${portalPreviewTenant.primaryDomain} (${getPkg(portalPreviewTenant.packageId)?.name ?? 'Custom'})`
		: undefined}
	size="lg"
	onclose={() => (portalPreviewTenant = null)}
>
	{#if portalPreviewTenant}
		<div class="space-y-4 text-xs">
			<div
				class="rounded-xl border px-4 py-3 flex items-center justify-between gap-2"
				style="background: var(--accent-soft); border-color: var(--accent-border); color: var(--accent);"
			>
				<span class="font-semibold">
					Impersonation Preview — Customer sees ONLY their isolated resources under /home/{portalPreviewTenant.username}
				</span>
				<Badge tone="ok" dot>Scoped Token</Badge>
			</div>

			<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Disk Quota</p>
					<p class="mt-0.5 font-mono font-semibold">
						{portalPreviewTenant.diskUsedGb} / {getPkg(portalPreviewTenant.packageId)?.diskQuotaGb ?? 10} GB
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Domains</p>
					<p class="mt-0.5 font-mono font-semibold">
						{portalPreviewTenant.domainsCount} / {getPkg(portalPreviewTenant.packageId)?.maxDomains ?? 5}
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Databases</p>
					<p class="mt-0.5 font-mono font-semibold">
						{portalPreviewTenant.databasesCount} / {getPkg(portalPreviewTenant.packageId)?.maxDatabases ?? 5}
					</p>
				</div>
				<div class="vp-card-subtle p-3">
					<p class="text-[11px]" style="color: var(--text-muted);">Mailboxes</p>
					<p class="mt-0.5 font-mono font-semibold">
						{portalPreviewTenant.mailboxesCount} / {getPkg(portalPreviewTenant.packageId)?.maxMailboxes ?? 5}
					</p>
				</div>
			</div>

			<div class="space-y-2">
				<p class="text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-muted);">
					Customer Allowed Modules (Package Feature List)
				</p>
				<div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
					{#each [
						{ label: 'SSH / Terminal', ok: getPkg(portalPreviewTenant.packageId)?.features.sshAccess },
						{ label: 'WordPress Staging', ok: getPkg(portalPreviewTenant.packageId)?.features.wpStaging },
						{ label: 'Git Deploy Webhooks', ok: getPkg(portalPreviewTenant.packageId)?.features.gitWebhooks },
						{ label: 'Redis Object Cache', ok: getPkg(portalPreviewTenant.packageId)?.features.redisCache },
						{ label: 'Cron Jobs', ok: getPkg(portalPreviewTenant.packageId)?.features.cronJobs },
						{ label: 'Webmail SSO', ok: getPkg(portalPreviewTenant.packageId)?.features.webmailSso }
					] as feat (feat.label)}
						<div
							class="flex items-center gap-2 rounded-lg border px-3 py-2"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
						>
							{#if feat.ok}
								<CheckCircle2 size={13} style="color: var(--ok);" />
							{:else}
								<XCircle size={13} style="color: var(--text-muted);" />
							{/if}
							<span style={feat.ok ? '' : 'color: var(--text-muted);'}>{feat.label}</span>
						</div>
					{/each}
				</div>
			</div>
		</div>
	{/if}
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (portalPreviewTenant = null)}>
			Close Preview
		</button>
		{#if portalPreviewTenant}
			<a
				href="/portal?tenant={encodeURIComponent(portalPreviewTenant.username)}&impersonate=1"
				class="vp-btn vp-btn-primary"
				onclick={() => {
					panelStore.recordPortalLogin(portalPreviewTenant!.username, true);
					portalPreviewTenant = null;
				}}
			>
				<ExternalLink size={13} />
				Launch Live Customer Portal
			</a>
		{/if}
	{/snippet}
</Modal>
