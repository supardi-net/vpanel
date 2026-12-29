<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Trash2 } from '@lucide/svelte';

	const reclaimableMb = $derived(
		panelStore.docker.images.filter((i) => !i.inUse).reduce((s, i) => s + i.sizeMb, 0) +
			panelStore.docker.volumes.filter((v) => !v.inUse).reduce((s, v) => s + v.sizeMb, 0)
	);
</script>

<div class="space-y-6">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Images & Persistent Volumes</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Reclaim disk space by pruning unused container images and orphaned volumes.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-danger self-start sm:self-auto"
			disabled={reclaimableMb === 0}
			onclick={() => panelStore.pruneDockerUnused()}
		>
			<Trash2 size={14} />
			Prune Unused ({reclaimableMb} MB)
		</button>
	</div>

	<div class="space-y-3">
		<h4 class="text-xs font-semibold tracking-wider uppercase" style="color: var(--text-muted);">
			Images ({panelStore.docker.images.length})
		</h4>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Docker images" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Repository</th>
						<th>Tag</th>
						<th>Size</th>
						<th>Status</th>
						<th>Created</th>
					</tr>
				</thead>
				<tbody>
					{#each panelStore.docker.images as img (img.id)}
						<tr>
							<th scope="row" class="font-mono text-xs">{img.repository}</th>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{img.tag}</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{img.sizeMb} MB</td>
							<td>
								<Badge tone={img.inUse ? 'ok' : 'warn'}>{img.inUse ? 'In Use' : 'Unused'}</Badge>
							</td>
							<td class="text-xs" style="color: var(--text-muted);">{img.createdAt}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</div>

	<div class="space-y-3">
		<h4 class="text-xs font-semibold tracking-wider uppercase" style="color: var(--text-muted);">
			Volumes ({panelStore.docker.volumes.length})
		</h4>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Docker volumes" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Volume Name</th>
						<th>Driver</th>
						<th>Size</th>
						<th>Status</th>
					</tr>
				</thead>
				<tbody>
					{#each panelStore.docker.volumes as vol (vol.name)}
						<tr>
							<th scope="row" class="font-mono text-xs">{vol.name}</th>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{vol.driver}</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{vol.sizeMb} MB</td>
							<td>
								<Badge tone={vol.inUse ? 'ok' : 'warn'}>{vol.inUse ? 'Mounted' : 'Orphaned'}</Badge>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</div>
</div>
