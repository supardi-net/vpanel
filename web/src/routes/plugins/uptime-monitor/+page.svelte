<script lang="ts">
	import type { UptimeMonitor } from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import TimeSeriesChart from '#lib/components/ui/TimeSeriesChart.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { uptimeStore } from '#lib/stores/uptime.svelte';
	import {
		Activity,
		CheckCircle2,
		ChevronDown,
		ChevronUp,
		Globe,
		Pause,
		Play,
		Plus,
		RefreshCw,
		Server,
		Trash2
	} from '@lucide/svelte';

	let addOpen = $state(false);
	let saving = $state(false);
	let expandedId = $state<string | null>(null);

	let monName = $state('');
	let monKind = $state<'http' | 'tcp'>('http');
	let monTarget = $state('');
	let monMethod = $state<'GET' | 'HEAD'>('GET');
	let monExpectedStatus = $state(200);
	let monKeyword = $state('');
	let monInterval = $state(60);
	let monTimeout = $state(10);
	let monRetries = $state(2);
	let monIgnoreTls = $state(false);

	async function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!monName.trim() || !monTarget.trim()) return;
		saving = true;
		const ok = await uptimeStore.addMonitor({
			name: monName.trim(),
			kind: monKind,
			target: monTarget.trim(),
			method: monMethod,
			expectedStatus: Number(monExpectedStatus) || 0,
			keyword: monKeyword.trim(),
			intervalSecs: Number(monInterval) || 60,
			timeoutSecs: Number(monTimeout) || 10,
			maxRetries: Number(monRetries) || 2,
			ignoreTlsErrors: monIgnoreTls
		});
		saving = false;
		if (ok) {
			monName = '';
			monTarget = '';
			monKeyword = '';
			addOpen = false;
		}
	}

	async function handleDelete(mon: UptimeMonitor) {
		const ok = await confirmStore.ask({
			title: 'Remove Uptime Monitor?',
			description: 'Stops monitoring this endpoint and removes its rolling check history.',
			target: `${mon.name} (${mon.target})`,
			confirmLabel: 'Remove Monitor'
		});
		if (ok) await uptimeStore.removeMonitor(mon);
	}

	function recentHeartbeats(mon: UptimeMonitor) {
		return mon.checks.slice(-36);
	}

	function latencySeries(mon: UptimeMonitor) {
		return [
			{
				id: `lat-${mon.id}`,
				label: 'Latency',
				color: mon.status === 'down' ? 'var(--danger)' : 'var(--ok)',
				values: mon.checks.slice(-48).map((c) => c.latencyMs)
			}
		];
	}

	function latencyLabels(mon: UptimeMonitor) {
		return mon.checks.slice(-48).map((c) => c.label);
	}
</script>

