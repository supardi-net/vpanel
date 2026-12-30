<script lang="ts">
	import { goto } from '$app/navigation';
	import type { NginxSite } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { AlertTriangle, ChevronRight, Globe, Lock, Plus, ShieldCheck, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let domain = $state('');
	let type = $state<NginxSite['type']>('reverse-proxy');
	let upstream = $state('127.0.0.1:3000');
	let autoSsl = $state(true);
	let wafEnabled = $state(true);

	const sslCount = $derived(panelStore.nginx.sites.filter((s) => s.ssl.enabled).length);
	const wafCount = $derived(panelStore.nginx.sites.filter((s) => s.security.wafEnabled).length);

	async function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!domain.trim()) return;
		const created = panelStore.addNginxSite({
			domain,
			type,
			upstream,
			autoSsl,
			wafEnabled
		});
		domain = '';
		addOpen = false;
		if (created) {
			await goto(`/plugins/nginx-proxy/sites/${encodeURIComponent(created.domain)}`);
		}
	}
</script>

<div class="space-y-5">
	<!-- Quick Metrics -->
	<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Virtual Hosts</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.nginx.sites.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">HTTP/3 & Brotli ready</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">SSL Secured</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				{sslCount} / {panelStore.nginx.sites.length}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">TLS {panelStore.nginx.globalSecurity.tlsMinVersion}+ enforced</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">WAF Protected</p>
			<p class="mt-1 font-mono text-xl font-semibold">{wafCount}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Bad bots & probes blocked</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Compression</p>
			<p class="mt-1 font-mono text-xl font-semibold">
				Brotli L{panelStore.nginx.globalSecurity.brotliLevel}
			</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">+ Gzip fallback</p>
		</div>
	</section>

	<!-- Header -->
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Web Sites & Reverse Proxies</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Click any site to configure upstreams, SSL/HSTS, rate limits, WAF, or custom directives.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-primary shrink-0 self-start sm:self-auto"
			onclick={() => (addOpen = true)}
		>
			<Plus size={14} />
			Add Site
		</button>
	</div>

	<!-- Sites List -->
	{#if panelStore.nginx.sites.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<Globe size={24} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No web sites configured yet</p>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Add a reverse proxy or static site with automatic Let’s Encrypt SSL in one step.
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Add First Site
			</button>
		</div>
	{:else}
		<div class="space-y-3">
			{#each panelStore.nginx.sites as site (site.id)}
				<article class="vp-card p-4">
					<div class="flex flex-col justify-between gap-4 lg:flex-row lg:items-center">
						<div class="min-w-0 space-y-2">
							<div class="flex flex-wrap items-center gap-2">
								{#if site.managedBy === 'php-wordpress' || site.managedBy === 'hosting-tenants' || site.managedBy === 'vpanel-core' || site.managedBy === 'git-apps'}
									<a
										href={`https://${site.domain}`}
										target="_blank"
										rel="noreferrer"
										class="font-mono text-sm font-semibold hover:underline"
									>
										{site.domain}
									</a>
								{:else}
									<a
										href="/plugins/nginx-proxy/sites/{encodeURIComponent(site.domain)}"
										class="font-mono text-sm font-semibold hover:underline"
									>
										{site.domain}
									</a>
								{/if}
								<Badge tone={site.status === 'active' ? 'ok' : 'warn'} dot>{site.status}</Badge>
								<Badge tone="neutral">{site.type}</Badge>
								{#if site.managedBy === 'php-wordpress'}
									<Badge tone="accent">Managed by PHP/WP</Badge>
								{:else if site.managedBy === 'hosting-tenants'}
									<Badge tone="accent">Managed by Hosting</Badge>
								{:else if site.managedBy === 'git-apps'}
									<Badge tone="accent">Managed by Git Apps</Badge>
								{:else if site.managedBy === 'vpanel-core'}
									<Badge tone="ok">System Protected</Badge>
								{/if}
							</div>

							<div
								class="flex flex-wrap items-center gap-x-4 gap-y-1 font-mono text-xs"
								style="color: var(--text-secondary);"
							>
								<span>Target: {site.upstream}</span>
								<span>24h: {site.traffic24h}</span>
								<span>Limit: {site.security.rateLimitRps} req/s</span>
							</div>

							<div class="flex flex-wrap items-center gap-1.5 font-mono text-[10px]">
								{#if site.ssl.enabled}
									{#if site.ssl.tlsStatus === 'san-mismatch' || site.ssl.tlsStatus === 'expired' || site.ssl.tlsStatus === 'missing-cert'}
										<span
											class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold"
											style="background: var(--danger-soft); color: var(--danger);"
											title={site.ssl.tlsError ?? 'TLS certificate error'}
										>
											<AlertTriangle size={10} />
											{site.ssl.tlsStatus === 'san-mismatch'
												? 'TLS SAN Mismatch'
												: site.ssl.tlsStatus === 'expired'
													? 'TLS Expired'
													: 'Cert Missing'}
										</span>
									{:else}
										<span
											class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold"
											style={site.ssl.expiresDays <= 21 || site.ssl.tlsStatus === 'expiring'
												? 'background: var(--warn-soft); color: var(--warn);'
												: 'background: var(--ok-soft); color: var(--ok);'}
										>
											<Lock size={10} />
											TLS ({site.ssl.expiresDays}d)
										</span>
									{/if}
								{:else}
									<span
										class="rounded px-1.5 py-0.5 font-semibold"
										style="background: var(--danger-soft); color: var(--danger);"
									>
										HTTP Only
									</span>
								{/if}
								{#if site.ssl.http3}
									<span
										class="rounded px-1.5 py-0.5 font-semibold"
										style="background: var(--info-soft); color: var(--info);"
									>
										HTTP/3
									</span>
								{/if}
								{#if site.security.wafEnabled}
									<span
										class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold"
										style="background: var(--accent-soft); color: var(--accent);"
									>
										<ShieldCheck size={10} />
										WAF
									</span>
								{/if}
							</div>
							{#if site.ssl.tlsError && (site.ssl.tlsStatus === 'san-mismatch' || site.ssl.tlsStatus === 'expired' || site.ssl.tlsStatus === 'missing-cert')}
								<p
									class="rounded-lg px-2.5 py-1.5 text-[11px]"
									style="background: var(--danger-soft); color: var(--danger);"
								>
									{site.ssl.tlsError}
								</p>
							{/if}
						</div>

						<div class="flex shrink-0 items-center gap-1.5">
							{#if site.managedBy === 'php-wordpress'}
								<a href="/plugins/php-wordpress" class="vp-btn vp-btn-secondary">
									<span>Manage in PHP/WP</span>
									<ChevronRight size={14} />
								</a>
							{:else if site.managedBy === 'hosting-tenants'}
								<a href="/plugins/hosting-tenants" class="vp-btn vp-btn-secondary">
									<span>Manage Tenant</span>
									<ChevronRight size={14} />
								</a>
							{:else if site.managedBy === 'git-apps'}
								<a href="/plugins/git-apps" class="vp-btn vp-btn-secondary">
									<span>Manage App</span>
									<ChevronRight size={14} />
								</a>
							{:else if site.managedBy === 'vpanel-core'}
								<span
									class="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium"
									style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-muted);"
								>
									<Lock size={12} />
									Protected
								</span>
							{:else}
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-2"
									style="color: var(--danger);"
									aria-label="Delete site {site.domain}"
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Delete Nginx Virtual Host?',
											description:
												'Removes the Nginx vhost configuration and reloads Nginx immediately. Live HTTP/HTTPS traffic for this domain will stop.',
											target: site.domain,
											consequence:
												'Visitors accessing this domain will immediately be rejected by the Zero-Trust default_server.',
											confirmLabel: 'Hold to Delete Site',
											mode: 'hold'
										});
										if (ok) panelStore.removeNginxSite(site.id);
									}}
								>
									<Trash2 size={14} />
								</button>
								<a
									href="/plugins/nginx-proxy/sites/{encodeURIComponent(site.domain)}"
									class="vp-btn vp-btn-secondary"
								>
									<span>Manage Site</span>
									<ChevronRight size={14} />
								</a>
							{/if}
						</div>
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>

<Modal
	open={addOpen}
	title="Add Nginx Site"
	subtitle="Secure defaults: TLS 1.3, security headers, and rate limiting enabled automatically."
	onclose={() => (addOpen = false)}
>
	<form id="add-nginx-site-form" onsubmit={handleAdd} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Domain Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={domain}
				placeholder="shop.example.com"
				class="vp-input w-full font-mono"
			/>
		</label>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Site Mode</span>
				<select
					bind:value={type}
					onchange={() => {
						upstream =
							type === 'static'
								? `/var/www/${domain || 'site'}`
								: type === 'load-balancer'
									? '127.0.0.1:8080, 127.0.0.1:8081'
									: '127.0.0.1:3000';
					}}
					class="vp-input w-full"
				>
					<option value="reverse-proxy">Reverse Proxy (App / Docker)</option>
					<option value="static">Static Files (SPA / HTML)</option>
					<option value="load-balancer">Load Balancer (Multi-Upstream)</option>
				</select>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>{type === 'static' ? 'Document Root' : 'Upstream Target(s)'}</span>
				<input type="text" required bind:value={upstream} class="vp-input w-full font-mono" />
			</label>
		</div>

		<div class="space-y-2.5 pt-1">
			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={autoSsl} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Auto-Issue Let’s Encrypt SSL + Force HTTPS</strong>
					<span style="color: var(--text-secondary);">
						Automatically enables HSTS, TLS 1.3, HTTP/3, and background renewal.
					</span>
				</span>
			</label>
			<label class="flex items-start gap-2.5 text-xs">
				<input type="checkbox" bind:checked={wafEnabled} class="mt-0.5 size-4 accent-indigo-500" />
				<span>
					<strong class="block font-medium">Enable Built-in WAF & Bot Protection</strong>
					<span style="color: var(--text-secondary);">
						Blocks `.env` probes, SQLi/XSS patterns, and abusive scrapers.
					</span>
				</span>
			</label>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-nginx-site-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Deploy Site
		</button>
	{/snippet}
</Modal>
