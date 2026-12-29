<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { FileText } from '@lucide/svelte';

	let filter = $state<'ALL' | 'BAN' | 'UNBAN'>('ALL');

	const filteredLogs = $derived(
		filter === 'ALL'
			? panelStore.fail2ban.logs
			: panelStore.fail2ban.logs.filter((l) => l.action === filter)
	);
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<FileText size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">Fail2Ban Action Stream</h3>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Live audit trail of <code class="font-mono">/var/log/fail2ban.log</code> ban and unban triggers.
			</p>
		</div>
		<div class="flex items-center gap-1.5">
			{#each ['ALL', 'BAN', 'UNBAN'] as mode (mode)}
				<button
					type="button"
					class="vp-btn text-xs font-mono"
					style={filter === mode
						? 'background: var(--accent-soft); color: var(--accent); border-color: var(--accent-border);'
						: 'background: var(--bg-surface-subtle); color: var(--text-secondary);'}
					onclick={() => (filter = mode as 'ALL' | 'BAN' | 'UNBAN')}
				>
					{mode}
				</button>
			{/each}
		</div>
	</div>

	<div
		class="rounded-xl border p-4 font-mono text-xs space-y-2 overflow-x-auto"
		style="background: #0b0f17; color: #d8e1f0; border-color: var(--border-subtle);"
	>
		{#if filteredLogs.length === 0}
			<p class="py-4 text-center text-slate-400">No matching Fail2Ban events.</p>
		{:else}
			{#each filteredLogs as entry (entry.id)}
				<div class="flex flex-wrap items-center gap-3 leading-relaxed">
					<span class="text-slate-500">{entry.timestamp}</span>
					<Badge tone={entry.action === 'BAN' ? 'warn' : 'ok'}>{entry.action}</Badge>
					<span class="text-sky-300">[{entry.jail}]</span>
					<span class="font-semibold text-white">{entry.ip}</span>
				</div>
			{/each}
		{/if}
	</div>
</div>
