<script lang="ts">
	import type { PgTuningConfig } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Save, SlidersHorizontal } from '@lucide/svelte';

	let preset = $state<PgTuningConfig['preset']>(panelStore.postgres.tuning.preset);
	let sharedBuffersMb = $state(panelStore.postgres.tuning.sharedBuffersMb);
	let effectiveCacheMb = $state(panelStore.postgres.tuning.effectiveCacheMb);
	let workMemMb = $state(panelStore.postgres.tuning.workMemMb);
	let maxConnections = $state(panelStore.postgres.tuning.maxConnections);
	let logMinDurationMs = $state(panelStore.postgres.tuning.logMinDurationMs);

	function applyPreset(next: PgTuningConfig['preset']) {
		preset = next;
		const totalRamMb = panelStore.system.totalMemoryGb * 1024;
		if (next === 'web-balanced') {
			sharedBuffersMb = Math.round(totalRamMb * 0.25);
			effectiveCacheMb = Math.round(totalRamMb * 0.75);
			workMemMb = 16;
			maxConnections = 100;
		} else if (next === 'oltp-high') {
			sharedBuffersMb = Math.round(totalRamMb * 0.3);
			effectiveCacheMb = Math.round(totalRamMb * 0.75);
			workMemMb = 32;
			maxConnections = 200;
		} else if (next === 'low-ram') {
			sharedBuffersMb = 512;
			effectiveCacheMb = 1536;
			workMemMb = 8;
			maxConnections = 50;
		}
	}

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updatePgTuning({
			preset,
			sharedBuffersMb: Number(sharedBuffersMb) || 1024,
			effectiveCacheMb: Number(effectiveCacheMb) || 3072,
			workMemMb: Number(workMemMb) || 16,
			maxConnections: Number(maxConnections) || 100,
			logMinDurationMs: Number(logMinDurationMs) || 500
		});
	}
</script>

<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
	<div class="flex items-center gap-2">
		<SlidersHorizontal size={16} style="color: var(--accent);" />
		<div>
			<h3 class="text-sm font-semibold">Auto-Performance Tuning (Host RAM: {panelStore.system.totalMemoryGb} GB)</h3>
			<p class="text-xs" style="color: var(--text-secondary);">
				Calculates safe `postgresql.conf` memory parameters automatically based on your VPS hardware.
			</p>
		</div>
	</div>

	<div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
		{#each [
			{ id: 'web-balanced', title: 'Web App Balanced', desc: '25% RAM shared_buffers, 100 connections.' },
			{ id: 'oltp-high', title: 'High-Write OLTP', desc: '30% RAM buffers, 200 connections, 32MB work_mem.' },
			{ id: 'low-ram', title: 'Low-RAM Shared VPS', desc: 'Conservative 512MB buffers for multi-role nodes.' }
		] as opt (opt.id)}
			<button
				type="button"
				onclick={() => applyPreset(opt.id as PgTuningConfig['preset'])}
				class="rounded-xl border p-3.5 text-left"
				style={preset === opt.id
					? 'background: var(--accent-soft); border-color: var(--accent);'
					: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
			>
				<div class="flex items-center justify-between">
					<span class="text-xs font-semibold">{opt.title}</span>
					{#if preset === opt.id}
						<Badge tone="accent">Active</Badge>
					{/if}
				</div>
				<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">{opt.desc}</p>
			</button>
		{/each}
	</div>

	<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>shared_buffers (MB)</span>
			<input type="number" bind:value={sharedBuffersMb} oninput={() => (preset = 'custom')} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>effective_cache_size (MB)</span>
			<input type="number" bind:value={effectiveCacheMb} oninput={() => (preset = 'custom')} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>work_mem (MB)</span>
			<input type="number" bind:value={workMemMb} oninput={() => (preset = 'custom')} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>max_connections</span>
			<input type="number" bind:value={maxConnections} oninput={() => (preset = 'custom')} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Slow Query Log Threshold (ms)</span>
			<input type="number" bind:value={logMinDurationMs} class="vp-input w-full font-mono" />
		</label>
	</div>

	<div class="flex justify-end">
		<button type="submit" class="vp-btn vp-btn-primary">
			<Save size={14} />
			Apply Tuning
		</button>
	</div>
</form>
