<script lang="ts">
	import { issueLiveNginxAcmeWildcard } from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { AlertTriangle, Lock, Plus, RefreshCw, ShieldCheck } from '@lucide/svelte';

	let wildcardOpen = $state(false);
	let wcDomain = $state('');
	let wcProvider = $state<'cloudflare' | 'powerdns-local' | 'manual'>('powerdns-local');
	let wcEmail = $state('admin@vpanel.test');
	let wcApiToken = $state('');
	let wcStaging = $state(false);
	let issuingWc = $state(false);
	let wcResult = $state<{ wildcard: string; mode: string; certPath: string; dnsChallengeTxt: string } | null>(null);

	async function handleIssueWildcard(e: SubmitEvent) {
		e.preventDefault();
		if (!wcDomain.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			issuingWc = true;
			const res = await issueLiveNginxAcmeWildcard(
				panelStore.liveApiBase,
				{
					domain: wcDomain.trim(),
					provider: wcProvider,
					email: wcEmail.trim() || undefined,
					apiToken: wcApiToken.trim() || undefined,
					staging: wcStaging
				},
				panelStore.liveNodeId()
			);
			issuingWc = false;
			if (!res.ok) {
				toastStore.push('ACME DNS-01 failed', { description: res.message, tone: 'danger' });
				return;
			}
			wcResult = {
				wildcard: res.wildcard ?? `*.${wcDomain.trim()}`,
				mode: res.mode ?? 'acme-dns01',
				certPath: res.certPath ?? '',
				dnsChallengeTxt: res.dnsChallengeTxt ?? `_acme-challenge.${wcDomain.trim()}`
			};
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
			return;
		}
		wcResult = {
			wildcard: `*.${wcDomain.trim()}`,
			mode: 'openssl-ecdsa-wildcard',
			certPath: `/etc/vpanel/certs/${wcDomain.trim()}.crt`,
			dnsChallengeTxt: `_acme-challenge.${wcDomain.trim()}`
		};
		toastStore.push(`Issued wildcard certificate *.${wcDomain.trim()}`, { tone: 'ok' });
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

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 lg:flex-row lg:items-center">
		<div class="min-w-0">
			<h3 class="text-sm font-semibold">SSL / TLS Certificates (ACME)</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Real-time X.509 certificate inspection (RFC 6125 SAN matching, issuer &amp; expiry) and automated renewal.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2 shrink-0 lg:flex-nowrap lg:justify-end">
			<button
				type="button"
				class="vp-btn vp-btn-secondary whitespace-nowrap text-xs"
				onclick={() => {
					wcResult = null;
					wildcardOpen = true;
				}}
			>
				<Plus size={14} />
				ACME DNS-01 Wildcard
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
				onclick={() => panelStore.renewNginxSsl()}
			>
				<RefreshCw size={14} />
				Renew All Certificates
			</button>
		</div>
	</div>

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
					<th>Status & Expiry</th>
					<th class="text-right">Action</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.nginx.sites as site (site.id)}
					<tr>
						<th scope="row" class="font-mono text-xs">
							<div>{site.domain}</div>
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
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									disabled={!site.ssl.enabled}
									onclick={() => panelStore.renewNginxSsl(site.id)}
								>
									<Lock size={12} />
									Renew
								</button>
							</div>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</div>

<Modal
	open={wildcardOpen}
	title="Issue ACME DNS-01 Wildcard Certificate"
	subtitle="Issues *.domain + apex ECDSA TLS certificate via Cloudflare Certbot DNS-01 or local PKI."
	onclose={() => (wildcardOpen = false)}
>
	{#if wcResult}
		<div class="space-y-3 text-xs">
			<div
				class="rounded-xl border p-3.5 space-y-1.5"
				style="background: var(--ok-soft); border-color: color-mix(in srgb, var(--ok) 30%, transparent);"
			>
				<p class="font-semibold" style="color: var(--ok);">
					Wildcard Certificate Active: {wcResult.wildcard}
				</p>
				<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
					Engine: {wcResult.mode}
				</p>
				<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
					Cert: {wcResult.certPath}
				</p>
				<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
					DNS-01 TXT: {wcResult.dnsChallengeTxt}
				</p>
			</div>
		</div>
	{:else}
		<form id="acme-wildcard-form" onsubmit={handleIssueWildcard} class="space-y-3.5 text-xs">
			<label class="block space-y-1 font-medium">
				<span>Base Domain (issues domain + *.domain)</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input type="text" required autofocus bind:value={wcDomain} placeholder="tokobagus.test" class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1 font-medium">
				<span>DNS-01 Challenge Provider</span>
				<select bind:value={wcProvider} class="vp-input w-full">
					<option value="powerdns-local">Local Authoritative DNS / Sandbox ECDSA</option>
					<option value="cloudflare">Cloudflare API Token (Certbot DNS-01)</option>
					<option value="manual">Manual _acme-challenge TXT</option>
				</select>
			</label>
			<label class="block space-y-1 font-medium">
				<span>ACME Contact Email</span>
				<input type="email" bind:value={wcEmail} class="vp-input w-full font-mono" />
			</label>
			{#if wcProvider === 'cloudflare'}
				<label class="block space-y-1 font-medium">
					<span>Cloudflare DNS:Edit API Token (stored chmod 0600)</span>
					<input type="password" bind:value={wcApiToken} placeholder="cf_token_..." class="vp-input w-full font-mono" />
				</label>
				<label class="flex items-center gap-2">
					<input type="checkbox" bind:checked={wcStaging} class="size-4 accent-indigo-500" />
					<span>Use Let's Encrypt Staging CA (dry-run)</span>
				</label>
			{/if}
		</form>
	{/if}
	{#snippet footer()}
		{#if wcResult}
			<button type="button" class="vp-btn vp-btn-primary" onclick={() => (wildcardOpen = false)}>
				Done
			</button>
		{:else}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (wildcardOpen = false)}>
				{t('common.cancel')}
			</button>
			<button type="submit" form="acme-wildcard-form" class="vp-btn vp-btn-primary" disabled={issuingWc}>
				<Lock size={13} />
				{issuingWc ? 'Issuing…' : 'Issue Wildcard Cert'}
			</button>
		{/if}
	{/snippet}
</Modal>
