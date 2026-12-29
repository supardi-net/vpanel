<script lang="ts">
	import type { MariaDbData } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Clock, Lock, ShieldCheck } from '@lucide/svelte';

	const mdb = $derived(panelStore.mariadb);

	const presets: Array<{
		id: MariaDbData['preset'];
		title: string;
		poolMb: number;
		desc: string;
	}> = [
		{
			id: 'wp-shared',
			title: 'WordPress Shared (1 GB Pool)',
			poolMb: 1024,
			desc: 'Balanced InnoDB buffer pool for multi-site WordPress & PHP-FPM on the same VPS.'
		},
		{
			id: 'woocommerce',
			title: 'WooCommerce / High-Traffic (2 GB Pool)',
			poolMb: 2048,
			desc: 'Larger InnoDB pool & query cache tuning for heavy checkout & catalog queries.'
		},
		{
			id: 'dedicated-db',
			title: 'Dedicated DB Node (4 GB Pool)',
			poolMb: 4096,
			desc: 'Allocates 60% of host RAM to InnoDB for dedicated MariaDB servers.'
		}
	];
</script>

<div class="space-y-6">
	<section class="vp-card p-5 space-y-4">
		<div class="flex items-center justify-between gap-2">
			<div>
				<h3 class="text-sm font-semibold">1-Click InnoDB Auto-Tuning Presets</h3>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Applies tuned <code class="font-mono">innodb_buffer_pool_size</code> &amp; <code class="font-mono">innodb_log_file_size</code> cleanly.
				</p>
			</div>
			<Badge tone="accent">{mdb.innodbBufferPoolMb} MB Pool</Badge>
		</div>

		<div class="grid gap-3 md:grid-cols-3">
			{#each presets as item (item.id)}
				<button
					type="button"
					class="rounded-xl border p-4 text-left transition-colors"
					style={mdb.preset === item.id
						? 'border-color: var(--accent-border); background: var(--accent-soft);'
						: 'border-color: var(--border-subtle); background: var(--bg-surface-subtle);'}
					onclick={() =>
						panelStore.updateMariaDbConfig({
							preset: item.id,
							innodbBufferPoolMb: item.poolMb
						})}
				>
					<p class="text-xs font-semibold">{item.title}</p>
					<p class="mt-1.5 text-[11px] leading-relaxed" style="color: var(--text-secondary);">
						{item.desc}
					</p>
				</button>
			{/each}
		</div>
	</section>

	<section class="vp-card p-5 space-y-3">
		<div class="flex items-center gap-2">
			<ShieldCheck size={16} style="color: var(--ok);" />
			<h3 class="text-sm font-semibold">Network &amp; TLS Hardening</h3>
		</div>
		<div class="grid gap-3 md:grid-cols-2">
			<div
				class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
				style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
			>
				<div>
					<p class="text-xs font-semibold flex items-center gap-1.5">
						<Lock size={12} /> Bind Localhost Only (127.0.0.1)
					</p>
					<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
						Keeps port 3306 unreachable from the public internet.
					</p>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs shrink-0"
					onclick={() => panelStore.updateMariaDbConfig({ bindLocalhostOnly: !mdb.bindLocalhostOnly })}
				>
					{mdb.bindLocalhostOnly ? 'Locked' : 'Public'}
				</button>
			</div>

			<div
				class="flex items-center justify-between gap-4 rounded-xl border p-3.5"
				style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
			>
				<div>
					<p class="text-xs font-semibold">Require TLS Encryption</p>
					<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
						Enforces <code class="font-mono">require_secure_transport=ON</code>.
					</p>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs shrink-0"
					onclick={() => panelStore.updateMariaDbConfig({ requireTls: !mdb.requireTls })}
				>
					{mdb.requireTls ? 'TLS Enforced' : 'Optional'}
				</button>
			</div>
		</div>
	</section>

	<section class="vp-card overflow-hidden">
		<div class="border-b px-5 py-3.5" style="border-color: var(--border-subtle);">
			<h3 class="text-sm font-semibold">Slow Query Inspector (&gt; 1.0s)</h3>
		</div>
		{#if mdb.slowQueries.length === 0}
			<div class="flex flex-col items-center justify-center p-10 text-center">
				<Clock size={24} style="color: var(--ok);" />
				<p class="mt-2.5 text-sm font-semibold">No slow queries recorded</p>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Queries slower than 1.0s will automatically appear here for inspection.
				</p>
			</div>
		{:else}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="MariaDB slow queries" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Time</th>
						<th>Duration</th>
						<th>Database</th>
						<th>SQL Digest</th>
					</tr>
				</thead>
				<tbody>
					{#each mdb.slowQueries as q (q.id)}
						<tr>
							<th scope="row" class="font-mono text-xs font-medium">
								<span class="inline-flex items-center gap-1">
									<Clock size={12} style="color: var(--text-muted);" />
									{q.timestamp}
								</span>
							</th>
							<td>
								<Badge tone={q.durationSec >= 2 ? 'warn' : 'neutral'}>{q.durationSec}s</Badge>
							</td>
							<td class="font-mono text-xs">{q.db}</td>
							<td class="max-w-md truncate font-mono text-[11px]" style="color: var(--text-secondary);">
								{q.sql}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{/if}
	</section>
</div>
