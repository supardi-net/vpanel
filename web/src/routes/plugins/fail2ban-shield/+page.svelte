<script lang="ts">
	import type { Fail2BanData, Fail2BanJail } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Shield, ShieldCheck, SlidersHorizontal } from '@lucide/svelte';

	const f2b = $derived(panelStore.fail2ban);

	let editingJail = $state<Fail2BanJail | null>(null);
	let editModalOpen = $state(false);
	let editMaxRetry = $state(5);
	let editFindTime = $state(10);
	let editBanTime = $state(60);

	const presets: Array<{
		id: Exclude<Fail2BanData['preset'], 'custom'>;
		title: string;
		badge: string;
		summary: string;
		detail: string;
	}> = [
		{
			id: 'standard',
			title: 'Standard Protection',
			badge: 'Recommended',
			summary: '5 retries → 1 hour ban',
			detail: 'Balanced for normal VPS workloads. Prevents false-positive lockouts for humans.'
		},
		{
			id: 'aggressive',
			title: 'Aggressive Shield',
			badge: 'High Risk',
			summary: '3 retries → 4 hour ban',
			detail: 'Ideal for public-facing mail servers and high-value SSH endpoints under bot pressure.'
		},
		{
			id: 'paranoid',
			title: 'Paranoid Lockdown',
			badge: 'Strict',
			summary: '2 retries → 24 hour ban',
			detail: 'Immediate 24h drop after 2 failures. Make sure your own IP is in the Trusted Allowlist.'
		}
	];

	function openEdit(jail: Fail2BanJail) {
		editingJail = jail;
		editMaxRetry = jail.maxRetry;
		editFindTime = jail.findTimeMins;
		editBanTime = jail.banTimeMins;
		editModalOpen = true;
	}

	function saveJailPolicy(event: SubmitEvent) {
		event.preventDefault();
		if (!editingJail) return;
		panelStore.updateFail2BanJail(editingJail.id, {
			maxRetry: Math.max(1, Number(editMaxRetry) || 5),
			findTimeMins: Math.max(1, Number(editFindTime) || 10),
			banTimeMins: Math.max(5, Number(editBanTime) || 60)
		});
		editModalOpen = false;
	}
</script>

<div class="space-y-6">
	<!-- Security Posture Presets -->
	<section class="vp-card p-5 space-y-4">
		<div class="flex flex-col justify-between gap-2 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<ShieldCheck size={16} style="color: var(--ok);" />
					<h3 class="text-sm font-semibold">One-Click Security Posture</h3>
				</div>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Apply sane enterprise brute-force thresholds across all active jails without touching <code class="font-mono">jail.local</code>.
				</p>
			</div>
			<Badge tone="accent">Active: {f2b.preset}</Badge>
		</div>

		<div class="grid gap-3 md:grid-cols-3">
			{#each presets as item (item.id)}
				<button
					type="button"
					class="rounded-xl border p-4 text-left transition-colors"
					style={f2b.preset === item.id
						? 'border-color: var(--accent-border); background: var(--accent-soft);'
						: 'border-color: var(--border-subtle); background: var(--bg-surface-subtle);'}
					onclick={() => panelStore.applyFail2BanPreset(item.id)}
				>
					<div class="flex items-center justify-between gap-2">
						<span class="text-xs font-semibold">{item.title}</span>
						<Badge tone={f2b.preset === item.id ? 'ok' : 'neutral'}>{item.badge}</Badge>
					</div>
					<p class="mt-2 font-mono text-xs font-medium">{item.summary}</p>
					<p class="mt-1 text-[11px] leading-relaxed" style="color: var(--text-secondary);">
						{item.detail}
					</p>
				</button>
			{/each}
		</div>
	</section>

	<!-- Jails Table -->
	<section class="vp-card overflow-hidden">
		<div
			class="flex items-center justify-between border-b px-5 py-4"
			style="border-color: var(--border-subtle);"
		>
			<div>
				<h3 class="text-sm font-semibold">Service Jails</h3>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Automatically monitors auth logs and injects drop rules directly into <code class="font-mono">{f2b.backend}</code>.
				</p>
			</div>
			<Badge tone="ok" dot>
				{f2b.jails.filter((j) => j.enabled).length} / {f2b.jails.length} active
			</Badge>
		</div>

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div class="vp-table-wrapper" role="region" aria-label="Fail2Ban Jails" tabindex="0">
			<table class="vp-table">
				<thead>
					<tr>
						<th scope="col">Jail</th>
						<th scope="col">Protected Service</th>
						<th scope="col">Policy (Retry / Window / Ban)</th>
						<th scope="col">Banned Now</th>
						<th scope="col">24h Blocks</th>
						<th scope="col">State</th>
						<th scope="col" class="text-right">Actions</th>
					</tr>
				</thead>
				<tbody>
					{#each f2b.jails as jail (jail.id)}
						<tr>
							<th scope="row" class="font-mono text-xs font-semibold">
								<span class="inline-flex items-center gap-1.5">
									<Shield size={13} style="color: {jail.enabled ? 'var(--ok)' : 'var(--text-muted)'};" />
									{jail.name}
								</span>
							</th>
							<td class="text-xs" style="color: var(--text-secondary);">{jail.service}</td>
							<td class="font-mono text-xs">
								{jail.maxRetry} tries / {jail.findTimeMins}m → {jail.banTimeMins}m
							</td>
							<td class="font-mono text-xs font-semibold">{jail.currentlyBanned}</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">
								{jail.totalBanned24h}
							</td>
							<td>
								<Badge tone={jail.enabled ? 'ok' : 'neutral'} dot>
									{jail.enabled ? 'Active' : 'Paused'}
								</Badge>
							</td>
							<td class="text-right">
								<div class="inline-flex items-center gap-1.5">
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5 text-xs"
										aria-label={`Tune ${jail.name}`}
										onclick={() => openEdit(jail)}
									>
										<SlidersHorizontal size={14} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-secondary text-xs"
										onclick={() => panelStore.toggleFail2BanJail(jail.id)}
									>
										{jail.enabled ? 'Pause' : 'Enable'}
									</button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>
</div>

<Modal
	open={editModalOpen}
	title={editingJail ? `Tune Jail: ${editingJail.name}` : 'Tune Jail'}
	subtitle="Adjust retry threshold, detection window, and ban duration."
	onclose={() => (editModalOpen = false)}
>
	<form class="space-y-4" onsubmit={saveJailPolicy}>
		<div class="grid gap-3 sm:grid-cols-3">
			<div class="space-y-1.5">
				<label for="f2b-retry" class="block text-xs font-medium">Max Retries</label>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					id="f2b-retry"
					type="number"
					min="1"
					max="50"
					class="vp-input font-mono"
					autofocus
					required
					bind:value={editMaxRetry}
				/>
			</div>
			<div class="space-y-1.5">
				<label for="f2b-find" class="block text-xs font-medium">Window (min)</label>
				<input
					id="f2b-find"
					type="number"
					min="1"
					max="1440"
					class="vp-input font-mono"
					required
					bind:value={editFindTime}
				/>
			</div>
			<div class="space-y-1.5">
				<label for="f2b-ban" class="block text-xs font-medium">Ban (min)</label>
				<input
					id="f2b-ban"
					type="number"
					min="5"
					max="43200"
					class="vp-input font-mono"
					required
					bind:value={editBanTime}
				/>
			</div>
		</div>
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (editModalOpen = false)}>
				Cancel
			</button>
			<button type="submit" class="vp-btn vp-btn-primary">Save Jail Policy</button>
		</div>
	</form>
</Modal>
