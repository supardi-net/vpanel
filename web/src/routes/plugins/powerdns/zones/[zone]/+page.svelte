<script lang="ts">
	import { page } from '$app/state';
	import {
		exportLiveDnsZone,
		queryLiveDnsRecord,
		updateLiveDnsRecord
	} from '#lib/api/client';
	import type { DnsRecord } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { ArrowLeft, Copy, Download, Pencil, Plus, Save, Search, Trash2 } from '@lucide/svelte';

	const zoneParam = $derived(decodeURIComponent(page.params.zone ?? ''));
	const zone = $derived(panelStore.powerdns.zones.find((z) => z.domain === zoneParam) ?? null);

	let addOpen = $state(false);
	let recType = $state<DnsRecord['type']>('A');
	let recName = $state('@');
	let recContent = $state('');
	let recTtl = $state(300);
	let recPriority = $state(10);

	// Edit Record Modal
	let editingRec = $state<DnsRecord | null>(null);
	let editType = $state<DnsRecord['type']>('A');
	let editName = $state('@');
	let editContent = $state('');
	let editTtl = $state(300);
	let editPriority = $state(10);
	let savingEdit = $state(false);

	// Live `dig` Query Tester
	let digHost = $state('');
	let digType = $state<DnsRecord['type']>('A');
	let digLoading = $state(false);
	let digResult = $state<{ server: string; answers: string[]; message?: string } | null>(null);

	function openEditRecord(rec: DnsRecord) {
		editingRec = rec;
		editType = rec.type;
		editName = rec.name;
		editContent = rec.content;
		editTtl = rec.ttl;
		editPriority = rec.priority ?? 10;
	}

	async function handleUpdateRecord(e: SubmitEvent) {
		e.preventDefault();
		if (!zone || !editingRec || !editName.trim() || !editContent.trim()) return;
		const payload: Omit<DnsRecord, 'id'> = {
			type: editType,
			name: editName.trim(),
			content: editContent.trim(),
			ttl: Number(editTtl) || 300,
			priority: editType === 'MX' || editType === 'SRV' ? Number(editPriority) || 10 : undefined
		};
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingEdit = true;
			const res = await updateLiveDnsRecord(
				panelStore.liveApiBase,
				zone.id,
				editingRec.id,
				payload,
				panelStore.liveNodeId()
			);
			savingEdit = false;
			if (!res.ok) {
				toastStore.push('DNS update rejected', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(`Updated ${payload.type} ${payload.name}`, { tone: 'ok' });
			editingRec = null;
			return;
		}
		const target = zone.records.find((r) => r.id === editingRec?.id);
		if (target) {
			Object.assign(target, payload);
		}
		toastStore.push(`Updated ${payload.type} ${payload.name}`, { tone: 'ok' });
		editingRec = null;
	}

	async function handleExportZone() {
		if (!zone) return;
		let content = `; Zone export for ${zone.domain}\n$ORIGIN ${zone.domain}.\n`;
		let filename = `db.${zone.domain}.zone`;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await exportLiveDnsZone(
				panelStore.liveApiBase,
				zone.id,
				panelStore.liveNodeId()
			);
			if (res.ok && res.content) {
				content = res.content;
				if (res.filename) filename = res.filename;
			}
		} else {
			for (const r of zone.records) {
				content += `${r.name}\t${r.ttl}\tIN\t${r.type}\t${r.priority !== undefined ? `${r.priority} ` : ''}${r.content}\n`;
			}
		}
		const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
		const url = URL.createObjectURL(blob);
		const a = document.createElement('a');
		a.href = url;
		a.download = filename;
		a.click();
		URL.revokeObjectURL(url);
		toastStore.push(`Exported ${filename}`, { tone: 'ok' });
	}

	async function handleRunDig(e: SubmitEvent) {
		e.preventDefault();
		if (!zone) return;
		const q = digHost.trim()
			? digHost.trim().endsWith(zone.domain)
				? digHost.trim()
				: `${digHost.trim()}.${zone.domain}`
			: zone.domain;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			digLoading = true;
			const res = await queryLiveDnsRecord(
				panelStore.liveApiBase,
				q,
				digType,
				panelStore.liveNodeId()
			);
			digLoading = false;
			digResult = {
				server: res.server ?? '127.0.0.1:5353',
				answers: res.answers,
				message: res.message
			};
			return;
		}
		const label = q === zone.domain ? '@' : q.replace(`.${zone.domain}`, '');
		const matches = zone.records
			.filter((r) => r.type === digType && (r.name === label || r.name === q))
			.map((r) => (r.priority !== undefined ? `${r.priority} ${r.content}` : r.content));
		digResult = { server: 'mock-authoritative', answers: matches };
	}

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
					onclick={() => void handleExportZone()}
				>
					<Download size={14} />
					Export .zone
				</button>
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
								<div class="flex justify-end gap-1">
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label="Edit record {rec.name}"
										title="Edit Record"
										onclick={() => openEditRecord(rec)}
									>
										<Pencil size={14} />
									</button>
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

		<!-- Live Authoritative dig Query Tester -->
		<section class="vp-card space-y-3 p-4 text-xs">
			<div>
				<h4 class="font-semibold">Live Authoritative DNS Lookup (dig)</h4>
				<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
					Queries the live local BIND9 authoritative daemon directly to verify zone propagation.
				</p>
			</div>
			<form onsubmit={handleRunDig} class="flex flex-wrap items-center gap-2">
				<input
					type="text"
					bind:value={digHost}
					placeholder="Subdomain (blank = {zone.domain})"
					class="vp-input w-56 font-mono text-xs"
				/>
				<select bind:value={digType} class="vp-input w-24 font-mono text-xs">
					{#each ['A', 'AAAA', 'CNAME', 'MX', 'TXT', 'NS', 'CAA', 'SRV'] as kind (kind)}
						<option value={kind}>{kind}</option>
					{/each}
				</select>
				<button type="submit" class="vp-btn vp-btn-secondary text-xs" disabled={digLoading}>
					<Search size={13} />
					{digLoading ? 'Querying…' : 'Run dig'}
				</button>
			</form>
			{#if digResult}
				<div
					class="rounded-lg border p-3 font-mono text-[11px]"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				>
					<p style="color: var(--text-muted);">Server: {digResult.server}</p>
					{#if digResult.answers.length > 0}
						<ul class="mt-1 space-y-0.5">
							{#each digResult.answers as ans, idx (idx)}
								<li style="color: var(--ok);">{ans}</li>
							{/each}
						</ul>
					{:else}
						<p class="mt-1" style="color: var(--warn);">
							{digResult.message || 'NXDOMAIN / No matching records returned.'}
						</p>
					{/if}
				</div>
			{/if}
		</section>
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

	<!-- Edit DNS Record Modal -->
	<Modal open={editingRec !== null} title="Edit DNS Record — {zone.domain}" onclose={() => (editingRec = null)}>
		<form id="edit-dns-rec-form" onsubmit={handleUpdateRecord} class="space-y-4">
			<div class="grid grid-cols-2 gap-3">
				<label class="block space-y-1.5 text-xs font-medium">
					<span>Record Type</span>
					<select bind:value={editType} class="vp-input w-full font-mono">
						{#each ['A', 'AAAA', 'CNAME', 'MX', 'TXT', 'SRV', 'CAA', 'NS'] as kind (kind)}
							<option value={kind}>{kind}</option>
						{/each}
					</select>
				</label>
				<label class="block space-y-1.5 text-xs font-medium">
					<span>Name (@ for root)</span>
					<!-- svelte-ignore a11y_autofocus -->
					<input type="text" required autofocus bind:value={editName} class="vp-input w-full font-mono" />
				</label>
			</div>

			<label class="block space-y-1.5 text-xs font-medium">
				<span>Value / Target</span>
				<input type="text" required bind:value={editContent} class="vp-input w-full font-mono" />
			</label>

			<div class="grid grid-cols-2 gap-3">
				<label class="block space-y-1.5 text-xs font-medium">
					<span>TTL (seconds)</span>
					<input type="number" min="60" max="86400" bind:value={editTtl} class="vp-input w-full font-mono" />
				</label>
				{#if editType === 'MX' || editType === 'SRV'}
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Priority</span>
						<input type="number" min="0" max="65535" bind:value={editPriority} class="vp-input w-full font-mono" />
					</label>
				{/if}
			</div>
		</form>
		{#snippet footer()}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editingRec = null)}>
				{t('common.cancel')}
			</button>
			<button type="submit" form="edit-dns-rec-form" class="vp-btn vp-btn-primary" disabled={savingEdit}>
				<Save size={14} />
				{savingEdit ? 'Validating…' : 'Update Record'}
			</button>
		{/snippet}
	</Modal>
{/if}
