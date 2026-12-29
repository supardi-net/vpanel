<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { ArrowUpCircle, Layers } from '@lucide/svelte';

	const stagedSites = $derived(panelStore.phpWp.sites.filter((s) => Boolean(s.stagingDomain)));
</script>

<div class="space-y-5">
	<div class="vp-card p-5">
		<div class="flex items-center gap-2">
			<Layers size={16} style="color: var(--accent);" />
			<h3 class="text-sm font-semibold">WordPress Staging Environments</h3>
		</div>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			Test plugin/theme updates safely on isolated staging clones, then push to production with automatic pre-push database snapshots.
		</p>
	</div>

	{#if stagedSites.length === 0}
		<div class="vp-card p-10 text-center text-xs" style="color: var(--text-muted);">
			No staging clones created yet. Click <strong>Clone Staging</strong> on any site in the Sites tab.
		</div>
	{:else}
		<div class="space-y-3">
			{#each stagedSites as site (site.id)}
				<article class="vp-card p-4 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
					<div>
						<div class="flex items-center gap-2">
							<span class="font-mono text-sm font-semibold">{site.stagingDomain}</span>
							<Badge tone="accent">Staging</Badge>
						</div>
						<p class="mt-1 font-mono text-xs" style="color: var(--text-secondary);">
							Target production: {site.domain} · PHP {site.phpVersion}
						</p>
					</div>
					<button
						type="button"
						class="vp-btn vp-btn-primary text-xs shrink-0"
						onclick={() => panelStore.pushWpStagingToProd(site.id)}
					>
						<ArrowUpCircle size={13} />
						Push Staging → Production
					</button>
				</article>
			{/each}
		</div>
	{/if}
</div>
