<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { uptimeStore } from '#lib/stores/uptime.svelte';
	import { BellRing, CheckCircle2, Save, Send, ShieldAlert } from '@lucide/svelte';

	let enabled = $state(uptimeStore.state.alertConfig.enabled);
	let channelType = $state<'telegram' | 'discord' | 'slack' | 'webhook'>(
		uptimeStore.state.alertConfig.channelType
	);
	let target = $state('');
	let notifyOnDown = $state(uptimeStore.state.alertConfig.notifyOnDown);
	let notifyOnRecovery = $state(uptimeStore.state.alertConfig.notifyOnRecovery);
	let saving = $state(false);
	let testing = $state(false);

	$effect(() => {
		const cfg = uptimeStore.state.alertConfig;
		enabled = cfg.enabled;
		channelType = cfg.channelType;
		notifyOnDown = cfg.notifyOnDown;
		notifyOnRecovery = cfg.notifyOnRecovery;
	});

	async function handleSave(e: SubmitEvent) {
		e.preventDefault();
		saving = true;
		await uptimeStore.saveAlerts({
			enabled,
			channelType,
			target: target.trim() || undefined,
			notifyOnDown,
			notifyOnRecovery
		});
		saving = false;
		target = '';
	}

	async function handleTest() {
		testing = true;
		await uptimeStore.sendTestAlert();
		testing = false;
	}
</script>

<div class="space-y-5">
	<!-- Alert Configuration Card -->
	<form class="vp-card p-5 space-y-4" onsubmit={handleSave}>
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<div class="flex flex-wrap items-center gap-2">
					<BellRing size={15} style="color: var(--accent);" />
					<h3 class="text-sm font-semibold">Downtime &amp; Recovery Notifications</h3>
					<Badge tone={enabled ? 'ok' : 'neutral'} dot>
						{enabled ? 'Alerts Active' : 'Disabled'}
					</Badge>
					{#if uptimeStore.state.alertConfig.hasTarget}
						<Badge tone="info">Secret Saved (0600)</Badge>
					{/if}
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Send instant alerts when any monitored external or internal endpoint transitions between UP and DOWN.
				</p>
			</div>
			<div class="flex items-center gap-2 shrink-0">
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					disabled={testing || !uptimeStore.state.alertConfig.hasTarget}
					onclick={() => void handleTest()}
				>
					<Send size={13} />
					{testing ? 'Sending…' : 'Send Test'}
				</button>
				<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={saving}>
					<Save size={13} />
					{saving ? 'Saving…' : 'Save Settings'}
				</button>
			</div>
		</div>

		<div class="grid gap-3 md:grid-cols-2 text-xs">
			<label class="block space-y-1 font-medium">
				<span>Notification Channel</span>
				<select class="vp-input w-full" bind:value={channelType}>
					<option value="telegram">Telegram Bot API (BOT_TOKEN|CHAT_ID)</option>
					<option value="discord">Discord Webhook URL</option>
					<option value="slack">Slack Incoming Webhook URL</option>
					<option value="webhook">Generic JSON Webhook URL</option>
				</select>
			</label>
			<label class="block space-y-1 font-medium">
				<span>Target Endpoint / Bot Token (stored chmod 0600)</span>
				<input
					type="password"
					autocomplete="new-password"
					placeholder={uptimeStore.state.alertConfig.targetPreview
						? `Saved (${uptimeStore.state.alertConfig.targetPreview}) — enter to replace`
						: channelType === 'telegram'
							? '123456:ABC-DEF|987654321'
							: 'https://discord.com/api/webhooks/...'}
					class="vp-input w-full font-mono"
					bind:value={target}
				/>
			</label>
		</div>

		<div class="flex flex-wrap items-center gap-5 text-xs">
			<label class="inline-flex items-center gap-2">
				<input type="checkbox" bind:checked={enabled} class="size-4 accent-indigo-500" />
				<span>Enable uptime notifications</span>
			</label>
			<label class="inline-flex items-center gap-2">
				<input type="checkbox" bind:checked={notifyOnDown} class="size-4 accent-indigo-500" />
				<span>Alert on DOWN</span>
			</label>
			<label class="inline-flex items-center gap-2">
				<input type="checkbox" bind:checked={notifyOnRecovery} class="size-4 accent-indigo-500" />
				<span>Alert on RECOVERY</span>
			</label>
		</div>
	</form>

	<!-- Incident History Table -->
	<div class="space-y-2.5">
		<h4 class="text-xs font-semibold uppercase tracking-wide" style="color: var(--text-secondary);">
			Recent Incident Log ({uptimeStore.state.incidents.length})
		</h4>
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Uptime incident history" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Time</th>
						<th>Monitor</th>
						<th>Event</th>
						<th>Details</th>
						<th class="text-right">Alert</th>
					</tr>
				</thead>
				<tbody>
					{#if uptimeStore.state.incidents.length === 0}
						<tr>
							<td colspan="5" class="py-10 text-center text-xs" style="color: var(--text-muted);">
								<CheckCircle2 size={20} class="mx-auto mb-2" style="color: var(--ok);" />
								Zero downtime incidents recorded.
							</td>
						</tr>
					{:else}
						{#each uptimeStore.state.incidents as inc (inc.id)}
							<tr>
								<th scope="row" class="font-mono text-xs whitespace-nowrap">{inc.timestamp}</th>
								<td>
									<div class="text-xs font-medium">{inc.monitorName}</div>
									<div class="font-mono text-[11px]" style="color: var(--text-muted);">{inc.target}</div>
								</td>
								<td>
									{#if inc.event === 'down'}
										<Badge tone="danger" dot>
											<ShieldAlert size={11} />
											DOWN
										</Badge>
									{:else}
										<Badge tone="ok" dot>RECOVERED</Badge>
									{/if}
								</td>
								<td class="text-xs" style="color: var(--text-secondary);">{inc.message}</td>
								<td class="text-right">
									<Badge tone={inc.notified ? 'ok' : 'neutral'}>
										{inc.notified ? 'Sent' : 'Logged'}
									</Badge>
								</td>
							</tr>
						{/each}
					{/if}
				</tbody>
			</table>
		</div>
	</div>
</div>
