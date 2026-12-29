<script lang="ts">
	import { panelStore } from '#lib/stores/panel.svelte';

	let category = $state<'all' | 'access' | 'waf' | 'error'>('all');

	const filtered = $derived(
		category === 'all'
			? panelStore.nginx.logs
			: panelStore.nginx.logs.filter((l) => l.category === category)
	);
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Nginx Access & WAF Logs</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Monitor HTTP requests, rate-limit triggers (429), and WAF-blocked probes (403).
			</p>
		</div>
		<div
			class="inline-flex rounded-lg border p-0.5 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
		>
			{#each ['all', 'access', 'waf', 'error'] as tab (tab)}
				<button
					type="button"
					onclick={() => (category = tab as typeof category)}
					class="rounded-md px-2.5 py-1.5 font-mono font-medium uppercase"
					style={category === tab
						? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
						: 'color: var(--text-secondary);'}
				>
					{tab}
				</button>
			{/each}
		</div>
	</div>

	<div
		class="rounded-xl border p-4 font-mono text-xs leading-relaxed"
		style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
	>
		{#each filtered as entry (entry.id)}
			<div class="flex flex-wrap items-center gap-x-3 gap-y-0.5 py-1">
				<span class="text-zinc-500">{entry.timestamp}</span>
				<span
					class={[
						'font-semibold',
						entry.status >= 400 ? 'text-amber-400' : 'text-emerald-400'
					]}
				>
					{entry.status}
				</span>
				<span class="text-sky-400">{entry.domain}</span>
				<span class="text-zinc-200">{entry.method} {entry.path}</span>
				<span class="text-zinc-500">({entry.ip})</span>
				{#if entry.note}
					<span class="text-rose-400">— {entry.note}</span>
				{/if}
			</div>
		{/each}
	</div>
</div>
