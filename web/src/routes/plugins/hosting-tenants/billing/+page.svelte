<script lang="ts">
	import {
		fetchLiveHostingBilling,
		resolveLiveApiBase,
		rotateLiveHostingBillingKey,
		updateLiveHostingBilling,
		type LiveBillingConfig,
		type LiveBillingLog
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Copy, KeyRound, Play, RefreshCw, Save, ShieldCheck } from '@lucide/svelte';

	let callbackUrl = $state('');
	let rotatedSecret = $state<string | null>(null);
	let liveBase = $state<string | null>(null);
	let liveConfig = $state<LiveBillingConfig | null>(null);
	let liveLogs = $state<LiveBillingLog[]>([]);
	let cgroupV2Supported = $state(false);
	let billingLoaded = false;

	async function loadLiveBilling(base: string) {
		const res = await fetchLiveHostingBilling(base);
		if (!res || !res.ok) return;
		liveBase = base;
		liveConfig = res.config;
		liveLogs = res.logs;
		cgroupV2Supported = res.cgroupV2Supported;
		callbackUrl = res.config.webhookUrl;
	}

	$effect(() => {
		if (billingLoaded) return;
		billingLoaded = true;
		callbackUrl = panelStore.hosting.billingWebhookUrl;
		const base = resolveLiveApiBase();
		if (base !== null) {
			void loadLiveBilling(base);
		}
	});

	const activeKeyPrefix = $derived(
		liveConfig ? liveConfig.apiKeyPrefix : panelStore.hosting.provisioningApiKeyPrefix
	);
	const cgroupDefault = $derived(
		liveConfig ? liveConfig.cgroupIsolationDefault : panelStore.hosting.cgroupIsolationDefault
	);
	const displayLogs = $derived(liveConfig ? liveLogs : panelStore.hosting.billingLogs);

	const endpoint = $derived(
		`https://${panelStore.system.hostname}:${panelStore.settings.panelPort}/api/v1/billing/provision`
	);

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
		} catch {
			// ignore in headless
		}
		toastStore.push(`${label} copied`, { tone: 'ok' });
	}

	async function saveBillingSettings(e: SubmitEvent) {
		e.preventDefault();
		if (liveBase !== null) {
			const res = await updateLiveHostingBilling({ webhookUrl: callbackUrl.trim() }, liveBase);
			if (res.ok && res.config) liveConfig = res.config;
			toastStore.push(res.ok ? 'Saved billing webhook URL' : 'Save failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			return;
		}
		panelStore.updateHostingBillingConfig({ billingWebhookUrl: callbackUrl.trim() });
	}

	async function handleRotateKey() {
		const ok = await confirmStore.ask({
			title: 'Rotate WHMCS / FOSSBilling API Key?',
			description: 'Immediately invalidates the previous billing provisioning key.',
			target: activeKeyPrefix,
			consequence: 'Update your WHMCS/FOSSBilling server module with the newly generated key.',
			confirmLabel: 'Rotate API Key'
		});
		if (!ok) return;
		if (liveBase !== null) {
			const res = await rotateLiveHostingBillingKey(liveBase);
			if (res.ok && res.apiKey) {
				rotatedSecret = res.apiKey;
				await loadLiveBilling(liveBase);
				toastStore.push(res.message, { tone: 'ok' });
			} else {
				toastStore.push('Rotation failed', { description: res.message, tone: 'danger' });
			}
			return;
		}
		rotatedSecret = panelStore.rotateHostingBillingKey();
	}

	async function handleToggleCgroupDefault() {
		if (liveBase !== null) {
			const res = await updateLiveHostingBilling(
				{ cgroupIsolationDefault: !cgroupDefault },
				liveBase
			);
			if (res.ok && res.config) liveConfig = res.config;
			toastStore.push(res.message, { tone: res.ok ? 'ok' : 'danger' });
			return;
		}
		panelStore.updateHostingBillingConfig({
			cgroupIsolationDefault: !panelStore.hosting.cgroupIsolationDefault
		});
	}
</script>

<div class="space-y-5">
	<section class="vp-card p-5 space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="flex items-center gap-2">
				<KeyRound size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">WHMCS / FOSSBilling / Blesta Provisioning API</h3>
			</div>
			<Badge tone="ok" dot>REST + HMAC-SHA256</Badge>
		</div>
		<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
			Automate account provisioning, overdue suspension, package upgrades, and customer SSO directly from WHMCS, Blesta, or FOSSBilling.
		</p>

		<div class="space-y-2">
			<span class="block text-xs font-medium">Dedicated Port Isolation (Admin vs Customer)</span>
			<div class="grid gap-2 sm:grid-cols-2 font-mono text-xs">
				<div class="vp-card-subtle flex items-center justify-between p-3">
					<span style="color: var(--text-muted);">Admin vPanel / WHM</span>
					<Badge tone="accent">:{panelStore.settings.panelPort} (VPN/Allowlist)</Badge>
				</div>
				<div class="vp-card-subtle flex items-center justify-between p-3">
					<span style="color: var(--text-muted);">Customer Hosting Portal</span>
					<Badge tone="ok">:{panelStore.settings.customerPortalPort} (Public HTTPS)</Badge>
				</div>
			</div>
		</div>

		<div class="space-y-2">
			<span class="block text-xs font-medium">Inbound Provisioning Endpoint</span>
			<div class="flex items-center gap-2">
				<input type="text" readonly class="vp-input flex-1 font-mono text-xs" value={endpoint} />
				<button
					type="button"
					class="vp-btn vp-btn-secondary shrink-0 text-xs"
					onclick={() => void copyText(endpoint, 'Provisioning endpoint')}
				>
					<Copy size={13} />
					Copy
				</button>
			</div>
		</div>

		<!-- API Key Rotation -->
		<div
			class="rounded-xl border p-4 space-y-3"
			style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
		>
			<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
				<div>
					<p class="text-xs font-semibold">WHM Provisioning API Key (AES-256-GCM)</p>
					<p class="mt-0.5 font-mono text-[11px]" style="color: var(--text-secondary);">
						Active key prefix: {activeKeyPrefix} · Header: <code>X-vPanel-Billing-Key</code>
					</p>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs shrink-0"
					onclick={() => void handleRotateKey()}
				>
					<RefreshCw size={13} />
					Rotate API Key
				</button>
			</div>

			{#if rotatedSecret}
				<div class="rounded-lg p-3 space-y-1.5" style="background: var(--ok-soft);">
					<p class="text-[11px] font-semibold" style="color: var(--ok);">
						New API Key (copy once — update in WHMCS server module):
					</p>
					<div class="flex items-center gap-2">
						<input type="text" readonly class="vp-input flex-1 font-mono text-xs" value={rotatedSecret} />
						<button
							type="button"
							class="vp-btn vp-btn-secondary shrink-0 text-xs"
							onclick={() => void copyText(rotatedSecret ?? '', 'WHM API Key')}
						>
							<Copy size={12} />
							Copy
						</button>
					</div>
				</div>
			{/if}
		</div>

		<!-- Editable Callback URL & Default Isolation -->
		<form class="space-y-3 pt-1" onsubmit={saveBillingSettings}>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Billing Callback Webhook URL</span>
				<div class="flex flex-col gap-2 sm:flex-row">
					<input
						type="url"
						required
						class="vp-input flex-1 font-mono text-xs"
						bind:value={callbackUrl}
					/>
					<button type="submit" class="vp-btn vp-btn-primary text-xs shrink-0">
						<Save size={13} />
						Save URL
					</button>
				</div>
			</label>

			<div class="flex items-center justify-between pt-2 text-xs">
				<span class="inline-flex items-center gap-1.5" style="color: var(--ok);">
					<ShieldCheck size={14} />
					Mandatory cgroups v2 slice + hard disk quota (HTTP 507) on all API-created accounts
					{#if liveConfig && cgroupV2Supported}
						<Badge tone="ok">cgroupfs v2 Live</Badge>
					{/if}
				</span>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					onclick={() => void handleToggleCgroupDefault()}
				>
					{cgroupDefault ? 'Enforced' : 'Optional'}
				</button>
			</div>
		</form>
	</section>

	<!-- Live Billing Provisioning Simulator & Logs -->
	<section class="vp-card p-5 space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<h3 class="text-sm font-semibold">Live Provisioning Simulator &amp; API Logs</h3>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Verify your WHMCS / FOSSBilling integration with simulated provisioning commands.
				</p>
			</div>
			<div class="flex flex-wrap gap-1.5">
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					onclick={() => panelStore.simulateBillingProvision('create')}
				>
					<Play size={12} />
					Test CreateAccount
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					onclick={() => panelStore.simulateBillingProvision('suspend')}
				>
					<Play size={12} />
					Test Suspend
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					onclick={() => panelStore.simulateBillingProvision('upgrade')}
				>
					<Play size={12} />
					Test Upgrade
				</button>
			</div>
		</div>

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Billing provisioning logs" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Timestamp</th>
						<th>Provider</th>
						<th>Action</th>
						<th>Account</th>
						<th>Status</th>
					</tr>
				</thead>
				<tbody>
					{#if displayLogs.length === 0}
						<tr>
							<td colspan="5" class="py-8 text-center text-xs" style="color: var(--text-muted);">
								No billing API calls recorded yet. Call <code class="font-mono">POST /api/v1/billing/provision</code> with <code class="font-mono">X-vPanel-Billing-Key</code> to provision automatically.
							</td>
						</tr>
					{:else}
						{#each displayLogs as log (log.id)}
							<tr>
								<th scope="row" class="font-mono text-xs font-medium">{log.timestamp}</th>
								<td><Badge tone="accent">{log.provider}</Badge></td>
								<td class="text-xs">{log.action}</td>
								<td class="font-mono text-xs">{log.account}</td>
								<td>
									<Badge tone={log.status === 'ok' ? 'ok' : 'danger'} dot>
										{log.status === 'ok' ? '200 OK' : 'Error'}
									</Badge>
								</td>
							</tr>
						{/each}
					{/if}
				</tbody>
			</table>
		</div>
	</section>
</div>
