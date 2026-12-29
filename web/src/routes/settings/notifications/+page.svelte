<script lang="ts">
	import type { AlertChannel } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Bell, Play, Plus, Power, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let name = $state('');
	let type = $state<AlertChannel['type']>('whatsapp');
	let gateway = $state<NonNullable<AlertChannel['gateway']>>('waha');
	let target = $state('');
	let selectedEvents = $state<string[]>([
		'server.offline',
		'security.critical_cve',
		'backup.failed'
	]);

	const availableEvents = [
		{ id: 'server.offline', label: 'Server Offline / High Load' },
		{ id: 'security.critical_cve', label: 'Critical OS or Docker Image CVE' },
		{ id: 'fail2ban.spike', label: 'Fail2Ban Intrusion Spike' },
		{ id: 'backup.failed', label: 'Encrypted Backup Failure' },
		{ id: 'plugin.permission_diff', label: 'Plugin Update Permission Diff' }
	];

	function toggleEvent(evId: string) {
		if (selectedEvents.includes(evId)) {
			selectedEvents = selectedEvents.filter((e) => e !== evId);
		} else {
			selectedEvents = [...selectedEvents, evId];
		}
	}

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || !target.trim()) return;
		panelStore.addAlertChannel({
			name,
			type,
			gateway: type === 'whatsapp' ? gateway : undefined,
			target,
			events: selectedEvents
		});
		name = '';
		target = '';
		addOpen = false;
	}

	const targetLabel = $derived(
		type === 'whatsapp'
			? 'WhatsApp Number / Group ID (e.g. 6281234567890)'
			: type === 'telegram'
				? 'Telegram Bot Chat ID (e.g. -10029481022)'
				: type === 'email'
					? 'Recipient Email Address'
					: 'Destination Webhook URL'
	);

	const targetPlaceholder = $derived(
		type === 'whatsapp'
			? '6281234567890'
			: type === 'telegram'
				? 'chat_id: -10029481022'
				: type === 'discord'
					? 'https://discord.com/api/webhooks/...'
					: type === 'email'
						? 'ops@vpanel.dev'
						: 'https://hooks.slack.com/services/...'
	);
</script>

<div class="space-y-5">
	<section class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Bell size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">Alert Channels &amp; SIEM Webhooks</h3>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Receive instant notifications on <strong>Telegram, WhatsApp (Meta Cloud / WAHA / Fonnte), Discord, Slack, Email</strong>, or custom SIEM Webhooks when critical security or uptime events occur.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Add Channel
		</button>
	</section>

	<div class="space-y-3">
		{#each panelStore.alertChannels as ch (ch.id)}
			<article class="vp-card p-4 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
				<div class="space-y-1.5 min-w-0">
					<div class="flex flex-wrap items-center gap-2">
						<span class="text-sm font-semibold">{ch.name}</span>
						<Badge tone="accent">
							{ch.type === 'whatsapp' && ch.gateway
								? `WHATSAPP · ${ch.gateway.toUpperCase()}`
								: ch.type.toUpperCase()}
						</Badge>
						<Badge tone={ch.enabled ? 'ok' : 'neutral'} dot>
							{ch.enabled ? 'Active' : 'Paused'}
						</Badge>
					</div>
					<p class="truncate font-mono text-xs" style="color: var(--text-secondary);">
						{ch.target}
					</p>
					<div class="flex flex-wrap items-center gap-1.5 pt-0.5">
						{#each ch.events as ev (ev)}
							<span
								class="rounded px-1.5 py-0.5 font-mono text-[10px]"
								style="background: var(--bg-surface-subtle); color: var(--text-muted);"
							>
								{ev}
							</span>
						{/each}
						{#if ch.lastTested}
							<span class="text-[11px]" style="color: var(--text-muted);">
								· Last test: {ch.lastTested}
							</span>
						{/if}
					</div>
				</div>

				<div class="flex items-center gap-1.5 shrink-0">
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-xs"
						onclick={() => panelStore.testAlertChannel(ch.id)}
					>
						<Play size={12} />
						Test
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-ghost p-2"
						aria-label={`Toggle ${ch.name}`}
						onclick={() => panelStore.toggleAlertChannel(ch.id)}
					>
						<Power size={14} />
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-ghost p-2"
						aria-label={`Delete ${ch.name}`}
						onclick={() => panelStore.removeAlertChannel(ch.id)}
					>
						<Trash2 size={14} style="color: var(--danger);" />
					</button>
				</div>
			</article>
		{/each}
	</div>
</div>

<Modal
	open={addOpen}
	title="Add Alert Notification Channel"
	subtitle="Configure where vPanel dispatches critical security & infrastructure alerts."
	onclose={() => (addOpen = false)}
>
	<form id="add-alert-form" class="space-y-4" onsubmit={handleAdd}>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Channel Name</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					placeholder="SRE Slack #alerts"
					class="vp-input w-full"
					bind:value={name}
				/>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Provider</span>
				<select class="vp-input w-full" bind:value={type}>
					<option value="whatsapp">WhatsApp (Meta Cloud / WAHA / Fonnte)</option>
					<option value="telegram">Telegram Bot</option>
					<option value="discord">Discord Webhook</option>
					<option value="slack">Slack Webhook</option>
					<option value="webhook">Custom SIEM Webhook (HMAC)</option>
					<option value="email">SMTP Email</option>
				</select>
			</label>
		</div>

		{#if type === 'whatsapp'}
			<label class="block space-y-1.5 text-xs font-medium">
				<span>WhatsApp Gateway Provider</span>
				<select class="vp-input w-full" bind:value={gateway}>
					<option value="waha">WAHA / Evolution API (Self-Hosted)</option>
					<option value="meta-cloud">Meta WhatsApp Cloud API (Official)</option>
					<option value="fonnte">Fonnte Gateway (Indonesia)</option>
				</select>
			</label>
		{/if}

		<label class="block space-y-1.5 text-xs font-medium">
			<span>{targetLabel}</span>
			<input
				type="text"
				required
				placeholder={targetPlaceholder}
				class="vp-input w-full font-mono"
				bind:value={target}
			/>
		</label>

		<div class="space-y-2">
			<span class="block text-xs font-medium">Trigger Events</span>
			<div class="grid gap-2 sm:grid-cols-2">
				{#each availableEvents as ev (ev.id)}
					<label
						class="flex items-center gap-2 rounded-lg border px-3 py-2 text-xs cursor-pointer"
						style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
					>
						<input
							type="checkbox"
							class="size-3.5 accent-indigo-500"
							checked={selectedEvents.includes(ev.id)}
							onchange={() => toggleEvent(ev.id)}
						/>
						<span>{ev.label}</span>
					</label>
				{/each}
			</div>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="add-alert-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Save Channel
		</button>
	{/snippet}
</Modal>
