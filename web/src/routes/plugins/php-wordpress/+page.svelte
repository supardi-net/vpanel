<script lang="ts">
	import type { PhpWpSite } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		ExternalLink,
		Globe,
		Layers,
		Plus,
		RefreshCw,
		ShieldCheck,
		Trash2,
		Zap
	} from '@lucide/svelte';

	let addOpen = $state(false);
	let domain = $state('');
	let siteType = $state<PhpWpSite['type']>('wordpress');
	let phpVersion = $state<PhpWpSite['phpVersion']>('8.3');
	let cacheMode = $state<PhpWpSite['cacheMode']>('lscache');

	function handleInstall(e: SubmitEvent) {
		e.preventDefault();
		if (!domain.trim()) return;
		panelStore.installPhpWpSite({ domain, type: siteType, phpVersion, cacheMode });
		domain = '';
		addOpen = false;
	}

	function wpAdminSso(site: PhpWpSite) {
		toastStore.push(`WP-Admin SSO ready for ${site.domain}`, {
			description: 'Generated single-use magic login token (expires in 60s).',
			tone: 'ok'
		});
	}

	function flushSiteCache(site: PhpWpSite) {
		toastStore.push(`Flushed ${site.cacheMode} & OPcache for ${site.domain}`, { tone: 'ok' });
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<Globe size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">WordPress &amp; PHP Applications</h3>
				<Badge tone="ok" dot>WP Hardened</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				1-click WordPress &amp; Laravel provisioning with isolated PHP-FPM pools, LSCache/FastCGI page cache, auto-SSL, and automatic XML-RPC / uploads hardening.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (addOpen = true)}>
			<Plus size={14} />
			Install WordPress / PHP App
		</button>
	</div>

	<div class="space-y-3">
		{#each panelStore.phpWp.sites as site (site.id)}
			<article class="vp-card p-4 space-y-3">
				<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
					<div class="space-y-1">
						<div class="flex flex-wrap items-center gap-2">
							<span class="font-mono text-sm font-semibold">{site.domain}</span>
							<Badge tone="accent">
								{site.type === 'wordpress' ? `WordPress ${site.wpVersion}` : site.type.toUpperCase()}
							</Badge>
							<Badge tone="ok" dot>PHP {site.phpVersion}</Badge>
							<Badge tone="neutral">{site.cacheMode}</Badge>
						</div>
						<div class="flex flex-wrap items-center gap-3 font-mono text-[11px]" style="color: var(--text-secondary);">
							<span>DB: {site.databaseName}</span>
							<span class="inline-flex items-center gap-1" style="color: var(--ok);">
								<ShieldCheck size={12} />
								{site.hardened.xmlRpcDisabled && site.hardened.blockPhpInUploads
									? 'Hardened (XML-RPC & Uploads Blocked)'
									: 'Needs Hardening'}
							</span>
							{#if site.stagingDomain}
								<span style="color: var(--accent);">Staging: {site.stagingDomain}</span>
							{/if}
						</div>
					</div>

					<div class="flex flex-wrap items-center gap-1.5">
						<select
							aria-label={`PHP version for ${site.domain}`}
							class="vp-input py-1 font-mono text-xs"
							value={site.phpVersion}
							onchange={(e) =>
								panelStore.updatePhpWpSite(site.id, {
									phpVersion: (e.currentTarget as HTMLSelectElement).value as PhpWpSite['phpVersion']
								})}
						>
							<option value="8.4">PHP 8.4</option>
							<option value="8.3">PHP 8.3</option>
							<option value="8.2">PHP 8.2</option>
						</select>
						{#if site.type === 'wordpress'}
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
								onclick={() => wpAdminSso(site)}
							>
								<ExternalLink size={12} />
								WP-Admin SSO
							</button>
						{/if}
						{#if !site.stagingDomain}
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
								onclick={() => panelStore.createWpStaging(site.id)}
							>
								<Layers size={12} />
								Clone Staging
							</button>
						{/if}
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							title="Flush Page Cache & OPcache"
							aria-label={`Flush cache ${site.domain}`}
							onclick={() => flushSiteCache(site)}
						>
							<RefreshCw size={14} />
						</button>
						<button
							type="button"
							class="vp-btn vp-btn-ghost p-1.5"
							style="color: var(--danger);"
							aria-label={`Remove ${site.domain}`}
							onclick={async () => {
								const ok = await confirmStore.ask({
									title: 'Delete PHP / WordPress Site?',
									description:
										'Removes the PHP-FPM pool, virtual host configuration, and site deployment for this domain.',
									target: `${site.domain} (PHP ${site.phpVersion})`,
									consequence:
										'The website will immediately go offline. Verify your database and file backups first.',
									confirmLabel: 'Hold to Delete Site',
									mode: 'hold'
								});
								if (ok) panelStore.removePhpWpSite(site.id);
							}}
						>
							<Trash2 size={14} />
						</button>
					</div>
				</div>
			</article>
		{/each}
	</div>
</div>

<Modal
	open={addOpen}
	title="1-Click WordPress / PHP Installer"
	subtitle="Creates isolated PHP-FPM pool, MariaDB database, Let's Encrypt SSL, and full WordPress hardening."
	onclose={() => (addOpen = false)}
>
	<form id="install-wp-form" class="space-y-4" onsubmit={handleInstall}>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Target Domain</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				placeholder="shop.mybrand.id"
				class="vp-input w-full font-mono"
				bind:value={domain}
			/>
		</label>

		<div class="grid gap-3 sm:grid-cols-3">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Application</span>
				<select class="vp-input w-full" bind:value={siteType}>
					<option value="wordpress">WordPress 6.7</option>
					<option value="laravel">Laravel 12</option>
					<option value="php-custom">Custom PHP App</option>
				</select>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>PHP Version</span>
				<select class="vp-input w-full font-mono" bind:value={phpVersion}>
					<option value="8.4">PHP 8.4 (Latest)</option>
					<option value="8.3">PHP 8.3 (Recommended)</option>
					<option value="8.2">PHP 8.2 (Legacy)</option>
				</select>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Page Cache</span>
				<select class="vp-input w-full" bind:value={cacheMode}>
					<option value="lscache">LSCache (CyberPanel-style)</option>
					<option value="fastcgi-cache">Nginx FastCGI Cache</option>
					<option value="off">Disabled</option>
				</select>
			</label>
		</div>

		<div
			class="rounded-xl border p-3.5 text-[11px] flex items-start gap-2"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
		>
			<Zap size={14} class="mt-0.5 shrink-0" style="color: var(--ok);" />
			<span>
				Enterprise WP Hardening is enabled automatically: XML-RPC disabled, <code class="font-mono">DISALLOW_FILE_EDIT</code> enabled, PHP execution blocked in <code class="font-mono">/wp-content/uploads</code>.
			</span>
		</div>
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			Cancel
		</button>
		<button type="submit" form="install-wp-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Install Site
		</button>
	{/snippet}
</Modal>
