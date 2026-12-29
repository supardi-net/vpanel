<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import type { NginxSite } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { ArrowLeft, CheckCircle2, Lock, Save, Shield, SlidersHorizontal, Trash2 } from '@lucide/svelte';

	const domainParam = $derived(decodeURIComponent(page.params.domain ?? ''));
	const site = $derived(panelStore.nginx.sites.find((s) => s.domain === domainParam) ?? null);

	let activeTab = $state<'routing' | 'ssl' | 'security' | 'advanced'>('routing');

	let type = $state<NginxSite['type']>('reverse-proxy');
	let upstream = $state('');
	let sslEnabled = $state(true);
	let forceHttps = $state(true);
	let hsts = $state(true);
	let http3 = $state(true);
	let wafEnabled = $state(true);
	let rateLimitRps = $state(60);
	let securityHeaders = $state(true);
	let blockBadBots = $state(true);
	let customDirectives = $state('');

	$effect(() => {
		if (site) {
			type = site.type;
			upstream = site.upstream;
			sslEnabled = site.ssl.enabled;
			forceHttps = site.ssl.forceHttps;
			hsts = site.ssl.hsts;
			http3 = site.ssl.http3;
			wafEnabled = site.security.wafEnabled;
			rateLimitRps = site.security.rateLimitRps;
			securityHeaders = site.security.securityHeaders;
			blockBadBots = site.security.blockBadBots;
			customDirectives = site.customDirectives;
		}
	});

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		if (!site) return;
		panelStore.updateNginxSite(site.id, {
			type,
			upstream,
			ssl: {
				...site.ssl,
				enabled: sslEnabled,
				provider: sslEnabled ? 'letsencrypt' : 'none',
				expiresDays: sslEnabled ? Math.max(site.ssl.expiresDays, 90) : 0,
				forceHttps,
				hsts,
				http3
			},
			security: {
				wafEnabled,
				rateLimitRps: Number(rateLimitRps) || 60,
				securityHeaders,
				blockBadBots
			},
			customDirectives
		});
	}

	async function handleDelete() {
		if (!site) return;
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
		if (!ok) return;
		panelStore.removeNginxSite(site.id);
		await goto('/plugins/nginx-proxy');
	}
</script>

