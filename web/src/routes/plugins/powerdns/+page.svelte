<script lang="ts">
	import { goto } from '$app/navigation';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { ChevronRight, Globe, Plus, ShieldCheck, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let domain = $state('');
	let template = $state<'web' | 'web-mail' | 'blank'>('web-mail');
	let dnssec = $state(true);

	const totalRecords = $derived(
		panelStore.powerdns.zones.reduce((sum, z) => sum + z.records.length, 0)
	);

	async function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!domain.trim()) return;
		const created = panelStore.addDnsZone({ domain, template, dnssec });
		domain = '';
		addOpen = false;
		if (created) {
			await goto(`/plugins/powerdns/zones/${encodeURIComponent(created.domain)}`);
		}
	}
</script>

<div class="space-y-5">
	<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Authoritative Zones</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.powerdns.zones.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">{panelStore.powerdns.config.primaryNs}</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Total Records</p>
			<p class="mt-1 font-mono text-xl font-semibold">{totalRecords}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">A / AAAA / MX / TXT / CAA</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">DNSSEC Signed</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{panelStore.powerdns.zones.filter((z) => z.dnssecEnabled).length} / {panelStore.powerdns.zones.length}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">ECDSA P-256</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">AXFR Policy</p>
			<p class="mt-1 font-mono text-xl font-semibold">Restricted</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
				{panelStore.powerdns.config.axfrAllowedIps.length} allowed IP(s)
			</p>
		</div>
	</section>

	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">DNS Zones</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Click any zone to manage DNS records, quick presets, and DNSSEC DS keys.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary self-start sm:self-auto" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Add DNS Zone
		</button>
	</div>

	{#if panelStore.powerdns.zones.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<Globe size={24} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No DNS zones yet</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Add First Zone
			</button>
		</div>
	{:else}
		<div class="space-y-3">
			{#each panelStore.powerdns.zones as z (z.id)}
				<article class="vp-card p-4">
					<div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
						<div class="space-y-1.5">
							<div class="flex flex-wrap items-center gap-2">
								<a
									href="/plugins/powerdns/zones/{encodeURIComponent(z.domain)}"
									class="font-mono text-sm font-semibold hover:underline"
								>
									{z.domain}
								</a>
								{#if z.dnssecEnabled}
									<Badge tone="ok" dot>DNSSEC Signed</Badge>
								{:else}
									<Badge tone="warn">Unsigned</Badge>
								{/if}
							</div>
							<div class="flex flex-wrap gap-x-4 font-mono text-xs" style="color: var(--text-secondary);">
								<span>{z.records.length} records</span>
								<span>SOA Serial: {z.serial}</span>
								<span class="inline-flex items-center gap-1">
									<ShieldCheck size={12} style="color: var(--ok);" />
									{panelStore.powerdns.config.primaryNs}
								</span>
							</div>
						</div>

						<div class="flex shrink-0 items-center gap-1.5">
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-2"
								style="color: var(--danger);"
								aria-label="Delete zone {z.domain}"
								onclick={async () => {
									const ok = await confirmStore.ask({
										title: 'Delete Authoritative DNS Zone?',
										description:
											'Permanently removes this DNS zone and all of its DNS records from PowerDNS.',
										target: `${z.domain} (${z.records.length} records)`,
										consequence:
											'All websites, APIs, and email routing relying on this authoritative zone will stop resolving.',
										confirmLabel: 'Hold to Delete Zone',
										mode: 'hold'
									});
									if (ok) panelStore.removeDnsZone(z.id);
								}}
							>
								<Trash2 size={14} />
							</button>
							<a
								href="/plugins/powerdns/zones/{encodeURIComponent(z.domain)}"
								class="vp-btn vp-btn-secondary"
							>
								<span>Edit Records</span>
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
	title="Add Authoritative DNS Zone"
	subtitle="Choose a starter template so beginners don't have to write A/MX/SPF records from scratch."
	onclose={() => (addOpen = false)}
>
	<form id="add-dns-zone-form" onsubmit={handleAdd} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Zone Domain</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={domain} placeholder="example.id" class="vp-input w-full font-mono" />
		</label>

		<label class="block space-y-1.5 text-xs font-medium">
			<span>Starter Record Template</span>
			<select bind:value={template} class="vp-input w-full">
				<option value="web-mail">Web + Mail (A, www, mail, MX, SPF)</option>
				<option value="web">Web Only (A @, CNAME www)</option>
				<option value="blank">Empty Zone (Advanced)</option>
			</select>
		</label>

		<label class="flex items-start gap-2.5 text-xs">
			<input type="checkbox" bind:checked={dnssec} class="mt-0.5 size-4 accent-indigo-500" />
			<span>
				<strong class="block font-medium">Enable DNSSEC Auto-Signing (ECDSA P-256)</strong>
				<span style="color: var(--text-secondary);">Cryptographically protects DNS responses against cache poisoning.</span>
			</span>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-dns-zone-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Create Zone
		</button>
	{/snippet}
</Modal>
