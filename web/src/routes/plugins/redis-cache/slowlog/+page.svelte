<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Activity, Clock } from '@lucide/svelte';

	const entries = $derived(panelStore.redis.slowlog);
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Activity size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">Redis Slowlog Inspector</h3>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Captures commands exceeding <code class="font-mono">10 ms</code> execution time. Avoid <code class="font-mono">KEYS *</code> in production—use <code class="font-mono">SCAN</code> instead.
			</p>
		</div>
		<Badge tone="neutral">{entries.length} captured</Badge>
	</div>

	<div class="vp-card overflow-hidden">
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		{#if entries.length === 0}
			<div class="flex flex-col items-center justify-center p-10 text-center">
				<Clock size={24} style="color: var(--ok);" />
				<p class="mt-2.5 text-sm font-semibold">No slow Redis commands recorded</p>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Commands exceeding 10 ms will automatically appear here.
				</p>
			</div>
		{:else}
		<div class="vp-table-wrapper" role="region" aria-label="Redis Slowlog" tabindex="0">
			<table class="vp-table">
				<thead>
					<tr>
						<th scope="col">Time</th>
						<th scope="col">Latency</th>
						<th scope="col">Command</th>
						<th scope="col">Client</th>
					</tr>
				</thead>
				<tbody>
					{#each entries as entry (entry.id)}
						<tr>
							<th scope="row" class="font-mono text-xs font-medium">
								<span class="inline-flex items-center gap-1.5">
									<Clock size={12} style="color: var(--text-muted);" />
									{entry.timestamp}
								</span>
							</th>
							<td>
								<Badge tone={entry.durationMs >= 20 ? 'warn' : 'ok'}>
									{entry.durationMs} ms
								</Badge>
							</td>
							<td class="font-mono text-xs">{entry.command}</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">
								{entry.client}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{/if}
	</div>
</div>
