<script lang="ts">
	import type { AuditLogEntry } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Download, ScrollText, Search, ShieldCheck } from '@lucide/svelte';

	let search = $state('');
	let category = $state<'all' | AuditLogEntry['category']>('all');
	let statusFilter = $state<'all' | AuditLogEntry['status']>('all');

	const filteredLogs = $derived.by(() => {
		const q = search.trim().toLowerCase();
		return panelStore.auditLogs.filter((entry) => {
			if (category !== 'all' && entry.category !== category) return false;
			if (statusFilter !== 'all' && entry.status !== statusFilter) return false;
			if (q) {
				const text = `${entry.actor} ${entry.sourceIp} ${entry.action} ${entry.target} ${entry.category}`.toLowerCase();
				if (!text.includes(q)) return false;
			}
			return true;
		});
	});

	function exportLogs(format: 'json' | 'csv') {
		const rows = filteredLogs;
		let content = '';
		let mime = 'application/json';
		if (format === 'json') {
			content = JSON.stringify(rows, null, 2);
		} else {
			mime = 'text/csv';
			const header = 'timestamp,actor,source_ip,category,action,target,status';
			const body = rows.map(
				(r) =>
					`"${r.timestamp}","${r.actor}","${r.sourceIp}","${r.category}","${r.action.replace(/"/g, '""')}","${r.target.replace(/"/g, '""')}","${r.status}"`
			);
			content = [header, ...body].join('\n');
		}
		try {
			const blob = new Blob([content], { type: mime });
			const url = URL.createObjectURL(blob);
			const a = document.createElement('a');
			a.href = url;
			a.download = `vpanel-audit-${panelStore.system.hostname}.${format}`;
			a.click();
			URL.revokeObjectURL(url);
		} catch {
			// headless env fallback
		}
		toastStore.push(`Exported ${rows.length} audit log(s) as ${format.toUpperCase()}`, {
			tone: 'ok'
		});
	}
</script>

<div class="space-y-5">
	<section class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<ScrollText size={17} style="color: var(--accent);" />
				<h2 class="text-lg font-semibold tracking-tight">Immutable Audit Logs</h2>
				<Badge tone="ok" dot>Append-Only</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Complete compliance trail of logins, firewall edits, plugin updates, and service controls on <span class="font-mono">{panelStore.system.hostname}</span>.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2 shrink-0">
			<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => exportLogs('csv')}>
				<Download size={13} />
				Export CSV
			</button>
			<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => exportLogs('json')}>
				<Download size={13} />
				Export JSON
			</button>
		</div>
	</section>

	<!-- Filters -->
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div class="relative flex-1 sm:max-w-sm">
			<Search
				size={14}
				class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2"
				style="color: var(--text-muted);"
			/>
			<input
				type="search"
				aria-label="Search audit logs"
				placeholder="Search actor, IP, action, target..."
				class="vp-input w-full pl-9"
				bind:value={search}
			/>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<select aria-label="Filter category" class="vp-input text-xs" bind:value={category}>
				<option value="all">All Categories</option>
				<option value="auth">Auth</option>
				<option value="security">Security</option>
				<option value="plugin">Plugins</option>
				<option value="service">Services</option>
				<option value="system">System</option>
			</select>
			<select aria-label="Filter result" class="vp-input text-xs" bind:value={statusFilter}>
				<option value="all">All Results</option>
				<option value="ok">OK</option>
				<option value="warn">Warning</option>
				<option value="denied">Denied</option>
			</select>
		</div>
	</div>

	<!-- Audit Table -->
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="Global Audit Logs" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Timestamp</th>
					<th>Actor &amp; Source IP</th>
					<th>Category</th>
					<th>Action &amp; Target</th>
					<th>Result</th>
				</tr>
			</thead>
			<tbody>
				{#if panelStore.isSectionLoading('audit')}
					{#each [1, 2, 3, 4, 5] as row (row)}
						<tr aria-busy="true">
							<td colspan="5" class="py-3">
								<div class="flex items-center justify-between gap-4">
									<Skeleton class="h-4 w-32" />
									<Skeleton class="h-4 w-24" />
									<Skeleton class="h-4 w-56 flex-1" />
									<Skeleton class="h-5 w-14 rounded-full" />
								</div>
							</td>
						</tr>
					{/each}
				{:else if filteredLogs.length === 0}
					<tr>
						<td colspan="5" class="py-10 text-center text-xs" style="color: var(--text-muted);">
							No audit events match your filter.
						</td>
					</tr>
				{:else}
					{#each filteredLogs as entry (entry.id)}
						<tr>
							<th scope="row" class="font-mono text-xs font-medium whitespace-nowrap">
								{entry.timestamp}
							</th>
							<td>
								<div class="font-mono text-xs font-semibold">{entry.actor}</div>
								<div class="font-mono text-[11px]" style="color: var(--text-muted);">
									{entry.sourceIp}
								</div>
							</td>
							<td>
								<Badge tone="neutral">{entry.category}</Badge>
							</td>
							<td>
								<div class="text-xs font-medium">{entry.action}</div>
								<div class="font-mono text-[11px]" style="color: var(--text-secondary);">
									{entry.target}
								</div>
							</td>
							<td>
								<Badge
									tone={entry.status === 'ok'
										? 'ok'
										: entry.status === 'warn'
											? 'warn'
											: 'danger'}
									dot
								>
									{entry.status.toUpperCase()}
								</Badge>
							</td>
						</tr>
					{/each}
				{/if}
			</tbody>
		</table>
	</div>

	<div
		class="rounded-xl border px-4 py-3 flex items-center gap-2 text-xs"
		style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-secondary);"
	>
		<ShieldCheck size={15} style="color: var(--ok);" />
		<span>
			Showing {filteredLogs.length} of {panelStore.auditLogs.length} immutable audit records (forwardable to SIEM via <a href="/settings/notifications" class="underline">Alerts &amp; Webhooks</a>).
		</span>
	</div>
</div>