<div class="space-y-5">
	<!-- Header -->
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Uptime &amp; Endpoint Monitors</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Monitor any external website, public API, or internal TCP port — completely independent of local Nginx vhosts.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2 shrink-0">
			<button
				type="button"
				class="vp-btn vp-btn-secondary text-xs"
				disabled={uptimeStore.checkingAll || uptimeStore.state.monitors.length === 0}
				onclick={() => void uptimeStore.checkAll()}
			>
				<RefreshCw size={13} class={uptimeStore.checkingAll ? 'animate-spin' : ''} />
				{uptimeStore.checkingAll ? 'Probing…' : 'Check All Now'}
			</button>
			<button type="button" class="vp-btn vp-btn-primary text-xs" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Add Monitor
			</button>
		</div>
	</div>

	<!-- Summary Strip -->
	<div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-[11px]" style="color: var(--text-muted);">Endpoints Up</p>
			<p class="mt-1 font-mono text-xl font-semibold" style="color: var(--ok);">
				{uptimeStore.state.summary.up}
				<span class="text-xs font-normal" style="color: var(--text-muted);">
					/ {uptimeStore.state.summary.total}
				</span>
			</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-[11px]" style="color: var(--text-muted);">Currently Down</p>
			<p
				class="mt-1 font-mono text-xl font-semibold"
				style={uptimeStore.state.summary.down > 0 ? 'color: var(--danger);' : ''}
			>
				{uptimeStore.state.summary.down}
			</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-[11px]" style="color: var(--text-muted);">Overall 24h Uptime</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{uptimeStore.state.summary.overallUptime24h}%
			</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-[11px]" style="color: var(--text-muted);">Average Latency</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{uptimeStore.state.summary.avgLatencyMs}
				<span class="text-xs font-normal" style="color: var(--text-muted);">ms</span>
			</p>
		</div>
	</div>

	<!-- Monitor Cards -->
	{#if uptimeStore.state.monitors.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-10 text-center">
			<Activity size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No endpoints monitored yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Add any external HTTPS website, REST API healthcheck, or TCP port (e.g. Cloudflare, external DB, mail port, or another VPS).
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4 text-xs" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Add First Monitor
			</button>
		</div>
	{:else}
		<div class="space-y-3">
			{#each uptimeStore.state.monitors as mon (mon.id)}
				<article class="vp-card p-4 space-y-3">
					<div class="flex flex-col justify-between gap-3 md:flex-row md:items-center">
						<div class="flex items-start gap-3 min-w-0">
							<div
								class="mt-0.5 flex size-9 shrink-0 items-center justify-center rounded-xl"
								style={mon.status === 'up'
									? 'background: var(--ok-soft); color: var(--ok);'
									: mon.status === 'down'
										? 'background: var(--danger-soft); color: var(--danger);'
										: 'background: var(--bg-surface-subtle); color: var(--text-muted);'}
							>
								{#if mon.kind === 'tcp'}
									<Server size={16} />
								{:else}
									<Globe size={16} />
								{/if}
							</div>
							<div class="min-w-0">
								<div class="flex flex-wrap items-center gap-2">
									<h4 class="text-xs font-semibold truncate">{mon.name}</h4>
									<Badge tone="neutral">{mon.kind.toUpperCase()}</Badge>
									{#if mon.status === 'up'}
										<Badge tone="ok" dot>UP · {mon.lastLatencyMs} ms</Badge>
									{:else if mon.status === 'down'}
										<Badge tone="danger" dot>DOWN</Badge>
									{:else if mon.status === 'paused'}
										<Badge tone="neutral">PAUSED</Badge>
									{:else}
										<Badge tone="warn" dot>PENDING</Badge>
									{/if}
								</div>
								<p class="mt-0.5 truncate font-mono text-[11px]" style="color: var(--text-secondary);">
									{mon.target}
									{#if mon.keyword}
										<span style="color: var(--text-muted);"> · keyword: "{mon.keyword}"</span>
									{/if}
								</p>
								{#if mon.lastError}
									<p class="mt-1 text-[11px]" style="color: var(--danger);">{mon.lastError}</p>
								{/if}
							</div>
						</div>

						<div class="flex flex-wrap items-center gap-2 shrink-0">
							<div class="flex items-center gap-3 pr-2 font-mono text-[11px]" style="color: var(--text-secondary);">
								<span>24h <strong style="color: var(--text-primary);">{mon.uptime24hPct}%</strong></span>
								<span>7d <strong style="color: var(--text-primary);">{mon.uptime7dPct}%</strong></span>
								<span>30d <strong style="color: var(--text-primary);">{mon.uptime30dPct}%</strong></span>
							</div>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
								disabled={uptimeStore.busyId === mon.id}
								onclick={() => void uptimeStore.checkOne(mon)}
								title="Run probe now"
							>
								<RefreshCw size={12} class={uptimeStore.busyId === mon.id ? 'animate-spin' : ''} />
								Probe
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								aria-label={mon.enabled ? `Pause ${mon.name}` : `Resume ${mon.name}`}
								title={mon.enabled ? 'Pause monitor' : 'Resume monitor'}
								onclick={() => void uptimeStore.toggleMonitor(mon)}
							>
								{#if mon.enabled}
									<Pause size={13} />
								{:else}
									<Play size={13} style="color: var(--ok);" />
								{/if}
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								aria-label="Toggle latency chart for {mon.name}"
								onclick={() => (expandedId = expandedId === mon.id ? null : mon.id)}
							>
								{#if expandedId === mon.id}
									<ChevronUp size={14} />
								{:else}
									<ChevronDown size={14} />
								{/if}
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label="Remove {mon.name}"
								onclick={() => void handleDelete(mon)}
							>
								<Trash2 size={13} />
							</button>
						</div>
					</div>

					<!-- Uptime Kuma-style Heartbeat Pill Strip -->
					<div class="flex items-center gap-1" aria-label="Recent check heartbeats">
						{#if recentHeartbeats(mon).length === 0}
							<span class="text-[11px]" style="color: var(--text-muted);">Waiting for first probe…</span>
						{:else}
							{#each recentHeartbeats(mon) as beat, idx (`${mon.id}-${idx}`)}
								<span
									class="h-5 flex-1 max-w-3 rounded-sm transition-opacity hover:opacity-80"
									style="background: {beat.ok ? 'var(--ok)' : 'var(--danger)'};"
									title="{beat.label} — {beat.ok ? `UP (${beat.latencyMs} ms)` : `DOWN (${beat.error ?? 'failed'})`}"
								></span>
							{/each}
						{/if}
						<span class="ml-auto pl-2 font-mono text-[10px] whitespace-nowrap" style="color: var(--text-muted);">
							Every {mon.intervalSecs}s · {mon.lastCheckedAt ?? 'Never'}
						</span>
					</div>

					{#if expandedId === mon.id}
						<div class="border-t pt-3" style="border-color: var(--border-subtle);">
							{#if mon.checks.length > 0}
								<TimeSeriesChart
									labels={latencyLabels(mon)}
									series={latencySeries(mon)}
									unit="ms"
									height={160}
									ariaLabel="Response time graph for {mon.name}"
								/>
							{:else}
								<p class="text-xs" style="color: var(--text-muted);">No check samples recorded yet.</p>
							{/if}
						</div>
					{/if}
				</article>
			{/each}
		</div>
	{/if}
</div>

<!-- Add Monitor Modal -->
<Modal
	open={addOpen}
	title="Add Endpoint Monitor"
	subtitle="Monitor any external HTTPS site, API endpoint, or TCP port — does not need to be hosted on this Nginx server."
	onclose={() => (addOpen = false)}
>
	<form id="add-uptime-monitor-form" onsubmit={handleAdd} class="space-y-3.5 text-xs">
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1 font-medium">
				<span>Friendly Name</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					placeholder="Production Storefront / External API"
					class="vp-input w-full"
					bind:value={monName}
				/>
			</label>
			<label class="block space-y-1 font-medium">
				<span>Monitor Type</span>
				<select class="vp-input w-full" bind:value={monKind}>
					<option value="http">HTTP / HTTPS URL</option>
					<option value="tcp">TCP Port (host:port)</option>
				</select>
			</label>
		</div>

		<label class="block space-y-1 font-medium">
			<span>{monKind === 'http' ? 'Target URL (External or Internal)' : 'Target Host & Port'}</span>
			<input
				type="text"
				required
				placeholder={monKind === 'http' ? 'https://yourdomain.com/health' : '1.1.1.1:443'}
				class="vp-input w-full font-mono"
				bind:value={monTarget}
			/>
		</label>

		{#if monKind === 'http'}
			<div class="grid gap-3 sm:grid-cols-3">
				<label class="block space-y-1 font-medium">
					<span>Method</span>
					<select class="vp-input w-full font-mono" bind:value={monMethod}>
						<option value="GET">GET</option>
						<option value="HEAD">HEAD</option>
					</select>
				</label>
				<label class="block space-y-1 font-medium">
					<span>Expected HTTP Code</span>
					<input
						type="number"
						min="0"
						max="599"
						placeholder="200 (0 = any 2xx/3xx)"
						class="vp-input w-full font-mono"
						bind:value={monExpectedStatus}
					/>
				</label>
				<label class="block space-y-1 font-medium">
					<span>Body Keyword (Optional)</span>
					<input
						type="text"
						placeholder="healthy"
						class="vp-input w-full font-mono"
						bind:value={monKeyword}
					/>
				</label>
			</div>
		{/if}

		<div class="grid gap-3 sm:grid-cols-3">
			<label class="block space-y-1 font-medium">
				<span>Interval (secs)</span>
				<input type="number" min="30" max="3600" class="vp-input w-full font-mono" bind:value={monInterval} />
			</label>
			<label class="block space-y-1 font-medium">
				<span>Timeout (secs)</span>
				<input type="number" min="2" max="30" class="vp-input w-full font-mono" bind:value={monTimeout} />
			</label>
			<label class="block space-y-1 font-medium">
				<span>Retries before DOWN</span>
				<input type="number" min="1" max="5" class="vp-input w-full font-mono" bind:value={monRetries} />
			</label>
		</div>

		{#if monKind === 'http'}
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={monIgnoreTls} class="size-4 accent-indigo-500" />
				<span>Ignore self-signed / expired TLS certificate errors (useful for internal endpoints)</span>
			</label>
		{/if}
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-uptime-monitor-form" class="vp-btn vp-btn-primary" disabled={saving}>
			{#if saving}
				<RefreshCw size={13} class="animate-spin" />
				Probing &amp; Saving…
			{:else}
				<CheckCircle2 size={13} />
				Add &amp; Probe Now
			{/if}
		</button>
	{/snippet}
</Modal>
