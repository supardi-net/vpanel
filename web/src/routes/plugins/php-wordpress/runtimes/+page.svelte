<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Cpu } from '@lucide/svelte';

	const runtimes = $derived(panelStore.phpWp.runtimes);
</script>

<div class="space-y-5">
	<div class="vp-card p-5">
		<div class="flex items-center gap-2">
			<Cpu size={16} style="color: var(--accent);" />
			<h3 class="text-sm font-semibold">Multi-Version PHP-FPM Runtimes</h3>
		</div>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			Run PHP 8.2, 8.3, and 8.4 side-by-side with isolated per-site FPM pools, OPcache JIT, and safe upload/memory ceilings.
		</p>
	</div>

	<div class="grid gap-4 md:grid-cols-3">
		{#each runtimes as rt (rt.version)}
			<article class="vp-card p-5 space-y-4">
				<div class="flex items-center justify-between">
					<span class="font-mono text-base font-semibold">PHP {rt.version}</span>
					<Badge tone={rt.installed ? 'ok' : 'neutral'} dot>
						{rt.installed ? `${rt.activePools} active pool(s)` : 'Available'}
					</Badge>
				</div>

				<div class="space-y-2.5 text-xs">
					<label class="flex items-center justify-between gap-2">
						<span style="color: var(--text-secondary);">memory_limit</span>
						<select
							class="vp-input w-28 py-1 font-mono text-xs"
							value={rt.memoryLimitMb}
							onchange={(e) =>
								panelStore.updatePhpRuntime(rt.version, {
									memoryLimitMb: Number((e.currentTarget as HTMLSelectElement).value)
								})}
						>
							<option value={128}>128 MB</option>
							<option value={256}>256 MB</option>
							<option value={512}>512 MB</option>
							<option value={1024}>1024 MB</option>
						</select>
					</label>

					<label class="flex items-center justify-between gap-2">
						<span style="color: var(--text-secondary);">upload_max_filesize</span>
						<select
							class="vp-input w-28 py-1 font-mono text-xs"
							value={rt.uploadMaxMb}
							onchange={(e) =>
								panelStore.updatePhpRuntime(rt.version, {
									uploadMaxMb: Number((e.currentTarget as HTMLSelectElement).value)
								})}
						>
							<option value={32}>32 MB</option>
							<option value={64}>64 MB</option>
							<option value={128}>128 MB</option>
							<option value={256}>256 MB</option>
						</select>
					</label>

					<div class="flex items-center justify-between pt-1">
						<span style="color: var(--text-secondary);">OPcache JIT</span>
						<button
							type="button"
							class="vp-btn vp-btn-secondary py-1 text-xs"
							onclick={() =>
								panelStore.updatePhpRuntime(rt.version, { opcacheEnabled: !rt.opcacheEnabled })}
						>
							{rt.opcacheEnabled ? 'Enabled' : 'Disabled'}
						</button>
					</div>
				</div>

				<div class="border-t pt-3" style="border-color: var(--border-subtle);">
					<p class="text-[11px] font-medium" style="color: var(--text-muted);">Loaded Extensions</p>
					<div class="mt-2 flex flex-wrap gap-1">
						{#each rt.extensions as ext (ext)}
							<span
								class="rounded px-1.5 py-0.5 font-mono text-[10px]"
								style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
							>
								{ext}
							</span>
						{/each}
					</div>
				</div>
			</article>
		{/each}
	</div>
</div>
