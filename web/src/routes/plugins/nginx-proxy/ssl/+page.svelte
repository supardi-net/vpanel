<script lang="ts">
	import {
		fetchLiveNginxAcmeConfig,
		issueLiveNginxAcmeCert,
		renewDueLiveNginxAcmeCerts,
		updateLiveNginxAcmeConfig,
		type LiveNginxAcmeConfig
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		AlertTriangle,
		CheckCircle2,
		Lock,
		Plus,
		RefreshCw,
		Save,
		Settings2,
		ShieldCheck
	} from '@lucide/svelte';

	// ACME v2 Auto-Renew Policy State
	let acmeConfig = $state<LiveNginxAcmeConfig | null>(null);
	let acmeEmail = $state('admin@vpanel.test');
	let acmeStaging = $state(false);
	let acmeChallenge = $state<'http-01' | 'dns-01-cloudflare'>('http-01');
	let acmeAutoRenew = $state(true);
	let acmeRenewDays = $state(30);
	let acmeSyncMail = $state(true);
	let acmeCfToken = $state('');
	let savingPolicy = $state(false);
	let checkingRenew = $state(false);

	// Issue SSL Modal State (HTTP-01 Webroot or DNS-01 Wildcard or Local PKI)
	let issueOpen = $state(false);
	let issueDomain = $state('');
	let issueChallenge = $state<'http-01' | 'dns-01-cloudflare' | 'local-pki'>('http-01');
	let issueWildcard = $state(false);
	let issueStaging = $state(false);
	let issueEmail = $state('admin@vpanel.test');
	let issueCfToken = $state('');
	let issuing = $state(false);
	let issueResult = $state<{ domain: string; mode: string; certPath: string } | null>(null);

	async function loadAcmeConfig() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		const cfg = await fetchLiveNginxAcmeConfig(panelStore.liveApiBase, panelStore.liveNodeId());
		if (cfg) {
			acmeConfig = cfg;
			if (cfg.email) {
				acmeEmail = cfg.email;
				issueEmail = cfg.email;
			}
			acmeStaging = cfg.staging;
			issueStaging = cfg.staging;
			acmeChallenge = cfg.preferredChallenge;
			acmeAutoRenew = cfg.autoRenewEnabled;
			acmeRenewDays = cfg.renewBeforeDays;
			acmeSyncMail = cfg.syncMailTls;
		}
	}

	$effect(() => {
		const isLive = panelStore.backendMode === 'live' && panelStore.liveApiBase !== null;
		const srv = panelStore.activeServerId;
		if (isLive && srv) {
			void loadAcmeConfig();
		}
	});

	async function handleSaveAcmePolicy(e: SubmitEvent) {
		e.preventDefault();
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingPolicy = true;
			const res = await updateLiveNginxAcmeConfig(
				panelStore.liveApiBase,
				{
					email: acmeEmail.trim(),
					staging: acmeStaging,
					preferredChallenge: acmeChallenge,
					autoRenewEnabled: acmeAutoRenew,
					renewBeforeDays: Number(acmeRenewDays) || 30,
					syncMailTls: acmeSyncMail,
					cloudflareApiToken: acmeCfToken.trim() || undefined
				},
				panelStore.liveNodeId()
			);
			savingPolicy = false;
			if (!res.ok) {
				toastStore.push('Failed saving ACME policy', { description: res.message, tone: 'danger' });
				return;
			}
			if (res.config) acmeConfig = res.config;
			acmeCfToken = '';
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		toastStore.push('ACME v2 Auto-Renew policy saved', { tone: 'ok' });
	}

	async function handleRunDueRenew() {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			checkingRenew = true;
			const res = await renewDueLiveNginxAcmeCerts(
				panelStore.liveApiBase,
				{ force: false },
				panelStore.liveNodeId()
			);
			checkingRenew = false;
			if (res.state) {
				await panelStore.refreshLiveServer(panelStore.activeServerId);
			}
			await loadAcmeConfig();
			toastStore.push(res.ok ? 'ACME auto-renew pass complete' : 'ACME auto-renew finished with warnings', {
				description: res.message,
				tone: res.ok ? 'ok' : 'warn'
			});
			return;
		}
		toastStore.push('Checked all certificates — 0 due for renewal', { tone: 'ok' });
	}

	async function handleIssueCert(e: SubmitEvent) {
		e.preventDefault();
		if (!issueDomain.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			issuing = true;
			const res = await issueLiveNginxAcmeCert(
				panelStore.liveApiBase,
				{
					domain: issueDomain.trim(),
					challenge: issueChallenge,
					wildcard: issueWildcard,
					staging: issueStaging,
					email: issueEmail.trim() || undefined,
					cloudflareApiToken: issueCfToken.trim() || undefined
				},
				panelStore.liveNodeId()
			);
			issuing = false;
			if (!res.ok) {
				toastStore.push('SSL issuance failed', { description: res.message, tone: 'danger' });
				return;
			}
			issueResult = {
				domain: res.domain ?? issueDomain.trim(),
				mode: res.mode ?? issueChallenge,
				certPath: res.certPath ?? ''
			};
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			await loadAcmeConfig();
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		issueResult = {
			domain: issueWildcard ? `*.${issueDomain.trim()}` : issueDomain.trim(),
			mode: issueChallenge,
			certPath: `/etc/vpanel/certs/${issueDomain.trim()}.crt`
		};
		toastStore.push(`Issued SSL certificate for ${issueResult.domain}`, { tone: 'ok' });
	}

	const tlsIssues = $derived(
		panelStore.nginx.sites.filter(
			(s) =>
				s.ssl.enabled &&
				(s.ssl.tlsStatus === 'san-mismatch' ||
					s.ssl.tlsStatus === 'expired' ||
					s.ssl.tlsStatus === 'missing-cert')
		)
	);
</script>

<div class="space-y-5">
	<div class="flex flex-col justify-between gap-3 lg:flex-row lg:items-center">
		<div class="min-w-0">
			<h3 class="text-sm font-semibold">SSL / TLS Certificates (ACME)</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Real-time X.509 certificate inspection (RFC 6125 SAN matching), Let's Encrypt HTTP-01 / Cloudflare DNS-01 issuance, and automated background renewal.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2 shrink-0 lg:flex-nowrap lg:justify-end">
			<button
				type="button"
				class="vp-btn vp-btn-secondary whitespace-nowrap text-xs"
				onclick={() => {
					issueResult = null;
					issueOpen = true;
				}}
			>
				<Plus size={14} />
				Issue SSL Certificate
			</button>
			<button
				type="button"
				class="vp-btn vp-btn-secondary whitespace-nowrap text-xs"
				onclick={() => void panelStore.verifyNginxTls()}
			>
				<ShieldCheck size={14} />
				Verify TLS
			</button>
			<button
				type="button"
				class="vp-btn vp-btn-primary whitespace-nowrap text-xs"
				onclick={() => void panelStore.renewNginxSsl(undefined, true)}
			>
				<RefreshCw size={14} />
				Renew All Certificates
			</button>
		</div>
	</div>

	<!-- ACME v2 Auto-Renew Policy Engine Card -->
	<form class="vp-card p-5 space-y-4" onsubmit={handleSaveAcmePolicy}>
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<div class="flex flex-wrap items-center gap-2">
					<Settings2 size={15} style="color: var(--accent);" />
					<h4 class="text-xs font-semibold uppercase tracking-wide">ACME v2 Auto-Renew Engine</h4>
					<Badge tone={acmeAutoRenew ? 'ok' : 'neutral'} dot>
						{acmeAutoRenew ? 'Scheduler Active (12h)' : 'Paused'}
					</Badge>
					{#if acmeStaging}
						<Badge tone="warn">Let's Encrypt Staging CA</Badge>
					{:else}
						<Badge tone="info">Let's Encrypt Production</Badge>
					{/if}
					{#if acmeConfig?.hasCloudflareToken}
						<Badge tone="ok">Cloudflare Token (0600)</Badge>
					{/if}
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Every vhost automatically serves <code class="font-mono">/.well-known/acme-challenge/</code> from
					<code class="font-mono">{acmeConfig?.acmeWebroot ?? '/var/www/vpanel-acme'}</code> without breaking HTTP → HTTPS redirects.
				</p>
			</div>
			<div class="flex flex-wrap items-center gap-2 shrink-0">
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					disabled={checkingRenew}
					onclick={() => void handleRunDueRenew()}
				>
					<RefreshCw size={13} class={checkingRenew ? 'animate-spin' : ''} />
					{checkingRenew ? 'Checking…' : 'Check & Renew Due'}
				</button>
				<button type="submit" class="vp-btn vp-btn-primary text-xs" disabled={savingPolicy}>
					<Save size={13} />
					{savingPolicy ? 'Saving…' : 'Save ACME Policy'}
				</button>
			</div>
		</div>

		<div class="grid gap-3 md:grid-cols-4 text-xs">
			<label class="block space-y-1 font-medium">
				<span>ACME Contact Email</span>
				<input
					type="email"
					placeholder="admin@yourdomain.com"
					class="vp-input w-full font-mono"
					bind:value={acmeEmail}
				/>
			</label>
			<label class="block space-y-1 font-medium">
				<span>Default Challenge</span>
				<select class="vp-input w-full" bind:value={acmeChallenge}>
					<option value="http-01">HTTP-01 Webroot (Standard)</option>
					<option value="dns-01-cloudflare">Cloudflare DNS-01 (Wildcard)</option>
				</select>
			</label>
			<label class="block space-y-1 font-medium">
				<span>Renew Window (days left)</span>
				<input
					type="number"
					min="7"
					max="60"
					class="vp-input w-full font-mono"
					bind:value={acmeRenewDays}
				/>
			</label>
			<label class="block space-y-1 font-medium">
				<span>Cloudflare API Token (chmod 0600)</span>
				<input
					type="password"
					autocomplete="new-password"
					placeholder={acmeConfig?.hasCloudflareToken ? 'Saved — enter to rotate' : 'Optional DNS:Edit token'}
					class="vp-input w-full font-mono"
					bind:value={acmeCfToken}
				/>
			</label>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-3 pt-1 text-xs">
			<div class="flex flex-wrap items-center gap-4">
				<label class="inline-flex items-center gap-2">
					<input type="checkbox" bind:checked={acmeAutoRenew} class="size-4 accent-indigo-500" />
					<span>Background auto-renew when &le; {acmeRenewDays} days left</span>
				</label>
				<label class="inline-flex items-center gap-2">
					<input type="checkbox" bind:checked={acmeStaging} class="size-4 accent-indigo-500" />
					<span>Use Let's Encrypt Staging CA (test rate-limits safely)</span>
				</label>
				<label class="inline-flex items-center gap-2">
					<input type="checkbox" bind:checked={acmeSyncMail} class="size-4 accent-indigo-500" />
					<span>Reload Postfix &amp; Dovecot TLS after renewal</span>
				</label>
			</div>
			{#if acmeConfig?.lastRenewRunAt}
				<span class="inline-flex items-center gap-1.5 font-mono text-[11px]" style="color: var(--text-muted);">
					<CheckCircle2 size={12} style="color: var(--ok);" />
					Last run {acmeConfig.lastRenewRunAt}: {acmeConfig.lastRenewSummary}
				</span>
			{/if}
		</div>
	</form>

	{#if tlsIssues.length > 0}
		<div
			class="rounded-xl border p-4 space-y-1.5"
			style="background: var(--danger-soft); border-color: var(--danger); color: var(--danger);"
		>
			<p class="flex items-center gap-1.5 text-xs font-semibold">
				<AlertTriangle size={14} />
				{tlsIssues.length} domain(s) have TLS certificate errors
			</p>
			<ul class="list-disc pl-5 text-xs space-y-1">
				{#each tlsIssues as site (site.id)}
					<li>
						<strong class="font-mono">{site.domain}</strong>: {site.ssl.tlsError ?? site.ssl.tlsStatus}
					</li>
				{/each}
			</ul>
		</div>
	{/if}

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="SSL certificates" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Domain</th>
					<th>Issuer / Matched SAN</th>
					<th>TLS / HSTS</th>
					<th>Status &amp; Expiry</th>
					<th class="text-right">Action</th>
				</tr>
			</thead>
			<tbody>
				{#if panelStore.nginx.sites.length === 0}
					<tr>
						<td colspan="5" class="py-10 text-center text-xs" style="color: var(--text-muted);">
							No virtual hosts configured yet. Create a site or issue an SSL certificate above.
						</td>
					</tr>
				{/if}
				{#each panelStore.nginx.sites as site (site.id)}
					<tr>
						<th scope="row" class="font-mono text-xs">
							<div class="flex flex-wrap items-center gap-1.5">
								<span>{site.domain}</span>
								{#if site.managedBy === 'vpanel-core'}
									<Badge tone="ok">System</Badge>
								{/if}
							</div>
							{#if site.ssl.tlsError && site.ssl.tlsStatus !== 'valid'}
								<p class="mt-0.5 font-sans text-[11px] font-normal" style="color: var(--danger);">
									{site.ssl.tlsError}
								</p>
							{/if}
						</th>
						<td class="text-xs" style="color: var(--text-secondary);">
							<div>
								{site.ssl.enabled ? (site.ssl.issuer ?? "Let's Encrypt (ECDSA)") : 'None (HTTP)'}
							</div>
							{#if site.ssl.matchedSan}
								<div class="font-mono text-[11px]" style="color: var(--text-muted);">
									SAN: {site.ssl.matchedSan}
								</div>
							{/if}
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							{site.ssl.enabled ? `TLS 1.3${site.ssl.hsts ? ' · HSTS' : ''}` : '-'}
						</td>
						<td>
							{#if !site.ssl.enabled}
								<Badge tone="danger">Not Secured</Badge>
							{:else if site.ssl.tlsStatus === 'san-mismatch'}
								<Badge tone="danger" dot>SAN Mismatch</Badge>
							{:else if site.ssl.tlsStatus === 'missing-cert'}
								<Badge tone="danger" dot>Cert Missing</Badge>
							{:else if site.ssl.tlsStatus === 'expired'}
								<Badge tone="danger" dot>Expired</Badge>
							{:else if site.ssl.expiresDays <= 21 || site.ssl.tlsStatus === 'expiring'}
								<Badge tone="warn" dot>{site.ssl.expiresDays} days left</Badge>
							{:else}
								<Badge tone="ok" dot>{site.ssl.expiresDays} days left</Badge>
							{/if}
						</td>
						<td>
							<div class="flex justify-end">
								{#if site.managedBy === 'vpanel-core'}
									<span
										class="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-[11px] font-medium"
										style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-muted);"
									>
										<Lock size={11} />
										Auto (Certbot)
									</span>
								{:else}
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
										disabled={!site.ssl.enabled}
										onclick={() => void panelStore.renewNginxSsl(site.id, true)}
									>
										<Lock size={12} />
										Renew
									</button>
								{/if}
							</div>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</div>

<Modal
	open={issueOpen}
	title="Issue SSL / TLS Certificate (ACME v2)"
	subtitle="Issues an ECDSA P-256 certificate via Let's Encrypt HTTP-01 webroot, Cloudflare DNS-01 wildcard, or local sandbox PKI."
	onclose={() => (issueOpen = false)}
>
	{#if issueResult}
		<div class="space-y-3 text-xs">
			<div
				class="rounded-xl border p-3.5 space-y-1.5"
				style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent);"
			>
				<p class="font-semibold" style="color: var(--ok);">
					TLS Certificate Active: {issueResult.domain}
				</p>
				<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
					Engine: {issueResult.mode}
				</p>
				<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
					Cert: {issueResult.certPath}
				</p>
			</div>
		</div>
	{:else}
		<form id="acme-issue-form" onsubmit={handleIssueCert} class="space-y-3.5 text-xs">
			<label class="block space-y-1 font-medium">
				<span>Domain Name</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					bind:value={issueDomain}
					placeholder="app.example.com or tokobagus.test"
					class="vp-input w-full font-mono"
				/>
			</label>
			<label class="block space-y-1 font-medium">
				<span>Validation Challenge</span>
				<select bind:value={issueChallenge} class="vp-input w-full">
					<option value="http-01">Let's Encrypt HTTP-01 Webroot (/.well-known/acme-challenge/)</option>
					<option value="dns-01-cloudflare">Let's Encrypt Cloudflare DNS-01 (Supports Wildcard *.domain)</option>
					<option value="local-pki">Local OpenSSL ECDSA P-256 PKI (Sandbox / Private TLD)</option>
				</select>
			</label>
			<label class="block space-y-1 font-medium">
				<span>ACME Contact Email</span>
				<input type="email" bind:value={issueEmail} class="vp-input w-full font-mono" />
			</label>
			{#if issueChallenge !== 'http-01'}
				<label class="flex items-center gap-2">
					<input type="checkbox" bind:checked={issueWildcard} class="size-4 accent-indigo-500" />
					<span>Include Wildcard SAN (<code class="font-mono">*.domain</code>)</span>
				</label>
			{/if}
			{#if issueChallenge === 'dns-01-cloudflare'}
				<label class="block space-y-1 font-medium">
					<span>Cloudflare DNS:Edit API Token (leave blank to use saved 0600 token)</span>
					<input
						type="password"
						bind:value={issueCfToken}
						placeholder={acmeConfig?.hasCloudflareToken ? 'Using saved Cloudflare token' : 'cf_token_...'}
						class="vp-input w-full font-mono"
					/>
				</label>
			{/if}
			{#if issueChallenge !== 'local-pki'}
				<label class="flex items-center gap-2">
					<input type="checkbox" bind:checked={issueStaging} class="size-4 accent-indigo-500" />
					<span>Use Let's Encrypt Staging CA (dry-run)</span>
				</label>
			{/if}
		</form>
	{/if}
	{#snippet footer()}
		{#if issueResult}
			<button type="button" class="vp-btn vp-btn-primary" onclick={() => (issueOpen = false)}>
				Done
			</button>
		{:else}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (issueOpen = false)}>
				{t('common.cancel')}
			</button>
			<button type="submit" form="acme-issue-form" class="vp-btn vp-btn-primary" disabled={issuing}>
				<Lock size={13} />
				{issuing ? 'Issuing…' : 'Issue Certificate'}
			</button>
		{/if}
	{/snippet}
</Modal>
