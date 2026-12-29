<script lang="ts">
	import type { RedisData } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Lock, Save, ShieldAlert, ShieldCheck, Trash2, Zap } from '@lucide/svelte';

	const redis = $derived(panelStore.redis);
	const usagePct = $derived(
		Math.min(100, Math.round((redis.memoryUsedMb / Math.max(1, redis.maxMemoryMb)) * 100))
	);

	let maxMemoryMb = $state(512);
	let evictionPolicy = $state<RedisData['evictionPolicy']>('allkeys-lru');
	let flushModalOpen = $state(false);
	let flushConfirmText = $state('');

	$effect(() => {
		maxMemoryMb = redis.maxMemoryMb;
		evictionPolicy = redis.evictionPolicy;
	});

	const evictionPresets: Array<{
		id: RedisData['evictionPolicy'];
		title: string;
		badge: string;
		desc: string;
	}> = [
		{
			id: 'allkeys-lru',
			title: 'App Cache (allkeys-lru)',
			badge: 'Recommended',
			desc: 'Evicts least-recently-used keys automatically when RAM cap is reached. Best for general caching.'
		},
		{
			id: 'allkeys-lfu',
			title: 'Hot-Key Cache (allkeys-lfu)',
			badge: 'High traffic',
			desc: 'Keeps frequently accessed keys hot and evicts rarely used items first.'
		},
		{
			id: 'volatile-lru',
			title: 'TTL-Only Eviction (volatile-lru)',
			badge: 'Mixed workload',
			desc: 'Only evicts keys with an expiration (TTL). Permanent keys stay untouched.'
		},
		{
			id: 'noeviction',
			title: 'Queue / Session Store (noeviction)',
			badge: 'Strict',
			desc: 'Never drops keys; returns OOM error on writes when full. Use for BullMQ / Sidekiq / sessions.'
		}
	];

	function saveMemoryConfig(event: SubmitEvent) {
		event.preventDefault();
		panelStore.updateRedisConfig({
			maxMemoryMb: Math.max(64, Math.min(32768, Number(maxMemoryMb) || 512)),
			evictionPolicy
		});
	}

	function confirmFlush(event: SubmitEvent) {
		event.preventDefault();
		if (flushConfirmText.trim().toUpperCase() !== 'FLUSHALL') return;
		panelStore.flushRedisCache();
		flushConfirmText = '';
		flushModalOpen = false;
	}
</script>

