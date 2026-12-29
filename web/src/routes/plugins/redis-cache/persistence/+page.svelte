<script lang="ts">
	import type { RedisData } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { CheckCircle2, HardDrive, Save } from '@lucide/svelte';

	const mode = $derived(panelStore.redis.persistenceMode);

	const modes: Array<{
		id: RedisData['persistenceMode'];
		title: string;
		tag: string;
		diskImpact: string;
		durability: string;
		desc: string;
	}> = [
		{
			id: 'none',
			title: 'Pure In-Memory Cache (Disabled)',
			tag: 'Fastest',
			diskImpact: 'Zero disk I/O',
			durability: 'Clears on reboot',
			desc: 'Ideal when Redis is strictly an ephemeral cache in front of PostgreSQL.'
		},
		{
			id: 'rdb',
			title: 'Balanced RDB Snapshots',
			tag: 'Recommended',
			diskImpact: 'Low (periodic fork)',
			durability: 'Point-in-time every 15m',
			desc: 'Compact binary dump saved in background. Fast restarts with minimal SSD wear.'
		},
		{
			id: 'aof-everysec',
			title: 'Durable AOF (appendfsync everysec)',
			tag: 'Enterprise Queue',
			diskImpact: 'Medium (1s fsync)',
			durability: 'Max 1 sec data loss',
			desc: 'Logs every write command to disk every second. Best for job queues & rate-limit state.'
		}
	];

	function triggerBgSave() {
		toastStore.push('Background snapshot (BGSAVE) started', {
			description: 'Writing dump.rdb to /var/lib/redis/dump.rdb',
			tone: 'ok'
		});
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Disk Persistence Profile</h3>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Choose the right trade-off between raw speed and reboot durability—no manual <code class="font-mono">redis.conf</code> editing required.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-secondary shrink-0" onclick={triggerBgSave}>
			<Save size={14} />
			Trigger BGSAVE Now
		</button>
	</div>

	<div class="grid gap-4 lg:grid-cols-3">
		{#each modes as item (item.id)}
			<button
				type="button"
				class="vp-card p-5 text-left flex flex-col justify-between gap-4 transition-colors"
				style={mode === item.id
					? 'border-color: var(--accent-border); background: var(--accent-soft);'
					: ''}
				onclick={() => panelStore.updateRedisConfig({ persistenceMode: item.id })}
			>
				<div>
					<div class="flex items-center justify-between gap-2">
						<HardDrive size={18} style="color: {mode === item.id ? 'var(--accent)' : 'var(--text-muted)'};" />
						{#if mode === item.id}
							<Badge tone="ok" dot>Active</Badge>
						{:else}
							<Badge tone="neutral">{item.tag}</Badge>
						{/if}
					</div>
					<h4 class="mt-3 text-sm font-semibold">{item.title}</h4>
					<p class="mt-1.5 text-xs leading-relaxed" style="color: var(--text-secondary);">
						{item.desc}
					</p>
				</div>

				<div
					class="space-y-1.5 border-t pt-3 font-mono text-[11px]"
					style="border-color: var(--border-subtle); color: var(--text-secondary);"
				>
					<div class="flex items-center justify-between">
						<span>Disk I/O</span>
						<span class="font-semibold">{item.diskImpact}</span>
					</div>
					<div class="flex items-center justify-between">
						<span>Durability</span>
						<span class="font-semibold">{item.durability}</span>
					</div>
				</div>
			</button>
		{/each}
	</div>

	<div
		class="rounded-xl border p-4 flex items-center gap-2.5 text-xs"
		style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-secondary);"
	>
		<CheckCircle2 size={15} style="color: var(--ok);" />
		<span>
			vPanel automatically sets <code class="font-mono">vm.overcommit_memory=1</code> and disables Transparent Huge Pages (THP) to prevent latency spikes during background saves.
		</span>
	</div>
</div>
