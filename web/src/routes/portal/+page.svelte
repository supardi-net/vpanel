<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import {
		addLivePortalDomain,
		changeLivePortalPassword,
		exchangeLivePortalSso,
		fetchLivePortalMe,
		logoutLivePortal,
		removeLivePortalDomain,
		resolveLiveApiBase
	} from '#lib/api/client';
	import type { HostingPackage, HostingTenant } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		ArrowLeft,
		CheckCircle2,
		Copy,
		Database,
		ExternalLink,
		FolderOpen,
		Globe,
		KeyRound,
		Layers,
		Lock,
		LogOut,
		Mail,
		Moon,
		Plus,
		ShieldCheck,
		Sun,
		Trash2,
		XCircle
	} from '@lucide/svelte';

	const tenantParam = $derived(page.url.searchParams.get('tenant') ?? 'tokobagus');
	const ssoParam = $derived(page.url.searchParams.get('sso'));

	let livePortalBase = $state<string | null>(null);
	let livePortalDetected = $state(false);
	let livePortalLoading = $state(false);
	let liveTenant = $state<HostingTenant | null>(null);
	let livePackage = $state<HostingPackage | null>(null);
	let liveImpersonated = $state(false);
	let liveServerIpv4 = $state<string | null>(null);
	let portalBooted = false;

	$effect(() => {
		if (portalBooted) return;
		portalBooted = true;
		const base = resolveLiveApiBase();
		if (base === null) return;
		const ssoToken = ssoParam;
		void (async () => {
			if (ssoToken) {
				livePortalLoading = true;
				const ex = await exchangeLivePortalSso(ssoToken, base);
				livePortalLoading = false;
				if (ex.ok && ex.tenant) {
					livePortalBase = base;
					livePortalDetected = true;
					liveTenant = ex.tenant;
					livePackage = ex.package ?? null;
					liveImpersonated = ex.impersonated ?? true;
					toastStore.push(`Admin SSO active for ${ex.tenant.username}`, { tone: 'ok' });
					return;
				}
			}
			const me = await fetchLivePortalMe(base);
			if (!me) return;
			livePortalBase = base;
			livePortalDetected = true;
			liveServerIpv4 = me.serverIpv4;
			if (!me.authenticated || !me.tenant) {
				void goto('/portal/login');
				return;
			}
			liveTenant = me.tenant;
			livePackage = me.package;
			liveImpersonated = me.impersonated;
		})();
	});

	const isImpersonating = $derived(
		livePortalDetected ? liveImpersonated : page.url.searchParams.get('impersonate') === '1'
	);

	const tenant = $derived(
		livePortalDetected
			? liveTenant
			: panelStore.hosting.tenants.find((t) => t.username === tenantParam) ??
					panelStore.hosting.tenants[0] ??
					null
	);

	const pkg = $derived(
		livePortalDetected
			? livePackage
			: tenant
				? panelStore.hosting.packages.find((p) => p.id === tenant.packageId) ?? null
				: null
	);

	const tenantSites = $derived(
		tenant
			? panelStore.phpWp.sites.filter(
					(s) =>
						s.domain === tenant.primaryDomain ||
						tenant.addonDomains.includes(s.domain) ||
						s.domain.endsWith(`.${tenant.primaryDomain}`)
				)
			: []
	);

	let activeTab = $state<'overview' | 'domains' | 'apps' | 'access'>('overview');
	let newAddon = $state('');
	let currentPw = $state('');
	let nextPw = $state('');
	let savingPw = $state(false);
	let userMenuOpen = $state(false);
	let logoutConfirmOpen = $state(false);
	let menuWrapperEl = $state<HTMLDivElement | null>(null);

	function handleWindowClick(e: MouseEvent) {
		if (userMenuOpen && menuWrapperEl && !menuWrapperEl.contains(e.target as Node)) {
			userMenuOpen = false;
		}
	}

	async function confirmPortalLogout() {
		logoutConfirmOpen = false;
		userMenuOpen = false;
		if (livePortalDetected && livePortalBase !== null) {
			await logoutLivePortal(livePortalBase);
			liveTenant = null;
			livePackage = null;
		}
		toastStore.push('Signed out of Customer Portal', { tone: 'info' });
		await goto('/portal/login');
	}

	function pct(used: number, max: number): number {
		return Math.min(100, Math.round((used / Math.max(1, max)) * 100));
	}

	async function handleAddAddon(e: SubmitEvent) {
		e.preventDefault();
		if (!tenant || !newAddon.trim()) return;
		if (livePortalDetected && livePortalBase !== null) {
			const res = await addLivePortalDomain(newAddon.trim(), livePortalBase);
			if (!res.ok || !res.tenant) {
				toastStore.push('Cannot add domain', { description: res.message, tone: 'warn' });
				return;
			}
			liveTenant = res.tenant;
			toastStore.push(res.message, { tone: 'ok' });
			newAddon = '';
			return;
		}
		panelStore.addTenantAddonDomain(tenant.id, newAddon);
		newAddon = '';
	}

	async function handleRemoveAddon(dom: string) {
		if (!tenant) return;
		if (livePortalDetected && livePortalBase !== null) {
			const res = await removeLivePortalDomain(dom, livePortalBase);
			if (!res.ok || !res.tenant) {
				toastStore.push('Cannot remove domain', { description: res.message, tone: 'danger' });
				return;
			}
			liveTenant = res.tenant;
			toastStore.push(res.message, { tone: 'info' });
			return;
		}
		panelStore.removeTenantAddonDomain(tenant.id, dom);
	}

	async function handleChangePortalPassword(e: SubmitEvent) {
		e.preventDefault();
		if (!nextPw.trim()) return;
		savingPw = true;
		try {
			if (livePortalDetected && livePortalBase !== null) {
				const res = await changeLivePortalPassword(currentPw, nextPw, livePortalBase);
				toastStore.push(res.ok ? 'Portal password updated' : 'Password update failed', {
					description: res.message,
					tone: res.ok ? 'ok' : 'danger'
				});
				if (res.ok) {
					currentPw = '';
					nextPw = '';
				}
				return;
			}
			toastStore.push('Portal password updated (Mock Mode)', { tone: 'ok' });
			currentPw = '';
			nextPw = '';
		} finally {
			savingPw = false;
		}
	}

	async function copySftp() {
		if (!tenant) return;
		const hostIp = liveServerIpv4 ?? panelStore.system.ipv4;
		const uri = `sftp://${tenant.username}@${hostIp}:22/home/${tenant.username}/public_html`;
		try {
			await navigator.clipboard.writeText(uri);
		} catch {
			// ignore in headless
		}
		toastStore.push('SFTP connection URI copied', { description: uri, tone: 'ok' });
	}
