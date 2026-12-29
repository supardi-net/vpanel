<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Lock, RefreshCw } from '@lucide/svelte';
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">SSL / TLS Certificates (ACME)</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Automated Let’s Encrypt issuance and renewal via HTTP-01 / DNS-01 challenges.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-primary self-start sm:self-auto"
			onclick={() => panelStore.renewNginxSsl()}
		>
			<RefreshCw size={14} />
			Renew All Certificates
		</button>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label="SSL certificates" class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>Domain</th>
					<th>Issuer</th>
					<th>TLS / HSTS</th>
					<th>Expiry</th>
					<th class="text-right">Action</th>
				</tr>
			</thead>
			<tbody>
				{#each panelStore.nginx.sites as site (site.id)}
					<tr>
						<th scope="row" class="font-mono text-xs">{site.domain}</th>
						<td class="text-xs" style="color: var(--text-secondary);">
							{site.ssl.enabled ? "Let's Encrypt (ECDSA)" : 'None (HTTP)'}
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							{site.ssl.enabled ? `TLS 1.3${site.ssl.hsts ? ' · HSTS' : ''}` : '-'}
						</td>
						<td>
							{#if !site.ssl.enabled}
								<Badge tone="danger">Not Secured</Badge>
							{:else if site.ssl.expiresDays <= 21}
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