<div class="space-y-6">
	<!-- Quick KPI Cards -->
	<div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
		<div class="vp-card p-4">
			<p class="text-xs font-medium" style="color: var(--text-muted);">Memory Used</p>
			<div class="mt-1.5 flex items-baseline justify-between">
				<p class="font-mono text-xl font-semibold">{redis.memoryUsedMb} MB</p>
				<span class="font-mono text-xs" style="color: var(--text-secondary);">
					/ {redis.maxMemoryMb} MB
				</span>
			</div>
			<div class="mt-2.5 h-2 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
				<div
					class="h-full rounded-full transition-all"
					style="width: {usagePct}%; background: {usagePct > 85 ? 'var(--danger)' : usagePct > 70 ? 'var(--warn)' : 'var(--accent)'};"
				></div>
			</div>
		</div>

		<div class="vp-card p-4">
			<p class="text-xs font-medium" style="color: var(--text-muted);">Cache Hit Ratio</p>
			<p class="mt-1.5 font-mono text-xl font-semibold" style="color: var(--ok);">
				{redis.hitRatioPercent}%
			</p>
			<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
				Healthy threshold &gt; 90%
			</p>
		</div>

		<div class="vp-card p-4">
			<p class="text-xs font-medium" style="color: var(--text-muted);">Total Stored Keys</p>
			<p class="mt-1.5 font-mono text-xl font-semibold">
				{redis.totalKeys.toLocaleString()}
			</p>
			<p class="mt-1 font-mono text-[11px]" style="color: var(--text-secondary);">
				Policy: {redis.evictionPolicy}
			</p>
		</div>

		<div class="vp-card p-4">
			<p class="text-xs font-medium" style="color: var(--text-muted);">Security Posture</p>
			<div class="mt-2 flex flex-wrap gap-1.5">
				<Badge tone={redis.bindLocalhostOnly ? 'ok' : 'warn'}>
					{redis.bindLocalhostOnly ? '127.0.0.1 Only' : 'Public Exposed'}
				</Badge>
				<Badge tone={redis.disableDefaultUser ? 'ok' : 'warn'}>
					{redis.disableDefaultUser ? 'Default User Off' : 'Default Active'}
				</Badge>
			</div>
		</div>
	</div>

	<!-- Memory Guard & Eviction Policy -->
	<form class="vp-card p-5 space-y-5" onsubmit={saveMemoryConfig}>
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<h3 class="text-sm font-semibold">Memory Guard &amp; Eviction Strategy</h3>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Set a hard RAM cap so Redis never triggers the Linux OOM killer on your VPS.
				</p>
			</div>
			<button type="submit" class="vp-btn vp-btn-primary">
				<Save size={14} />
				Apply Config
			</button>
		</div>

		<div class="grid gap-4 sm:grid-cols-2">
			<div class="space-y-1.5">
				<label for="redis-maxmem" class="block text-xs font-medium">
					Hard Memory Limit (maxmemory, MB)
				</label>
				<input
					id="redis-maxmem"
					type="number"
					min="64"
					max="32768"
					step="64"
					class="vp-input font-mono"
					bind:value={maxMemoryMb}
				/>
				<p class="text-[11px]" style="color: var(--text-muted);">
					Recommended: 25%–40% of total VPS RAM for shared servers.
				</p>
			</div>
			<div class="space-y-1.5">
				<span class="block text-xs font-medium">Quick RAM Presets</span>
				<div class="flex flex-wrap gap-2 pt-0.5">
					{#each [256, 512, 1024, 2048] as mb (mb)}
						<button
							type="button"
							class="vp-btn vp-btn-secondary text-xs font-mono"
							onclick={() => (maxMemoryMb = mb)}
						>
							{mb} MB
						</button>
					{/each}
				</div>
			</div>
		</div>

		<div class="grid gap-3 md:grid-cols-2">
			{#each evictionPresets as preset (preset.id)}
				<button
					type="button"
					class="rounded-xl border p-3.5 text-left transition-colors"
					style={evictionPolicy === preset.id
						? 'border-color: var(--accent-border); background: var(--accent-soft);'
						: 'border-color: var(--border-subtle); background: var(--bg-surface-subtle);'}
					onclick={() => (evictionPolicy = preset.id)}
				>
					<div class="flex items-center justify-between gap-2">
						<span class="text-xs font-semibold">{preset.title}</span>
						<Badge tone={evictionPolicy === preset.id ? 'accent' : 'neutral'}>
							{preset.badge}
						</Badge>
					</div>
					<p class="mt-1.5 text-[11px] leading-relaxed" style="color: var(--text-secondary);">
						{preset.desc}
					</p>
				</button>
			{/each}
		</div>
	</form>

	<!-- Enterprise Security Hardening -->
	<section class="vp-card p-5 space-y-4">
		<div class="flex items-center gap-2">
			<ShieldCheck size={16} style="color: var(--ok);" />
			<h3 class="text-sm font-semibold">Enterprise Security Defaults</h3>
		</div>

		<div class="grid gap-3 md:grid-cols-2">
			<div
				class="flex items-start justify-between gap-4 rounded-xl border p-4"
				style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
			>
				<div>
					<p class="text-xs font-semibold flex items-center gap-1.5">
						<Lock size={13} />
						Bind Localhost Only (127.0.0.1)
					</p>
					<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
						Prevents internet scanners from reaching port 6379. Use private WireGuard/Tailscale for remote nodes.
					</p>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-secondary shrink-0 text-xs"
					onclick={() => panelStore.updateRedisConfig({ bindLocalhostOnly: !redis.bindLocalhostOnly })}
				>
					{redis.bindLocalhostOnly ? 'Locked' : 'Exposed'}
				</button>
			</div>

			<div
				class="flex items-start justify-between gap-4 rounded-xl border p-4"
				style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
			>
				<div>
					<p class="text-xs font-semibold flex items-center gap-1.5">
						<Zap size={13} />
						Disable Legacy default User
					</p>
					<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
						Enforces Redis 7 per-app ACL credentials instead of a single shared password.
					</p>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-secondary shrink-0 text-xs"
					onclick={() =>
						panelStore.updateRedisConfig({ disableDefaultUser: !redis.disableDefaultUser })}
				>
					{redis.disableDefaultUser ? 'Disabled (Safe)' : 'Enabled'}
				</button>
			</div>
		</div>
	</section>

	<!-- Danger Zone -->
	<section
		class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center"
		style="border-color: color-mix(in srgb, var(--danger) 35%, var(--border-subtle));"
	>
		<div class="flex items-start gap-3">
			<ShieldAlert size={18} class="mt-0.5 shrink-0" style="color: var(--danger);" />
			<div>
				<h3 class="text-sm font-semibold">Flush All Cached Keys</h3>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Executes <code class="font-mono">FLUSHALL ASYNC</code>. Active sessions or queues stored in Redis will be cleared.
				</p>
			</div>
		</div>
		<button type="button" class="vp-btn vp-btn-danger shrink-0" onclick={() => (flushModalOpen = true)}>
			<Trash2 size={14} />
			Flush Cache
		</button>
	</section>
</div>

<Modal
	open={flushModalOpen}
	title="Confirm Redis Cache Flush"
	subtitle="This immediately removes all stored keys from memory."
	onclose={() => (flushModalOpen = false)}
>
	<form class="space-y-4" onsubmit={confirmFlush}>
		<div class="space-y-1.5">
			<label for="flush-confirm" class="block text-xs font-medium">
				Type <code class="font-mono font-semibold">FLUSHALL</code> to confirm
			</label>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				id="flush-confirm"
				type="text"
				class="vp-input font-mono"
				placeholder="FLUSHALL"
				autofocus
				required
				bind:value={flushConfirmText}
			/>
		</div>
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (flushModalOpen = false)}>
				Cancel
			</button>
			<button
				type="submit"
				class="vp-btn vp-btn-danger"
				disabled={flushConfirmText.trim().toUpperCase() !== 'FLUSHALL'}
			>
				Flush All Keys
			</button>
		</div>
	</form>
</Modal>
