<script lang="ts">
	import type { HostingPackage, HostingPackageFeatures } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { CheckCircle2, Layers, Plus, SlidersHorizontal, Trash2, XCircle } from '@lucide/svelte';

	let modalOpen = $state(false);
	let editingId = $state<string | null>(null);
	let name = $state('');
	let diskQuotaGb = $state(15);
	let bandwidthGb = $state(300);
	let maxInodes = $state(250000);
	let maxDomains = $state(5);
	let maxDatabases = $state(10);
	let maxMailboxes = $state(15);
	let cpuCoresLimit = $state(2);
	let ramLimitGb = $state(2);
	let features = $state<HostingPackageFeatures>({
		sshAccess: true,
		wpStaging: true,
		gitWebhooks: true,
		redisCache: false,
		cronJobs: true,
		webmailSso: true
	});

	function openCreate() {
		editingId = null;
		name = '';
		diskQuotaGb = 15;
		bandwidthGb = 300;
		maxInodes = 250000;
		maxDomains = 5;
		maxDatabases = 10;
		maxMailboxes = 15;
		cpuCoresLimit = 2;
		ramLimitGb = 2;
		features = {
			sshAccess: true,
			wpStaging: true,
			gitWebhooks: true,
			redisCache: false,
			cronJobs: true,
			webmailSso: true
		};
		modalOpen = true;
	}

	function openEdit(pkg: HostingPackage) {
		editingId = pkg.id;
		name = pkg.name;
		diskQuotaGb = pkg.diskQuotaGb;
		bandwidthGb = pkg.bandwidthGb;
		maxInodes = pkg.maxInodes;
		maxDomains = pkg.maxDomains;
		maxDatabases = pkg.maxDatabases;
		maxMailboxes = pkg.maxMailboxes;
		cpuCoresLimit = pkg.cpuCoresLimit;
		ramLimitGb = pkg.ramLimitGb;
		features = { ...pkg.features };
		modalOpen = true;
	}

	function handleSubmit(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim()) return;
		const payload: Omit<HostingPackage, 'id'> = {
			name: name.trim(),
			diskQuotaGb: Number(diskQuotaGb) || 15,
			bandwidthGb: Number(bandwidthGb) || 300,
			maxInodes: Number(maxInodes) || 250000,
			maxDomains: Number(maxDomains) || 5,
			maxDatabases: Number(maxDatabases) || 10,
			maxMailboxes: Number(maxMailboxes) || 15,
			cpuCoresLimit: Number(cpuCoresLimit) || 2,
			ramLimitGb: Number(ramLimitGb) || 2,
			features: { ...features }
		};
		if (editingId) {
			panelStore.updateHostingPackage(editingId, payload);
		} else {
			panelStore.addHostingPackage(payload);
		}
		modalOpen = false;
	}

	function tenantCountFor(pkgId: string): number {
		return panelStore.hosting.tenants.filter((t) => t.packageId === pkgId).length;
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Layers size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">Hosting Packages &amp; Feature Lists</h3>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Define strict disk, bandwidth, inode, cgroups v2 CPU/RAM caps, and allowed feature modules per customer tier.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={openCreate}>
			<Plus size={14} />
			Add Package
		</button>
	</div>

	<div class="grid gap-4 md:grid-cols-3">
		{#each panelStore.hosting.packages as pkg (pkg.id)}
			<article class="vp-card p-5 flex flex-col justify-between gap-4">
				<div class="space-y-3">
					<div class="flex items-start justify-between gap-2">
						<div>
							<h4 class="text-sm font-semibold">{pkg.name}</h4>
							<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
								{tenantCountFor(pkg.id)} active account(s)
							</p>
						</div>
						<Badge tone="accent">{pkg.diskQuotaGb} GB</Badge>
					</div>

					<div
						class="divide-y font-mono text-xs"
						style="border-color: var(--border-subtle); color: var(--text-secondary);"
					>
						<div class="flex justify-between py-1.5">
							<span>Bandwidth</span>
							<span class="font-semibold">{pkg.bandwidthGb} GB / mo</span>
						</div>
						<div class="flex justify-between py-1.5">
							<span>Inodes Cap</span>
							<span class="font-semibold">{pkg.maxInodes.toLocaleString()}</span>
						</div>
						<div class="flex justify-between py-1.5">
							<span>Domains / DBs / Mail</span>
							<span class="font-semibold">{pkg.maxDomains} / {pkg.maxDatabases} / {pkg.maxMailboxes}</span>
						</div>
						<div class="flex justify-between py-1.5">
							<span>cgroups v2 Cap</span>
							<span class="font-semibold">{pkg.cpuCoresLimit} vCPU · {pkg.ramLimitGb} GB</span>
						</div>
					</div>

					<!-- Feature List Summary -->
					<div class="grid grid-cols-2 gap-1.5 pt-1 text-[11px]">
						{#each [
							{ label: 'SSH Access', ok: pkg.features.sshAccess },
							{ label: 'WP Staging', ok: pkg.features.wpStaging },
							{ label: 'Git Webhooks', ok: pkg.features.gitWebhooks },
							{ label: 'Redis Cache', ok: pkg.features.redisCache },
							{ label: 'Cron Jobs', ok: pkg.features.cronJobs },
							{ label: 'Webmail SSO', ok: pkg.features.webmailSso }
						] as feat (feat.label)}
							<span class="inline-flex items-center gap-1" style={feat.ok ? '' : 'color: var(--text-muted);'}>
								{#if feat.ok}
									<CheckCircle2 size={11} style="color: var(--ok);" />
								{:else}
									<XCircle size={11} style="color: var(--text-muted);" />
								{/if}
								{feat.label}
							</span>
						{/each}
					</div>
				</div>

				<div class="flex items-center justify-between border-t pt-3" style="border-color: var(--border-subtle);">
					<button
						type="button"
						class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
						onclick={() => openEdit(pkg)}
					>
						<SlidersHorizontal size={12} />
						Edit &amp; Features
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-ghost p-1.5"
						style="color: var(--danger);"
						aria-label={`Delete ${pkg.name}`}
						onclick={async () => {
							const ok = await confirmStore.ask({
								title: 'Delete Hosting Package?',
								description:
									'Permanently removes this hosting plan template and its resource quota definition.',
								target: `${pkg.name} (${pkg.diskQuotaGb} GB / ${pkg.bandwidthGb} GB)`,
								consequence:
									'New WHMCS/billing provisioning calls referencing this package ID will fail.',
								confirmLabel: 'Hold to Delete Package',
								mode: 'hold'
							});
							if (ok) panelStore.removeHostingPackage(pkg.id);
						}}
					>
						<Trash2 size={14} />
					</button>
				</div>
			</article>
		{/each}
	</div>
</div>

<Modal
	open={modalOpen}
	title={editingId ? `Edit Package — ${name}` : 'Create Hosting Package'}
	subtitle="Configure resource quotas and the Feature List granted to accounts on this plan."
	size="lg"
	onclose={() => (modalOpen = false)}
>
	<form id="pkg-form" class="space-y-4" onsubmit={handleSubmit}>
		<label class="block space-y-1 text-xs font-medium">
			<span>Package Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				placeholder="WooCommerce Pro (50 GB)"
				class="vp-input w-full"
				bind:value={name}
			/>
		</label>

		<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
			<label class="block space-y-1 text-xs font-medium">
				<span>Disk (GB)</span>
				<input type="number" min="1" class="vp-input w-full font-mono" bind:value={diskQuotaGb} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Bandwidth (GB)</span>
				<input type="number" min="10" class="vp-input w-full font-mono" bind:value={bandwidthGb} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Max Inodes</span>
				<input type="number" min="10000" step="10000" class="vp-input w-full font-mono" bind:value={maxInodes} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Max Domains</span>
				<input type="number" min="1" class="vp-input w-full font-mono" bind:value={maxDomains} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Max DBs</span>
				<input type="number" min="1" class="vp-input w-full font-mono" bind:value={maxDatabases} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Max Mailboxes</span>
				<input type="number" min="1" class="vp-input w-full font-mono" bind:value={maxMailboxes} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>CPU Cap (vCPU)</span>
				<input type="number" min="1" max="32" class="vp-input w-full font-mono" bind:value={cpuCoresLimit} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>RAM Cap (GB)</span>
				<input type="number" min="1" max="128" class="vp-input w-full font-mono" bind:value={ramLimitGb} />
			</label>
		</div>

		<div class="space-y-2">
			<span class="block text-xs font-medium">Package Feature List (WHM Controls)</span>
			<div class="grid gap-2 sm:grid-cols-3 text-xs">
				<label class="flex items-center gap-2 rounded-lg border px-3 py-2 cursor-pointer" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
					<input type="checkbox" class="size-3.5 accent-indigo-500" bind:checked={features.sshAccess} />
					<span>SSH / SFTP Access</span>
				</label>
				<label class="flex items-center gap-2 rounded-lg border px-3 py-2 cursor-pointer" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
					<input type="checkbox" class="size-3.5 accent-indigo-500" bind:checked={features.wpStaging} />
					<span>WordPress Staging</span>
				</label>
				<label class="flex items-center gap-2 rounded-lg border px-3 py-2 cursor-pointer" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
					<input type="checkbox" class="size-3.5 accent-indigo-500" bind:checked={features.gitWebhooks} />
					<span>Git Auto-Deploy</span>
				</label>
				<label class="flex items-center gap-2 rounded-lg border px-3 py-2 cursor-pointer" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
					<input type="checkbox" class="size-3.5 accent-indigo-500" bind:checked={features.redisCache} />
					<span>Redis Object Cache</span>
				</label>
				<label class="flex items-center gap-2 rounded-lg border px-3 py-2 cursor-pointer" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
					<input type="checkbox" class="size-3.5 accent-indigo-500" bind:checked={features.cronJobs} />
					<span>Cron Jobs</span>
				</label>
				<label class="flex items-center gap-2 rounded-lg border px-3 py-2 cursor-pointer" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
					<input type="checkbox" class="size-3.5 accent-indigo-500" bind:checked={features.webmailSso} />
					<span>Webmail SSO</span>
				</label>
			</div>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (modalOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="pkg-form" class="vp-btn vp-btn-primary">
			{editingId ? 'Save Package Changes' : 'Create Package'}
		</button>
	{/snippet}
</Modal>