{#if !site}
	<div class="vp-card p-10 text-center">
		<p class="text-sm font-semibold">Site not found</p>
		<a href="/plugins/nginx-proxy" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			Back to Sites
		</a>
	</div>
{:else}
	<div class="space-y-5">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="space-y-1">
				<div class="flex items-center gap-2 text-xs" style="color: var(--text-muted);">
					<a href="/plugins/nginx-proxy" class="inline-flex items-center gap-1 hover:underline">
						<ArrowLeft size={13} />
						Sites
					</a>
					<span>/</span>
					<span class="font-mono" style="color: var(--text-primary);">{site.domain}</span>
				</div>
				<div class="flex items-center gap-2">
					<h3 class="font-mono text-base font-semibold">{site.domain}</h3>
					<Badge tone="ok" dot>{site.status}</Badge>
				</div>
			</div>

			<button
				type="button"
				class="vp-btn vp-btn-secondary self-start sm:self-auto"
				onclick={() =>
					toastStore.push('nginx -t passed', {
						description: `Syntax for ${site.domain} is valid.`,
						tone: 'ok'
					})}
			>
				<CheckCircle2 size={14} />
				Test Config (nginx -t)
			</button>
		</div>

		<div
			class="inline-flex flex-wrap rounded-lg border p-0.5 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			role="tablist"
		>
			{#each [
				{ id: 'routing', label: 'Routing & Upstream', icon: SlidersHorizontal },
				{ id: 'ssl', label: 'SSL & TLS', icon: Lock },
				{ id: 'security', label: 'WAF & Headers', icon: Shield },
				{ id: 'advanced', label: 'Custom Directives', icon: SlidersHorizontal }
			] as tab (tab.id)}
				<button
					type="button"
					role="tab"
					aria-selected={activeTab === tab.id}
					onclick={() => (activeTab = tab.id as typeof activeTab)}
					class="inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium"
					style={activeTab === tab.id
						? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
						: 'color: var(--text-secondary);'}
				>
					<tab.icon size={13} />
					{tab.label}
				</button>
			{/each}
		</div>

		<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
			{#if activeTab === 'routing'}
				<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Site Mode</span>
						<select bind:value={type} class="vp-input w-full">
							<option value="reverse-proxy">Reverse Proxy</option>
							<option value="static">Static Files</option>
							<option value="load-balancer">Load Balancer</option>
						</select>
					</label>
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Upstream / Path</span>
						<input type="text" bind:value={upstream} class="vp-input w-full font-mono" />
					</label>
				</div>
			{:else if activeTab === 'ssl'}
				<div class="space-y-3 text-xs">
					<label class="flex items-start gap-2.5">
						<input type="checkbox" bind:checked={sslEnabled} class="mt-0.5 size-4 accent-indigo-500" />
						<span>
							<strong class="block font-medium">Enable Let’s Encrypt Auto-SSL</strong>
							<span style="color: var(--text-secondary);">
								Automatically renews 30 days prior to expiration.
							</span>
						</span>
					</label>
					<label class="flex items-start gap-2.5">
						<input type="checkbox" bind:checked={forceHttps} class="mt-0.5 size-4 accent-indigo-500" />
						<span>
							<strong class="block font-medium">Force HTTPS Redirect (301)</strong>
							<span style="color: var(--text-secondary);">Redirects all HTTP port 80 requests to HTTPS.</span>
						</span>
					</label>
					<label class="flex items-start gap-2.5">
						<input type="checkbox" bind:checked={hsts} class="mt-0.5 size-4 accent-indigo-500" />
						<span>
							<strong class="block font-medium">Enable Strict-Transport-Security (HSTS)</strong>
							<span style="color: var(--text-secondary);">Tells browsers to always connect via HTTPS.</span>
						</span>
					</label>
					<label class="flex items-start gap-2.5">
						<input type="checkbox" bind:checked={http3} class="mt-0.5 size-4 accent-indigo-500" />
						<span>
							<strong class="block font-medium">Enable HTTP/3 (QUIC)</strong>
							<span style="color: var(--text-secondary);">Faster TLS handshake & lower latency on mobile networks.</span>
						</span>
					</label>
				</div>
			{:else if activeTab === 'security'}
				<div class="space-y-4 text-xs">
					<label class="block max-w-xs space-y-1.5 font-medium">
						<span>Rate Limit (Requests / second per IP)</span>
						<input type="number" min="5" max="10000" bind:value={rateLimitRps} class="vp-input w-full font-mono" />
					</label>
					<label class="flex items-start gap-2.5">
						<input type="checkbox" bind:checked={wafEnabled} class="mt-0.5 size-4 accent-indigo-500" />
						<span>
							<strong class="block font-medium">Enable Site WAF (OWASP Core Rules)</strong>
							<span style="color: var(--text-secondary);">Mitigates SQLi, XSS, and sensitive path traversal.</span>
						</span>
					</label>
					<label class="flex items-start gap-2.5">
						<input type="checkbox" bind:checked={securityHeaders} class="mt-0.5 size-4 accent-indigo-500" />
						<span>
							<strong class="block font-medium">Inject Hardened Security Headers</strong>
							<span style="color: var(--text-secondary);">Adds X-Content-Type-Options, X-Frame-Options, and Referrer-Policy.</span>
						</span>
					</label>
					<label class="flex items-start gap-2.5">
						<input type="checkbox" bind:checked={blockBadBots} class="mt-0.5 size-4 accent-indigo-500" />
						<span>
							<strong class="block font-medium">Block Known Vulnerability Scanners</strong>
							<span style="color: var(--text-secondary);">Drops automated probes targeting /.env, /wp-login.php, and /.git.</span>
						</span>
					</label>
				</div>
			{:else}
				<div class="space-y-4">
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Extra Nginx Server Block Directives</span>
						<textarea
							rows="8"
							bind:value={customDirectives}
							spellcheck="false"
							class="w-full rounded-lg border p-3 font-mono text-xs"
							style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
						></textarea>
					</label>

					<div
						class="flex flex-col justify-between gap-3 rounded-lg border p-4 sm:flex-row sm:items-center"
						style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
					>
						<div>
							<p class="text-xs font-semibold">Delete Virtual Host</p>
							<p class="text-[11px]" style="color: var(--text-secondary);">
								Removes Nginx server block for {site.domain}.
							</p>
						</div>
						<button type="button" class="vp-btn vp-btn-danger" onclick={() => void handleDelete()}>
							<Trash2 size={14} />
							Delete Site
						</button>
					</div>
				</div>
			{/if}

			<div class="flex justify-end border-t pt-4" style="border-color: var(--border-subtle);">
				<button type="submit" class="vp-btn vp-btn-primary">
					<Save size={14} />
					Save & Reload Nginx
				</button>
			</div>
		</form>
	</div>
{/if}
