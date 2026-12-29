<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import {
		addLiveNginxBasicAuth,
		addLiveNginxRedirect,
		deleteLiveNginxBasicAuth,
		deleteLiveNginxRedirect,
		fetchLiveNginxSiteConfig,
		fetchLiveNginxSiteLogs,
		reloadLiveNginx,
		saveLiveNginxSiteConfig
	} from '#lib/api/client';
	import type { NginxSite } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		ArrowLeft,
		CheckCircle2,
		Code2,
		FileText,
		KeyRound,
		Lock,
		Plus,
		RefreshCw,
		Save,
		Shield,
		SlidersHorizontal,
		Trash2
	} from '@lucide/svelte';

	const domainParam = $derived(decodeURIComponent(page.params.domain ?? ''));
	const site = $derived(panelStore.nginx.sites.find((s) => s.domain === domainParam) ?? null);

	let activeTab = $state<'routing' | 'ssl' | 'security' | 'access' | 'advanced' | 'raw' | 'logs'>('routing');
	// HTTP Basic Auth & Redirect form state
	let baPath = $state('/admin');
	let baRealm = $state('Restricted Area');
	let baUser = $state('');
	let baPass = $state('');
	let rdFrom = $state('/old-path');
	let rdTo = $state('/new-path');
	let rdCode = $state(301);
	let rdPreserveQuery = $state(true);

	async function handleAddBasicAuth(e: SubmitEvent) {
		e.preventDefault();
		if (!site || !baPath.trim() || !baUser.trim() || !baPass.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await addLiveNginxBasicAuth(
				panelStore.liveApiBase,
				site.id,
				{ path: baPath.trim(), realm: baRealm.trim(), username: baUser.trim(), password: baPass },
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Basic Auth failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
		} else {
			site.basicAuth = [
				...(site.basicAuth ?? []),
				{
					id: `ba-${Date.now()}`,
					path: baPath.trim(),
					realm: baRealm.trim(),
					username: baUser.trim(),
					htpasswdPath: `/etc/nginx/htpasswd/${site.domain}.htpasswd`
				}
			];
			toastStore.push(`Protected ${baPath.trim()} with HTTP Basic Auth`, { tone: 'ok' });
		}
		baUser = '';
		baPass = '';
	}

	async function handleDeleteBasicAuth(ruleId: string) {
		if (!site) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const ok = await deleteLiveNginxBasicAuth(panelStore.liveApiBase, site.id, ruleId, panelStore.liveNodeId());
			if (ok) await panelStore.refreshLiveServer(panelStore.activeServerId);
		} else {
			site.basicAuth = (site.basicAuth ?? []).filter((r) => r.id !== ruleId);
		}
		toastStore.push('Removed HTTP Basic Auth rule', { tone: 'info' });
	}

	async function handleAddRedirect(e: SubmitEvent) {
		e.preventDefault();
		if (!site || !rdFrom.trim() || !rdTo.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const res = await addLiveNginxRedirect(
				panelStore.liveApiBase,
				site.id,
				{
					fromPath: rdFrom.trim(),
					toUrl: rdTo.trim(),
					statusCode: Number(rdCode) || 301,
					preserveQuery: rdPreserveQuery
				},
				panelStore.liveNodeId()
			);
			if (!res.ok) {
				toastStore.push('Redirect failed', { description: res.message, tone: 'danger' });
				return;
			}
			await panelStore.refreshLiveServer(panelStore.activeServerId);
			toastStore.push(res.message, { tone: 'ok' });
		} else {
			site.redirects = [
				...(site.redirects ?? []),
				{
					id: `rd-${Date.now()}`,
					fromPath: rdFrom.trim(),
					toUrl: rdTo.trim(),
					statusCode: Number(rdCode) || 301,
					preserveQuery: rdPreserveQuery
				}
			];
			toastStore.push(`Added ${rdCode} redirect ${rdFrom} → ${rdTo}`, { tone: 'ok' });
		}
		rdFrom = '';
		rdTo = '';
	}

	async function handleDeleteRedirect(ruleId: string) {
		if (!site) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const ok = await deleteLiveNginxRedirect(panelStore.liveApiBase, site.id, ruleId, panelStore.liveNodeId());
			if (ok) await panelStore.refreshLiveServer(panelStore.activeServerId);
		} else {
			site.redirects = (site.redirects ?? []).filter((r) => r.id !== ruleId);
		}
		toastStore.push('Removed redirect rule', { tone: 'info' });
	}
	let testingNginx = $state(false);
	let rawConfigPath = $state('');
	let rawConfigBody = $state('');
	let loadingRawConfig = $state(false);
	let savingRawConfig = $state(false);
	let accessLogs = $state<string[]>([]);
	let errorLogs = $state<string[]>([]);
	let loadingLogs = $state(false);

	async function handleTestNginx() {
		if (!site) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			testingNginx = true;
			const res = await reloadLiveNginx(panelStore.liveApiBase, panelStore.liveNodeId());
			testingNginx = false;
			toastStore.push(res.ok ? 'nginx -t passed & reloaded' : 'nginx -t failed', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			return;
		}
		toastStore.push('nginx -t passed', {
			description: `Syntax for ${site.domain} is valid.`,
			tone: 'ok'
		});
	}

	async function loadRawConfig() {
		if (!site) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			loadingRawConfig = true;
			const res = await fetchLiveNginxSiteConfig(
				panelStore.liveApiBase,
				site.id,
				untrack(() => panelStore.liveNodeId())
			);
			loadingRawConfig = false;
			if (res.ok && res.config !== undefined) {
				rawConfigPath = res.path ?? `/etc/nginx/conf.d/vpanel-${site.domain}.conf`;
				rawConfigBody = res.config;
			}
			return;
		}
		rawConfigPath = `/etc/nginx/conf.d/vpanel-${site.domain}.conf`;
		rawConfigBody = `server {\n    listen 443 ssl http2;\n    server_name ${site.domain};\n    location / {\n        proxy_pass ${site.upstream};\n    }\n}\n`;
	}

	async function handleSaveRawConfig() {
		if (!site || !rawConfigBody.trim()) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			savingRawConfig = true;
			const res = await saveLiveNginxSiteConfig(
				panelStore.liveApiBase,
				site.id,
				rawConfigBody,
				panelStore.liveNodeId()
			);
			savingRawConfig = false;
			toastStore.push(res.ok ? 'Raw vhost saved & reloaded' : 'Validation failed (rolled back)', {
				description: res.message,
				tone: res.ok ? 'ok' : 'danger'
			});
			return;
		}
		toastStore.push('Raw vhost config saved (nginx -t passed)', { tone: 'ok' });
	}

	async function loadSiteLogs() {
		if (!site) return;
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			loadingLogs = true;
			const res = await fetchLiveNginxSiteLogs(
				panelStore.liveApiBase,
				site.id,
				untrack(() => panelStore.liveNodeId())
			);
			loadingLogs = false;
			accessLogs = res.accessLines;
			errorLogs = res.errorLines;
			return;
		}
		accessLogs = [`127.0.0.1 - GET https://${site.domain}/ HTTP/2 200`];
		errorLogs = [];
	}

	$effect(() => {
		if (activeTab === 'raw' && site) {
			untrack(() => void loadRawConfig());
		} else if (activeTab === 'logs' && site) {
			untrack(() => void loadSiteLogs());
		}
	});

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
				disabled={testingNginx}
				onclick={() => void handleTestNginx()}
			>
				<CheckCircle2 size={14} />
				{testingNginx ? 'Testing…' : 'Test Config (nginx -t)'}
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
				{ id: 'access', label: 'Auth & Redirects', icon: KeyRound },
				{ id: 'advanced', label: 'Custom Directives', icon: SlidersHorizontal },
				{ id: 'raw', label: 'Raw Vhost Editor', icon: Code2 },
				{ id: 'logs', label: 'Site Logs', icon: FileText }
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
			{:else if activeTab === 'access'}
				<div class="space-y-6 text-xs">
					<!-- Per-Path HTTP Basic Auth -->
					<div class="space-y-3">
						<div>
							<h4 class="font-semibold">HTTP Basic Auth per Path (.htpasswd SHA-512)</h4>
							<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
								Password-protect admin panels or staging paths using OpenSSL SHA-512 crypt hashes.
							</p>
						</div>
						<div class="grid grid-cols-1 gap-2 sm:grid-cols-5">
							<input type="text" bind:value={baPath} placeholder="/admin" class="vp-input font-mono text-xs" />
							<input type="text" bind:value={baRealm} placeholder="Realm" class="vp-input text-xs" />
							<input type="text" bind:value={baUser} placeholder="Username" class="vp-input font-mono text-xs" />
							<input type="password" bind:value={baPass} placeholder="Password (6+)" class="vp-input font-mono text-xs" />
							<button
								type="button"
								class="vp-btn vp-btn-primary text-xs"
								onclick={(ev) => void handleAddBasicAuth(ev as unknown as SubmitEvent)}
							>
								<Plus size={13} />
								Protect Path
							</button>
						</div>
						{#if (site.basicAuth ?? []).length > 0}
							<ul class="divide-y rounded-lg border" style="border-color: var(--border-subtle);">
								{#each site.basicAuth ?? [] as rule (rule.id)}
									<li class="flex items-center justify-between gap-2 px-3 py-2">
										<div class="font-mono">
											<span class="font-semibold">{rule.path}</span>
											<span class="ml-2" style="color: var(--text-secondary);">
												user: {rule.username} · realm: "{rule.realm}"
											</span>
										</div>
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1"
											style="color: var(--danger);"
											aria-label="Remove Basic Auth for {rule.path}"
											onclick={() => void handleDeleteBasicAuth(rule.id)}
										>
											<Trash2 size={13} />
										</button>
									</li>
								{/each}
							</ul>
						{/if}
					</div>

					<!-- Redirect / Rewrite Manager -->
					<div class="space-y-3 border-t pt-5" style="border-color: var(--border-subtle);">
						<div>
							<h4 class="font-semibold">Redirect &amp; Rewrite Rules</h4>
							<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
								Generates exact Nginx <code class="font-mono">return 301/302/307/308</code> location rules and reloads zero-downtime.
							</p>
						</div>
						<div class="grid grid-cols-1 gap-2 sm:grid-cols-5">
							<input type="text" bind:value={rdFrom} placeholder="/old-page" class="vp-input font-mono text-xs" />
							<input type="text" bind:value={rdTo} placeholder="/new-page or https://..." class="vp-input font-mono text-xs sm:col-span-2" />
							<select bind:value={rdCode} class="vp-input font-mono text-xs">
								<option value={301}>301 Permanent</option>
								<option value={302}>302 Found</option>
								<option value={307}>307 Temp</option>
								<option value={308}>308 Perm</option>
							</select>
							<button
								type="button"
								class="vp-btn vp-btn-secondary text-xs"
								onclick={(ev) => void handleAddRedirect(ev as unknown as SubmitEvent)}
							>
								<Plus size={13} />
								Add Redirect
							</button>
						</div>
						{#if (site.redirects ?? []).length > 0}
							<ul class="divide-y rounded-lg border" style="border-color: var(--border-subtle);">
								{#each site.redirects ?? [] as rd (rd.id)}
									<li class="flex items-center justify-between gap-2 px-3 py-2">
										<div class="font-mono">
											<Badge tone="info">{rd.statusCode}</Badge>
											<span class="ml-2 font-semibold">{rd.fromPath}</span>
											<span style="color: var(--text-muted);"> → </span>
											<span style="color: var(--text-secondary);">{rd.toUrl}</span>
										</div>
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1"
											style="color: var(--danger);"
											aria-label="Remove redirect {rd.fromPath}"
											onclick={() => void handleDeleteRedirect(rd.id)}
										>
											<Trash2 size={13} />
										</button>
									</li>
								{/each}
							</ul>
						{/if}
					</div>
				</div>
			{:else if activeTab === 'raw'}
				<div class="space-y-3">
					<div class="flex flex-wrap items-center justify-between gap-2 text-xs">
						<span class="font-mono" style="color: var(--text-secondary);">
							{rawConfigPath || `/etc/nginx/conf.d/vpanel-${site.domain}.conf`}
						</span>
						<div class="flex items-center gap-2">
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
								disabled={loadingRawConfig}
								onclick={() => void loadRawConfig()}
							>
								<RefreshCw size={12} class={loadingRawConfig ? 'animate-spin' : ''} />
								Reload File
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-primary px-2.5 py-1 text-xs"
								disabled={savingRawConfig || loadingRawConfig}
								onclick={() => void handleSaveRawConfig()}
							>
								<Save size={12} />
								{savingRawConfig ? 'Validating…' : 'Save & Validate (nginx -t)'}
							</button>
						</div>
					</div>
					<textarea
						rows="16"
						bind:value={rawConfigBody}
						spellcheck="false"
						class="w-full rounded-lg border p-3 font-mono text-xs leading-relaxed"
						style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
					></textarea>
					<p class="text-[11px]" style="color: var(--text-muted);">
						Saving runs <code class="font-mono">nginx -t</code> automatically and rolls back to the previous file if any syntax error is detected.
					</p>
				</div>
			{:else if activeTab === 'logs'}
				<div class="space-y-4">
					<div class="flex items-center justify-between">
						<p class="text-xs font-semibold">Live Nginx Access &amp; Error Logs ({site.domain})</p>
						<button
							type="button"
							class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
							disabled={loadingLogs}
							onclick={() => void loadSiteLogs()}
						>
							<RefreshCw size={12} class={loadingLogs ? 'animate-spin' : ''} />
							Refresh Logs
						</button>
					</div>
					<div class="space-y-1.5">
						<p class="text-[11px] font-medium" style="color: var(--text-secondary);">Access Log</p>
						<div
							class="max-h-56 overflow-auto rounded-lg border p-3 font-mono text-[11px] leading-relaxed"
							style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
						>
							{#if accessLogs.length === 0}
								<p style="color: #71717a;">No access log entries yet for {site.domain}.</p>
							{:else}
								{#each accessLogs as line, idx (idx)}
									<div class="py-0.5 break-all">{line}</div>
								{/each}
							{/if}
						</div>
					</div>
					<div class="space-y-1.5">
						<p class="text-[11px] font-medium" style="color: var(--text-secondary);">Error Log</p>
						<div
							class="max-h-40 overflow-auto rounded-lg border p-3 font-mono text-[11px] leading-relaxed"
							style="background: var(--bg-terminal); color: #fca5a5; border-color: #27272a; color-scheme: dark;"
						>
							{#if errorLogs.length === 0}
								<p style="color: #71717a;">0 error log entries.</p>
							{:else}
								{#each errorLogs as line, idx (idx)}
									<div class="py-0.5 break-all">{line}</div>
								{/each}
							{/if}
						</div>
					</div>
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