</script>

<svelte:window
	onclick={handleWindowClick}
	onkeydown={(e) => {
		if (e.key === 'Escape' && userMenuOpen) userMenuOpen = false;
	}}
/>

<div class="min-h-dvh flex flex-col">
	<!-- Admin Impersonation Notice Bar -->
	{#if isImpersonating && tenant}
		<div
			class="flex flex-wrap items-center justify-between gap-2 px-4 py-2 text-xs font-medium lg:px-8"
			style="background: var(--accent); color: #fff;"
		>
			<span>
				Admin SSO Impersonation — Viewing isolated Customer Portal as <strong class="font-mono">{tenant.username}</strong>
			</span>
			<a
				href="/plugins/hosting-tenants/accounts/{encodeURIComponent(tenant.username)}"
				class="inline-flex items-center gap-1 rounded-md bg-white/15 px-2.5 py-1 hover:bg-white/25"
			>
				<ArrowLeft size={12} />
				Return to WHM Admin
			</a>
		</div>
	{/if}

	<!-- Customer-Scoped Topbar (No Admin Sidebar / No Server Switcher) -->
	<header
		class="sticky top-0 z-30 flex h-14 items-center justify-between gap-3 border-b px-4 backdrop-blur-md lg:px-8"
		style="background: color-mix(in srgb, var(--bg-canvas) 88%, transparent); border-color: var(--border-subtle);"
	>
		<div class="flex items-center gap-3">
			<div
				class="flex size-8 items-center justify-center rounded-lg border"
				style="background: var(--accent-soft); border-color: var(--accent-border); color: var(--accent);"
			>
				<Globe size={16} />
			</div>
			<div class="leading-tight">
				<div class="flex items-center gap-2">
					<span class="text-sm font-semibold">Hosting Portal</span>
					{#if tenant}
						<Badge tone="accent">{tenant.username}</Badge>
					{/if}
				</div>
				{#if tenant}
					<p class="font-mono text-[11px]" style="color: var(--text-muted);">
						{tenant.primaryDomain} · {pkg?.name ?? 'Hosting Plan'}
					</p>
				{/if}
			</div>
		</div>

		<div class="flex items-center gap-2">
			<button
				type="button"
				class="vp-btn vp-btn-secondary p-2"
				aria-label="Toggle theme"
				onclick={() => themeStore.toggleQuick()}
			>
				{#if themeStore.resolved === 'dark'}
					<Sun size={15} />
				{:else}
					<Moon size={15} />
				{/if}
			</button>

			{#if tenant}
				<div bind:this={menuWrapperEl} class="relative">
					<button
						type="button"
						class="vp-btn vp-btn-secondary flex items-center gap-2 py-1 pr-2.5 pl-1.5 text-xs"
						aria-haspopup="menu"
						aria-expanded={userMenuOpen}
						aria-label="Customer account menu ({tenant.username})"
						onclick={() => (userMenuOpen = !userMenuOpen)}
					>
						<span
							class="flex size-6 items-center justify-center rounded-full font-mono text-[11px] font-bold uppercase"
							style="background: var(--accent-soft); color: var(--accent);"
						>
							{tenant.username.slice(0, 1)}
						</span>
						<span class="font-mono text-xs font-medium">{tenant.username}</span>
					</button>

					{#if userMenuOpen}
						<div
							role="menu"
							aria-label="Customer account actions"
							class="absolute right-0 mt-2 w-56 rounded-xl border p-1.5 shadow-xl"
							style="background: var(--bg-surface); border-color: var(--border-strong);"
						>
							<div class="border-b px-3 py-2" style="border-color: var(--border-subtle);">
								<div class="font-mono text-xs font-semibold">{tenant.username}</div>
								<div class="truncate text-[11px]" style="color: var(--text-muted);">
									{tenant.ownerEmail}
								</div>
							</div>
							<div class="pt-1">
								<button
									type="button"
									role="menuitem"
									class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-xs font-medium transition-colors hover:bg-[var(--danger-soft)]"
									style="color: var(--danger);"
									onclick={() => {
										userMenuOpen = false;
										logoutConfirmOpen = true;
									}}
								>
									<LogOut size={14} />
									<span>Sign Out</span>
								</button>
							</div>
						</div>
					{/if}
				</div>
			{/if}
		</div>
	</header>

	<main class="mx-auto w-full max-w-6xl flex-1 px-4 py-6 space-y-6 lg:px-8">
		{#if livePortalLoading}
			<div class="vp-card p-10 text-center space-y-2">
				<p class="text-sm font-semibold">Verifying Customer Portal session…</p>
			</div>
		{:else if !tenant || !pkg}
			<div class="vp-card p-10 text-center space-y-3">
				<p class="text-sm font-semibold">No active hosting account selected</p>
				<a href="/portal/login" class="vp-btn vp-btn-primary">Sign in to Hosting Portal</a>
			</div>
		{:else}
			<!-- Quota Meters -->
			<section class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
				<div class="vp-card p-4 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Disk Storage</span>
						<span class="font-mono font-semibold">{tenant.diskUsedGb} / {pkg.diskQuotaGb} GB</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.diskUsedGb, pkg.diskQuotaGb)}%; background: var(--accent);"></div>
					</div>
				</div>
				<div class="vp-card p-4 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Monthly Bandwidth</span>
						<span class="font-mono font-semibold">{tenant.bandwidthUsedGb} / {pkg.bandwidthGb} GB</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.bandwidthUsedGb, pkg.bandwidthGb)}%; background: var(--ok);"></div>
					</div>
				</div>
				<div class="vp-card p-4 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Inodes Used</span>
						<span class="font-mono font-semibold">
							{tenant.inodesUsed.toLocaleString()} / {pkg.maxInodes.toLocaleString()}
						</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.inodesUsed, pkg.maxInodes)}%; background: var(--accent);"></div>
					</div>
				</div>
				<div class="vp-card p-4 space-y-1">
					<p class="text-xs" style="color: var(--text-secondary);">Allocated Compute</p>
					<p class="font-mono text-sm font-semibold">{pkg.cpuCoresLimit} vCPU · {pkg.ramLimitGb} GB RAM</p>
					<p class="font-mono text-[10px]" style="color: var(--ok);">Isolated cgroups v2 slice</p>
				</div>
			</section>

			<!-- Customer Navigation Tabs -->
			<div
				class="inline-flex flex-wrap rounded-xl border p-1 text-xs"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				role="tablist"
			>
				{#each [
					{ id: 'overview', label: 'cPanel Home' },
					{ id: 'domains', label: `Domains (${tenant.domainsCount}/${pkg.maxDomains})` },
					{ id: 'apps', label: `WordPress & Databases` },
					{ id: 'access', label: 'Files, SFTP & Plan Features' }
				] as tab (tab.id)}
					<button
						type="button"
						role="tab"
						aria-selected={activeTab === tab.id}
						class="rounded-lg px-3 py-1.5 font-medium transition-colors"
						style={activeTab === tab.id
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
						onclick={() => (activeTab = tab.id as typeof activeTab)}
					>
						{tab.label}
					</button>
				{/each}
			</div>

			{#if activeTab === 'overview'}
				<!-- cPanel-style Quick Launch Grid -->
				<section class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Globe size={16} style="color: var(--accent);" />
								Websites &amp; SSL
							</div>
							<Badge tone="ok">{tenant.domainsCount} / {pkg.maxDomains}</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Primary domain <strong class="font-mono">{tenant.primaryDomain}</strong> with Auto-SSL TLS 1.3.
						</p>
						<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => (activeTab = 'domains')}>
							Manage Domains →
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Mail size={16} style="color: var(--accent);" />
								Email &amp; Webmail
							</div>
							<Badge tone="neutral">{tenant.mailboxesCount} / {pkg.maxMailboxes}</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Open your SnappyMail / Roundcube inbox with 1-click SSO.
						</p>
						<button
							type="button"
							class="vp-btn vp-btn-primary text-xs"
							disabled={!pkg.features.webmailSso}
							onclick={() =>
								toastStore.push(`Opened SnappyMail SSO for ${tenant.primaryDomain}`, {
									description: 'Connected via Dovecot IMAP TLS.',
									tone: 'ok'
								})}
						>
							<ExternalLink size={12} />
							Open Webmail SSO
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Database size={16} style="color: var(--accent);" />
								MariaDB &amp; Adminer
							</div>
							<Badge tone="neutral">{tenant.databasesCount} / {pkg.maxDatabases}</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Launch isolated Web DB Explorer for your databases with zero exposed public URL.
						</p>
						<button
							type="button"
							class="vp-btn vp-btn-secondary text-xs"
							onclick={() =>
								toastStore.push(`Launched scoped Adminer SSO for ${tenant.username}`, {
									tone: 'ok'
								})}
						>
							<ExternalLink size={12} />
							Launch Web DB Explorer
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<Layers size={16} style="color: var(--accent);" />
								WordPress Toolkit
							</div>
							<Badge tone={pkg.features.wpStaging ? 'ok' : 'neutral'}>
								{pkg.features.wpStaging ? 'Staging Included' : 'Starter Tier'}
							</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							{tenantSites.length} app(s) detected on PHP 8.3/8.4 FPM with hardened WP defaults.
						</p>
						<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => (activeTab = 'apps')}>
							Open WordPress Apps →
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<FolderOpen size={16} style="color: var(--accent);" />
								Files &amp; SFTP Chroot
							</div>
							<Badge tone="ok">Port 22 TLS</Badge>
						</div>
						<p class="font-mono text-[11px]" style="color: var(--text-secondary);">
							/home/{tenant.username}/public_html
						</p>
						<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => void copySftp()}>
							<Copy size={12} />
							Copy FileZilla SFTP URI
						</button>
					</div>

					<div class="vp-card p-5 space-y-3">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2 font-semibold text-sm">
								<ShieldCheck size={16} style="color: var(--ok);" />
								Account Isolation
							</div>
							<Badge tone="ok" dot>Active</Badge>
						</div>
						<p class="text-xs" style="color: var(--text-secondary);">
							Protected by Fail2Ban, Auto-SSL, and per-account Linux cgroups v2 limits.
						</p>
						<button type="button" class="vp-btn vp-btn-secondary text-xs" onclick={() => (activeTab = 'access')}>
							View Plan Features →
						</button>
					</div>
				</section>
			{:else if activeTab === 'domains'}
				<section class="vp-card p-5 space-y-4">
					<div>
						<h3 class="text-sm font-semibold">Your Domains ({tenant.domainsCount} / {pkg.maxDomains})</h3>
						<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
							Add addon domains directly under <code class="font-mono">/home/{tenant.username}</code>.
						</p>
					</div>

					<form class="flex flex-col gap-2 sm:flex-row" onsubmit={handleAddAddon}>
						<input
							type="text"
							aria-label="Add customer addon domain"
							placeholder="newsite.{tenant.primaryDomain}"
							class="vp-input flex-1 font-mono text-xs"
							required
							bind:value={newAddon}
						/>
						<button type="submit" class="vp-btn vp-btn-primary text-xs shrink-0">
							<Plus size={13} />
							Add Domain
						</button>
					</form>

					<div class="space-y-2">
						<div
							class="flex items-center justify-between rounded-xl border px-4 py-2.5"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
						>
							<div class="flex items-center gap-2">
								<span class="font-mono text-xs font-semibold">{tenant.primaryDomain}</span>
								<Badge tone="ok">Primary</Badge>
							</div>
							<span class="font-mono text-[11px]" style="color: var(--text-muted);">TLS 1.3 Active</span>
						</div>
						{#each tenant.addonDomains as dom (dom)}
							<div
								class="flex items-center justify-between rounded-xl border px-4 py-2.5"
								style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
							>
								<span class="font-mono text-xs font-semibold">{dom}</span>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									aria-label={`Remove ${dom}`}
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Remove Addon Domain?',
											description:
												'Detaches this addon domain from your hosting account immediately.',
											target: dom,
											confirmLabel: 'Remove Domain'
										});
										if (ok) await handleRemoveAddon(dom);
									}}
								>
									<Trash2 size={13} style="color: var(--danger);" />
								</button>
							</div>
						{/each}
					</div>
				</section>
			{:else if activeTab === 'apps'}
				<section class="vp-card p-5 space-y-4">
					<h3 class="text-sm font-semibold">WordPress &amp; PHP Applications</h3>
					{#if tenantSites.length === 0}
						<p class="py-6 text-center text-xs" style="color: var(--text-muted);">
							No WordPress sites installed on {tenant.primaryDomain} yet.
						</p>
					{:else}
						<div class="space-y-3">
							{#each tenantSites as site (site.id)}
								<div
									class="rounded-xl border p-4 flex flex-col justify-between gap-3 sm:flex-row sm:items-center"
									style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
								>
									<div>
										<div class="flex items-center gap-2">
											<span class="font-mono text-xs font-semibold">{site.domain}</span>
											<Badge tone="ok">PHP {site.phpVersion}</Badge>
											<Badge tone="neutral">{site.cacheMode}</Badge>
										</div>
										<p class="mt-1 font-mono text-[11px]" style="color: var(--text-secondary);">
											Database: {site.databaseName}
										</p>
									</div>
									<div class="flex flex-wrap gap-1.5">
										<button
											type="button"
											class="vp-btn vp-btn-primary text-xs"
											onclick={() =>
												toastStore.push(`WP-Admin SSO ready for ${site.domain}`, { tone: 'ok' })}
										>
											<ExternalLink size={12} />
											WP-Admin SSO
										</button>
										{#if pkg.features.wpStaging}
											<button
												type="button"
												class="vp-btn vp-btn-secondary text-xs"
												onclick={() => panelStore.createWpStaging(site.id)}
											>
												<Layers size={12} />
												Clone Staging
											</button>
										{:else}
											<span class="inline-flex items-center gap-1 px-2 text-[11px]" style="color: var(--text-muted);">
												<Lock size={11} /> Staging (Upgrade Plan)
											</span>
										{/if}
									</div>
								</div>
							{/each}
						</div>
					{/if}
				</section>
			{:else}
				<section class="vp-card p-5 space-y-4">
					<h3 class="text-sm font-semibold">Included Plan Features ({pkg.name})</h3>
					<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 text-xs">
						{#each [
							{ label: 'SSH & SFTP Chroot Access', ok: pkg.features.sshAccess },
							{ label: 'WordPress 1-Click Staging', ok: pkg.features.wpStaging },
							{ label: 'GitHub / GitLab Auto-Deploy', ok: pkg.features.gitWebhooks },
							{ label: 'Redis Object Cache', ok: pkg.features.redisCache },
							{ label: 'Scheduled Cron Jobs', ok: pkg.features.cronJobs },
							{ label: 'Webmail SSO (SnappyMail)', ok: pkg.features.webmailSso }
						] as feat (feat.label)}
							<div
								class="flex items-center justify-between rounded-xl border p-3.5"
								style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
							>
								<span class="font-medium">{feat.label}</span>
								{#if feat.ok}
									<CheckCircle2 size={15} style="color: var(--ok);" />
								{:else}
									<XCircle size={15} style="color: var(--text-muted);" />
								{/if}
							</div>
						{/each}
					</div>
				</section>

				<section class="vp-card p-5 space-y-4">
					<div class="flex items-center justify-between gap-2">
						<div>
							<h3 class="text-sm font-semibold flex items-center gap-2">
								<KeyRound size={15} style="color: var(--accent);" />
								Account Security &amp; Password
							</h3>
							<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
								Rotate your Customer Hosting Portal password (stored as Argon2id hash in isolated SQLite).
							</p>
						</div>
						{#if livePortalDetected}
							<Badge tone="ok" dot>Live SQLite Auth</Badge>
						{/if}
					</div>
					<form class="grid gap-3 sm:grid-cols-3 items-end" onsubmit={handleChangePortalPassword}>
						{#if !isImpersonating}
							<label class="block space-y-1 text-xs font-medium">
								<span>Current Password</span>
								<input
									type="password"
									autocomplete="current-password"
									required
									class="vp-input w-full"
									bind:value={currentPw}
								/>
							</label>
						{/if}
						<label class="block space-y-1 text-xs font-medium">
							<span>New Password (min 8 chars)</span>
							<input
								type="password"
								autocomplete="new-password"
								minlength="8"
								required
								class="vp-input w-full"
								bind:value={nextPw}
							/>
						</label>
						<button type="submit" disabled={savingPw} class="vp-btn vp-btn-primary text-xs">
							<Lock size={13} />
							{savingPw ? 'Updating…' : 'Update Portal Password'}
						</button>
					</form>
				</section>
			{/if}
		{/if}
	</main>
</div>

<Modal
	open={logoutConfirmOpen}
	title="Confirm Sign Out"
	subtitle={tenant ? `Hosting account: ${tenant.username} (${tenant.primaryDomain})` : undefined}
	onclose={() => (logoutConfirmOpen = false)}
>
	<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
		Are you sure you want to sign out of your Customer Hosting Portal session?
	</p>
	{#snippet footer()}
		<button
			type="button"
			class="vp-btn vp-btn-secondary"
			onclick={() => (logoutConfirmOpen = false)}
		>
			Cancel
		</button>
		<button type="button" class="vp-btn vp-btn-danger" onclick={() => void confirmPortalLogout()}>
			<LogOut size={14} />
			Sign Out
		</button>
	{/snippet}
</Modal>
