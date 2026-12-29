<script lang="ts">
	import { page } from '$app/state';
	import type { DnsRecord } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { ArrowLeft, Copy, Plus, Trash2 } from '@lucide/svelte';

	const zoneParam = $derived(decodeURIComponent(page.params.zone ?? ''));
	const zone = $derived(panelStore.powerdns.zones.find((z) => z.domain === zoneParam) ?? null);

	let addOpen = $state(false);
	let recType = $state<DnsRecord['type']>('A');
	let recName = $state('@');
	let recContent = $state('');
	let recTtl = $state(300);
	let recPriority = $state(10);

	function handleAddRecord(e: SubmitEvent) {
		e.preventDefault();
		if (!zone || !recName.trim() || !recContent.trim()) return;
		panelStore.addDnsRecord(zone.id, {
			type: recType,
			name: recName.trim(),
			content: recContent.trim(),
			ttl: Number(recTtl) || 300,
			priority: recType === 'MX' || recType === 'SRV' ? Number(recPriority) || 10 : undefined
		});
		recName = '';
		recContent = '';
		addOpen = false;
	}

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push(`${label} copied`, { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}
</script>

{#if !zone}
	<div class="vp-card p-10 text-center">
		<p class="text-sm font-semibold">DNS zone not found</p>
		<a href="/plugins/powerdns" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			Back to Zones
		</a>
	</div>
{:else}
	<div class="space-y-5">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="space-y-1">
				<div class="flex items-center gap-2 text-xs" style="color: var(--text-muted);">
					<a href="/plugins/powerdns" class="inline-flex items-center gap-1 hover:underline">
						<ArrowLeft size={13} />
						Zones
					</a>
					<span>/</span>
					<span class="font-mono" style="color: var(--text-primary);">{zone.domain}</span>
				</div>
				<div class="flex items-center gap-2">
					<h3 class="font-mono text-base font-semibold">{zone.domain}</h3>
					<Badge tone={zone.dnssecEnabled ? 'ok' : 'warn'} dot>
						{zone.dnssecEnabled ? 'DNSSEC Signed' : 'Unsigned'}
					</Badge>
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					class="vp-btn vp-btn-secondary"
					onclick={() =>
						panelStore.addDnsRecord(zone.id, {
							type: 'CAA',
							name: '@',
							content: '0 issue "letsencrypt.org"',
							ttl: 3600
						})}
				>
					+ Let’s Encrypt CAA
				</button>
				<button type="button" class="vp-btn vp-btn-primary" onclick={() => (addOpen = true)}>
					<Plus size={14} />
					Add Record
				</button>
			</div>
		</div>

		<!-- Records Table -->
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="DNS zone records" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Type</th>
						<th>Name</th>
						<th>Content / Target</th>
						<th>TTL</th>
						<th class="text-right">Action</th>
					</tr>
				</thead>
				<tbody>
					{#each zone.records as rec (rec.id)}
						<tr>
							<th scope="row">
								<Badge tone="accent">{rec.type}</Badge>
							</th>
							<td class="font-mono text-xs">{rec.name}</td>
							<td class="max-w-md truncate font-mono text-xs" style="color: var(--text-secondary);">
								{#if rec.priority !== undefined}
									<span class="mr-1.5 font-semibold" style="color: var(--text-primary);">
										{rec.priority}
									</span>
								{/if}
								{rec.content}
							</td>
							<td class="font-mono text-xs" style="color: var(--text-muted);">{rec.ttl}s</td>
							<td>
								<div class="flex justify-end">
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										aria-label="Delete record {rec.name}"
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Delete DNS Record?',
												description:
													'Removes this DNS record from the authoritative zone and increments the SOA serial.',
												target: `${rec.type} ${rec.name} → ${rec.content}`,
												confirmLabel: 'Delete Record'
											});
											if (ok) panelStore.removeDnsRecord(zone.id, rec.id);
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

		<!-- DS Record Quick Copy -->
		{#if zone.dnssecEnabled}
			<div class="vp-card space-y-2 p-4 text-xs">
				<div class="flex items-center justify-between">
					<span class="font-semibold">DNSSEC DS Record (Paste at your Domain Registrar)</span>
					<button
						type="button"
						class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
						onclick={() => void copyText(zone.dsRecord, 'DS Record')}
					>
						<Copy size={12} />
						Copy DS
					</button>
				</div>
				<code
					class="block overflow-x-auto rounded-lg px-3 py-2 font-mono text-[11px]"
					style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
				>
					{zone.dsRecord}
				</code>
			</div>
		{/if}
	</div>

	<Modal open={addOpen} title="Add DNS Record — {zone.domain}" onclose={() => (addOpen = false)}>
		<form id="add-dns-rec-form" onsubmit={handleAddRecord} class="space-y-4">
			<div class="grid grid-cols-2 gap-3">
				<label class="block space-y-1.5 text-xs font-medium">
					<span>Record Type</span>
					<select bind:value={recType} class="vp-input w-full font-mono">
						{#each ['A', 'AAAA', 'CNAME', 'MX', 'TXT', 'SRV', 'CAA', 'NS'] as kind (kind)}
							<option value={kind}>{kind}</option>
						{/each}
					</select>
				</label>
				<label class="block space-y-1.5 text-xs font-medium">
					<span>Name (@ for root)</span>
					<!-- svelte-ignore a11y_autofocus -->
					<input type="text" required autofocus bind:value={recName} placeholder="@ or api" class="vp-input w-full font-mono" />
				</label>
			</div>

			<label class="block space-y-1.5 text-xs font-medium">
				<span>Value / Target</span>
				<input
					type="text"
					required
					bind:value={recContent}
					placeholder={recType === 'A' ? panelStore.system.ipv4 : 'target.example.com.'}
					class="vp-input w-full font-mono"
				/>
			</label>

			<div class="grid grid-cols-2 gap-3">
				<label class="block space-y-1.5 text-xs font-medium">
					<span>TTL (seconds)</span>
					<input type="number" min="60" max="86400" bind:value={recTtl} class="vp-input w-full font-mono" />
				</label>
				{#if recType === 'MX' || recType === 'SRV'}
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Priority</span>
						<input type="number" min="0" max="65535" bind:value={recPriority} class="vp-input w-full font-mono" />
					</label>
				{/if}
			</div>
		</form>

		{#snippet footer()}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
				{t('common.cancel')}
			</button>
			<button type="submit" form="add-dns-rec-form" class="vp-btn vp-btn-primary">
				<Plus size={14} />
				Save Record
			</button>
		{/snippet}
	</Modal>
{/if}
