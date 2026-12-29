<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { AlertTriangle, Lock, RefreshCw, ShieldCheck } from '@lucide/svelte';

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
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">SSL / TLS Certificates (ACME)</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Real-time X.509 certificate inspection (RFC 6125 SAN matching, issuer & expiry) and automated renewal.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2 self-start sm:self-auto">
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => void panelStore.verifyNginxTls()}
			>
				<ShieldCheck size={14} />
				Verify TLS
			</button>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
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
