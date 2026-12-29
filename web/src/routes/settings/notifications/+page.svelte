<script lang="ts">
	import type { AlertChannel, SystemMailerConfig } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Bell, Mail, Play, Plus, Power, Save, ShieldCheck, Trash2 } from '@lucide/svelte';

	const mailer = $derived(panelStore.mailer);
	const localMailPluginActive = $derived(
		panelStore.plugins.some(
			(p) => p.id === 'mail-suite' && p.status === 'installed' && p.enabled
		)
	);

	let mailerMode = $state<SystemMailerConfig['mode']>('disabled');
	let mailerPreset = $state<SystemMailerConfig['providerPreset']>('resend');
	let mailerHost = $state('smtp.resend.com');
	let mailerPort = $state(587);
	let mailerEnc = $state<SystemMailerConfig['encryption']>('starttls');
	let mailerUser = $state('resend');
	let mailerFrom = $state('noreply@vpanel.dev');
	let mailerFromName = $state('vPanel Control Plane');
	let testRecipient = $state('admin@vpanel.dev');

	$effect(() => {
		mailerMode = mailer.mode;
		mailerPreset = mailer.providerPreset;
		mailerHost = mailer.host;
		mailerPort = mailer.port;
		mailerEnc = mailer.encryption;
		mailerUser = mailer.username;
		mailerFrom = mailer.fromAddress;
		mailerFromName = mailer.fromName;
	});

	const smtpPresets: Record<
		SystemMailerConfig['providerPreset'],
		{ label: string; host: string; port: number; enc: 'starttls' | 'tls' }
	> = {
		resend: { label: 'Resend', host: 'smtp.resend.com', port: 587, enc: 'starttls' },
		ses: { label: 'Amazon SES', host: 'email-smtp.ap-southeast-1.amazonaws.com', port: 587, enc: 'starttls' },
		postmark: { label: 'Postmark', host: 'smtp.postmarkapp.com', port: 587, enc: 'starttls' },
		brevo: { label: 'Brevo', host: 'smtp-relay.brevo.com', port: 587, enc: 'starttls' },
		custom: { label: 'Custom SMTP', host: '', port: 587, enc: 'starttls' }
	};

	function applySmtpPreset(preset: SystemMailerConfig['providerPreset']) {
		mailerPreset = preset;
		if (preset !== 'custom') {
			mailerHost = smtpPresets[preset].host;
			mailerPort = smtpPresets[preset].port;
			mailerEnc = smtpPresets[preset].enc;
		}
	}

	function saveMailerConfig(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateSystemMailer({
			mode: mailerMode,
			providerPreset: mailerPreset,
			host: mailerMode === 'local-mail-plugin' ? '127.0.0.1' : mailerHost.trim(),
			port: mailerMode === 'local-mail-plugin' ? 587 : Number(mailerPort) || 587,
			encryption: mailerEnc,
			username: mailerUser.trim(),
			fromAddress: mailerFrom.trim() || 'noreply@vpanel.dev',
			fromName: mailerFromName.trim() || 'vPanel'
		});
	}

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

