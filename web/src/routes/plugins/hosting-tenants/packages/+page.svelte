<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Layers, Plus } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let diskQuotaGb = $state(15);
	let bandwidthGb = $state(300);
	let maxDomains = $state(5);
	let maxDatabases = $state(10);
	let maxMailboxes = $state(15);
	let cpuCoresLimit = $state(2);
	let ramLimitGb = $state(2);

	function handleCreate(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim()) return;
		panelStore.addHostingPackage({
			name: name.trim(),
			diskQuotaGb: Number(diskQuotaGb) || 15,
			bandwidthGb: Number(bandwidthGb) || 300,
			maxDomains: Number(maxDomains) || 5,
			maxDatabases: Number(maxDatabases) || 10,
			maxMailboxes: Number(maxMailboxes) || 15,
			cpuCoresLimit: Number(cpuCoresLimit) || 2,
			ramLimitGb: Number(ramLimitGb) || 2
		});
		name = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Layers size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">Reusable Hosting Packages / Plans</h3>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Define strict disk, bandwidth, database, mailbox, and cgroups CPU/RAM resource limits per tier.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Add Package
		</button>
	</div>

	<div class="grid gap-4 md:grid-cols-3">
		{#each panelStore.hosting.packages as pkg (pkg.id)}
			<article class="vp-card p-5 space-y-3">
				<div class="flex items-center justify-between gap-2">
					<h4 class="text-sm font-semibold">{pkg.name}</h4>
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
						<span>Domains / DBs / Mail</span>
						<span class="font-semibold">{pkg.maxDomains} / {pkg.maxDatabases} / {pkg.maxMailboxes}</span>
					</div>
					<div class="flex justify-between py-1.5">
						<span>cgroups v2 Cap</span>
						<span class="font-semibold">{pkg.cpuCoresLimit} vCPU · {pkg.ramLimitGb} GB</span>
					</div>
				</div>
			</article>
		{/each}
	</div>
</div>

<Modal open={addOpen} title="Create Hosting Package" onclose={() => (addOpen = false)}>
	<form id="add-pkg-form" class="space-y-4" onsubmit={handleCreate}>
		<label class="block space-y-1 text-xs font-medium">
			<span>Package Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus placeholder="WooCommerce Pro (50 GB)" class="vp-input w-full" bind:value={name} />
		</label>
		<div class="grid grid-cols-2 gap-3">
			<label class="block space-y-1 text-xs font-medium">
				<span>Disk Quota (GB)</span>
				<input type="number" min="1" class="vp-input w-full font-mono" bind:value={diskQuotaGb} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Bandwidth (GB/mo)</span>
				<input type="number" min="10" class="vp-input w-full font-mono" bind:value={bandwidthGb} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>CPU Cores Cap</span>
				<input type="number" min="1" max="32" class="vp-input w-full font-mono" bind:value={cpuCoresLimit} />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>RAM Cap (GB)</span>
				<input type="number" min="1" max="128" class="vp-input w-full font-mono" bind:value={ramLimitGb} />
			</label>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="add-pkg-form" class="vp-btn vp-btn-primary">Create Package</button>
	{/snippet}
</Modal>