<div class="space-y-6">
	<!-- Centralized System Outbound Transactional Mailer (Core + All Plugins) -->
	<form class="vp-card p-5 space-y-4" onsubmit={saveMailerConfig}>
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<div class="flex flex-wrap items-center gap-2">
					<Mail size={16} style="color: var(--accent);" />
					<h3 class="text-sm font-semibold">System Outbound Mailer (Shared SMTP)</h3>
					<Badge tone={panelStore.isSystemMailerReady() ? 'ok' : 'neutral'} dot>
						{panelStore.isSystemMailerReady() ? 'Ready' : 'Manual Fallback'}
					</Badge>
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					One central SMTP configuration shared by Core alerts, WHM Customer Password Reset, Welcome emails, and Backup failure notices — no duplicate SMTP setup inside plugins.
				</p>
			</div>
			<button type="submit" class="vp-btn vp-btn-primary text-xs shrink-0">
				<Save size={13} />
				Save Mailer
			</button>
		</div>

		<!-- 3 Mailer Modes -->
		<div class="grid gap-3 md:grid-cols-3">
			<button
				type="button"
				class="rounded-xl border p-3.5 text-left transition-colors"
				style={mailerMode === 'external-smtp'
					? 'border-color: var(--accent-border); background: var(--accent-soft);'
					: 'border-color: var(--border-subtle); background: var(--bg-surface-subtle);'}
				onclick={() => (mailerMode = 'external-smtp')}
			>
				<div class="flex items-center justify-between gap-2">
					<span class="text-xs font-semibold">External SMTP Relay</span>
					<Badge tone="accent">Recommended</Badge>
				</div>
				<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
					Resend, Amazon SES, Postmark, Brevo, or custom SMTP (works even if port 25 is blocked).
				</p>
			</button>

			<button
				type="button"
				class="rounded-xl border p-3.5 text-left transition-colors"
				style={mailerMode === 'local-mail-plugin'
					? 'border-color: var(--accent-border); background: var(--accent-soft);'
					: 'border-color: var(--border-subtle); background: var(--bg-surface-subtle);'}
				onclick={() => (mailerMode = 'local-mail-plugin')}
			>
				<div class="flex items-center justify-between gap-2">
					<span class="text-xs font-semibold">Local Mail Server Plugin</span>
					<Badge tone={localMailPluginActive ? 'ok' : 'warn'}>
						{localMailPluginActive ? 'Detected' : 'Not Installed'}
					</Badge>
				</div>
				<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
					Auto-routes system emails through local Postfix (<code class="font-mono">127.0.0.1:587</code>).
				</p>
			</button>

			<button
				type="button"
				class="rounded-xl border p-3.5 text-left transition-colors"
				style={mailerMode === 'disabled'
					? 'border-color: var(--accent-border); background: var(--accent-soft);'
					: 'border-color: var(--border-subtle); background: var(--bg-surface-subtle);'}
				onclick={() => (mailerMode = 'disabled')}
			>
				<div class="flex items-center justify-between gap-2">
					<span class="text-xs font-semibold">Disabled (Manual Links)</span>
					<Badge tone="neutral">No SMTP</Badge>
				</div>
				<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
					Password resets generate copyable one-time links to share via WhatsApp/Telegram.
				</p>
			</button>
		</div>

		{#if mailerMode === 'external-smtp'}
			<div class="space-y-3 pt-1">
				<div class="flex flex-wrap items-center gap-1.5">
					<span class="text-[11px] font-medium" style="color: var(--text-muted);">Presets:</span>
					{#each Object.entries(smtpPresets) as [key, info] (key)}
						<button
							type="button"
							class="vp-btn vp-btn-secondary py-1 text-[11px]"
							onclick={() => applySmtpPreset(key as SystemMailerConfig['providerPreset'])}
						>
							{info.label}
						</button>
					{/each}
				</div>

				<div class="grid gap-3 sm:grid-cols-3">
					<label class="block space-y-1 text-xs font-medium sm:col-span-2">
						<span>SMTP Host</span>
						<input type="text" required class="vp-input w-full font-mono text-xs" bind:value={mailerHost} />
					</label>
					<label class="block space-y-1 text-xs font-medium">
						<span>Port &amp; TLS</span>
						<div class="flex gap-1.5">
							<input type="number" class="vp-input w-20 font-mono text-xs" bind:value={mailerPort} />
							<select class="vp-input flex-1 font-mono text-xs" bind:value={mailerEnc}>
								<option value="starttls">STARTTLS</option>
								<option value="tls">TLS</option>
							</select>
						</div>
					</label>
				</div>

				<div class="grid gap-3 sm:grid-cols-3">
					<label class="block space-y-1 text-xs font-medium">
						<span>SMTP Username</span>
						<input type="text" class="vp-input w-full font-mono text-xs" bind:value={mailerUser} />
					</label>
					<label class="block space-y-1 text-xs font-medium">
						<span>From Address</span>
						<input type="email" required class="vp-input w-full font-mono text-xs" bind:value={mailerFrom} />
					</label>
					<label class="block space-y-1 text-xs font-medium">
						<span>From Name</span>
						<input type="text" class="vp-input w-full text-xs" bind:value={mailerFromName} />
					</label>
				</div>
			</div>
		{:else if mailerMode === 'local-mail-plugin'}
			<div
				class="rounded-xl border p-3.5 flex items-center gap-2.5 text-xs"
				style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
			>
				<ShieldCheck size={15} style="color: {localMailPluginActive ? 'var(--ok)' : 'var(--warn)'};" />
				<span>
					{#if localMailPluginActive}
						Local <strong>Mail Server Suite</strong> detected. System emails will send from <code class="font-mono">{mailerFrom}</code> via <code class="font-mono">127.0.0.1:587</code> with automatic DKIM signing.
					{:else}
						<strong>Mail Server Suite</strong> is not active on this server yet. Install it in <a href="/plugins" class="underline">Plugin Store</a> or switch to External SMTP Relay.
					{/if}
				</span>
			</div>
		{/if}

		{#if mailerMode !== 'disabled'}
			<div
				class="flex flex-col gap-2 border-t pt-3 sm:flex-row sm:items-center sm:justify-between"
				style="border-color: var(--border-subtle);"
			>
				<div class="flex items-center gap-2">
					<input
						type="email"
						aria-label="Test email recipient"
						placeholder="admin@vpanel.dev"
						class="vp-input w-56 font-mono text-xs"
						bind:value={testRecipient}
					/>
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-xs"
						onclick={() => panelStore.sendSystemTestEmail(testRecipient)}
					>
						<Play size={12} />
						Send Test Email
					</button>
				</div>
				{#if mailer.lastTested}
					<span class="font-mono text-[11px]" style="color: var(--text-muted);">
						Last verified: {mailer.lastTested}
					</span>
				{/if}
			</div>
		{/if}
	</form>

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
						onclick={async () => {
							const ok = await confirmStore.ask({
								title: 'Delete Alert Channel?',
								description:
									'Stops sending security, backup, and downtime alerts to this notification destination.',
								target: `${ch.name} (${ch.type})`,
								confirmLabel: 'Delete Channel'
							});
							if (ok) panelStore.removeAlertChannel(ch.id);
						}}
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
