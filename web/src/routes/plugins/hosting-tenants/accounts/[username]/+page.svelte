<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		Archive,
		ArrowLeft,
		CheckCircle2,
		Copy,
		ExternalLink,
		Globe,
		KeyRound,
		Mail,
		Plus,
		ShieldCheck,
		Trash2,
		XCircle
	} from '@lucide/svelte';

	const usernameParam = $derived(decodeURIComponent(page.params.username ?? ''));
	const tenant = $derived(
		panelStore.hosting.tenants.find((t) => t.username === usernameParam) ?? null
	);
	const pkg = $derived(
		tenant ? panelStore.hosting.packages.find((p) => p.id === tenant.packageId) ?? null : null
	);

	let activeTab = $state<'overview' | 'domains' | 'features'>('overview');
	let newAddonDomain = $state('');
	let resetModalOpen = $state(false);
	let resetResult = $state<{
		delivery: 'email' | 'manual-link';
		resetUrl: string;
		via: string;
	} | null>(null);

	function openResetModal() {
		resetResult = null;
		resetModalOpen = true;
	}

	function triggerReset() {
		if (!tenant) return;
		resetResult = panelStore.resetHostingTenantPassword(tenant.id);
	}

	async function copyResetUrl() {
		if (!resetResult) return;
		try {
			await navigator.clipboard.writeText(resetResult.resetUrl);
		} catch {
			// headless fallback
		}
		toastStore.push('One-time reset link copied', { tone: 'ok' });
	}

	function pct(used: number, max: number): number {
		return Math.min(100, Math.round((used / Math.max(1, max)) * 100));
	}

	async function launchCustomerPortal() {
		if (!tenant) return;
		panelStore.recordPortalLogin(tenant.username, true);
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const url = await panelStore.openLiveCustomerPortalSso(tenant.id);
			if (url) {
				await goto(url);
			}
			return;
		}
		await goto(`/portal?tenant=${encodeURIComponent(tenant.username)}&impersonate=1`);
	}

	function handleAddAddon(e: SubmitEvent) {
		e.preventDefault();
		if (!tenant || !newAddonDomain.trim()) return;
		panelStore.addTenantAddonDomain(tenant.id, newAddonDomain);
		newAddonDomain = '';
	}
</script>

{#if !tenant}
	<div class="vp-card p-10 text-center">
		<p class="text-sm font-semibold">Hosting account not found</p>
		<a href="/plugins/hosting-tenants" class="vp-btn vp-btn-primary mt-4">
			<ArrowLeft size={14} />
			Back to Accounts
		</a>
	</div>
{:else}
	<div class="space-y-5">
		<!-- Breadcrumb + Header -->
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div class="space-y-1">
				<div class="flex items-center gap-2 text-xs" style="color: var(--text-muted);">
					<a href="/plugins/hosting-tenants" class="inline-flex items-center gap-1 hover:underline">
						<ArrowLeft size={13} />
						Customer Accounts
					</a>
					<span>/</span>
					<span class="font-mono" style="color: var(--text-primary);">{tenant.username}</span>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<h3 class="font-mono text-base font-semibold">{tenant.username}</h3>
					<Badge tone={tenant.status === 'active' ? 'ok' : 'danger'} dot>
						{tenant.status === 'active' ? 'Active' : 'Suspended'}
					</Badge>
					{#if tenant.isReseller}
						<Badge tone="accent">Reseller ({tenant.resellerMaxAccounts ?? 10} max)</Badge>
					{/if}
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				{#if tenant.status === 'active'}
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-xs"
						onclick={() => void launchCustomerPortal()}
					>
						<ExternalLink size={13} />
						Open Customer Portal
					</button>
				{/if}
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					onclick={openResetModal}
				>
					<KeyRound size={13} />
					Reset Password
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-primary text-xs"
					onclick={() => panelStore.backupHostingTenant(tenant.id)}
				>
					<Archive size={13} />
					Create Migration Archive (.tar.zst)
				</button>
			</div>
		</div>

		{#if tenant.status === 'suspended' && tenant.suspendReason}
			<div
				class="rounded-xl border px-4 py-3 flex items-center justify-between gap-3 text-xs"
				style="background: var(--danger-soft); border-color: transparent; color: var(--danger);"
			>
				<span><strong>Account Suspended:</strong> {tenant.suspendReason}</span>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					onclick={() => panelStore.unsuspendHostingTenant(tenant.id)}
				>
					Unsuspend Now
				</button>
			</div>
		{/if}

		<!-- Visual Quota Meters -->
		{#if pkg}
			<section class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
				<div class="vp-card p-3.5 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Disk Quota</span>
						<span class="font-mono font-semibold">{tenant.diskUsedGb} / {pkg.diskQuotaGb} GB</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.diskUsedGb, pkg.diskQuotaGb)}%; background: var(--accent);"></div>
					</div>
				</div>
				<div class="vp-card p-3.5 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Bandwidth</span>
						<span class="font-mono font-semibold">{tenant.bandwidthUsedGb} / {pkg.bandwidthGb} GB</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.bandwidthUsedGb, pkg.bandwidthGb)}%; background: var(--ok);"></div>
					</div>
				</div>
				<div class="vp-card p-3.5 space-y-2">
					<div class="flex justify-between text-xs">
						<span style="color: var(--text-secondary);">Inodes</span>
						<span class="font-mono font-semibold">
							{tenant.inodesUsed.toLocaleString()} / {pkg.maxInodes.toLocaleString()}
						</span>
					</div>
					<div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-surface-subtle);">
						<div class="h-full rounded-full" style="width: {pct(tenant.inodesUsed, pkg.maxInodes)}%; background: var(--accent);"></div>
					</div>
				</div>
				<div class="vp-card p-3.5 space-y-1">
					<p class="text-xs" style="color: var(--text-secondary);">cgroups v2 Cap</p>
					<p class="font-mono text-sm font-semibold">{pkg.cpuCoresLimit} vCPU · {pkg.ramLimitGb} GB RAM</p>
					<p class="font-mono text-[10px]" style="color: var(--ok);">Home: /home/{tenant.username}</p>
				</div>
			</section>
		{/if}

		<!-- Per-Account Tabs -->
		<div
			class="inline-flex rounded-xl border p-1 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			role="tablist"
		>
			{#each [
				{ id: 'overview', label: 'Plan & Migration' },
				{ id: 'domains', label: `Domains (${tenant.domainsCount})` },
				{ id: 'features', label: 'Feature List' }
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
			<div class="grid gap-5 lg:grid-cols-2">
				<section class="vp-card p-5 space-y-4">
					<h4 class="text-sm font-semibold">Upgrade / Downgrade Hosting Package</h4>
					<p class="text-xs" style="color: var(--text-secondary);">
						Immediately adjusts disk quota, cgroups v2 CPU/RAM slices, domain/DB caps, and feature access with zero downtime.
					</p>
					<label class="block space-y-1.5 text-xs font-medium">
						<span>Assigned Package</span>
						<select
							aria-label="Assigned Package"
							class="vp-input w-full"
							value={tenant.packageId}
							onchange={(e) =>
								panelStore.updateHostingTenant(tenant.id, {
									packageId: (e.currentTarget as HTMLSelectElement).value
								})}
						>
							{#each panelStore.hosting.packages as p (p.id)}
								<option value={p.id}>
									{p.name} ({p.cpuCoresLimit} vCPU · {p.ramLimitGb} GB RAM · {p.maxDomains} domains)
								</option>
							{/each}
						</select>
					</label>

					<div
						class="flex items-center justify-between gap-3 rounded-xl border p-3.5"
						style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
					>
						<div>
							<p class="text-xs font-semibold">Reseller Privileges</p>
							<p class="text-[11px]" style="color: var(--text-secondary);">
								Allow {tenant.username} to provision sub-accounts under their resource pool.
							</p>
						</div>
						<button
							type="button"
							class="vp-btn vp-btn-secondary text-xs shrink-0"
							onclick={() =>
								panelStore.updateHostingTenant(tenant.id, {
									isReseller: !tenant.isReseller,
									resellerMaxAccounts: !tenant.isReseller ? 15 : undefined
								})}
						>
							{tenant.isReseller ? 'Enabled' : 'Standard'}
						</button>
					</div>
				</section>

				<section class="vp-card p-5 space-y-4">
					<h4 class="text-sm font-semibold">Full Account Backup &amp; Server Migration</h4>
					<p class="text-xs" style="color: var(--text-secondary);">
						Packages <code class="font-mono">/home/{tenant.username}</code>, MariaDB/PostgreSQL dumps, maildirs, DNS zones, and Nginx/PHP configs into a single portable <code class="font-mono">.tar.zst</code> archive (similar to cPanel <code class="font-mono">pkgacct</code>).
					</p>
					<div class="vp-card-subtle p-3.5 font-mono text-xs space-y-1">
						<div style="color: var(--text-muted);">Latest Migration Archive</div>
						<div class="font-semibold">
							{tenant.lastBackupArchive ?? 'No archive created yet'}
						</div>
					</div>
					<div class="flex items-center gap-2 text-xs" style="color: var(--ok);">
						<ShieldCheck size={14} />
						<span>Ready for 1-click restore on any vPanel node in your Multi-Server Fleet.</span>
					</div>
				</section>
			</div>
		{:else if activeTab === 'domains'}
			<section class="vp-card p-5 space-y-4">
				<div class="flex flex-col justify-between gap-2 sm:flex-row sm:items-center">
					<div>
						<h4 class="text-sm font-semibold">Primary &amp; Addon Domains</h4>
						<p class="text-xs" style="color: var(--text-secondary);">
							Using {tenant.domainsCount} of {pkg?.maxDomains ?? 10} allowed domains in package.
						</p>
					</div>
				</div>

				<form class="flex flex-col gap-2 sm:flex-row" onsubmit={handleAddAddon}>
					<input
						type="text"
						class="vp-input flex-1 font-mono text-xs"
						aria-label="New addon domain"
						placeholder="landing.clientdomain.id"
						required
						bind:value={newAddonDomain}
					/>
					<button type="submit" class="vp-btn vp-btn-primary text-xs shrink-0">
						<Plus size={13} />
						Add Addon Domain
					</button>
				</form>

				<div class="space-y-2">
					<div
						class="flex items-center justify-between rounded-xl border px-4 py-2.5"
						style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
					>
						<div class="flex items-center gap-2">
							<Globe size={14} style="color: var(--accent);" />
							<span class="font-mono text-xs font-semibold">{tenant.primaryDomain}</span>
							<Badge tone="ok">Primary</Badge>
						</div>
						<span class="font-mono text-[11px]" style="color: var(--text-muted);">
							/home/{tenant.username}/public_html
						</span>
					</div>

					{#each tenant.addonDomains as dom (dom)}
						<div
							class="flex items-center justify-between rounded-xl border px-4 py-2.5"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
						>
							<div class="flex items-center gap-2">
								<Globe size={14} style="color: var(--text-muted);" />
								<span class="font-mono text-xs font-semibold">{dom}</span>
								<Badge tone="neutral">Addon</Badge>
							</div>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								aria-label={`Remove ${dom}`}
								onclick={async () => {
									const ok = await confirmStore.ask({
										title: 'Remove Addon Domain?',
										description: `Detaches addon domain from customer account ${tenant.username}.`,
										target: dom,
										confirmLabel: 'Remove Domain'
									});
									if (ok) panelStore.removeTenantAddonDomain(tenant.id, dom);
								}}
							>
								<Trash2 size={13} style="color: var(--danger);" />
							</button>
						</div>
					{/each}
				</div>
			</section>
		{:else if pkg}
			<section class="vp-card p-5 space-y-4">
				<div>
					<h4 class="text-sm font-semibold">Active Feature List ({pkg.name})</h4>
					<p class="text-xs" style="color: var(--text-secondary);">
						Controlled by the assigned Hosting Package. Edit features globally in the Hosting Packages tab.
					</p>
				</div>
				<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 text-xs">
					{#each [
						{ label: 'SSH & SFTP Chroot Access', ok: pkg.features.sshAccess },
						{ label: 'WordPress 1-Click Staging', ok: pkg.features.wpStaging },
						{ label: 'GitHub / GitLab Auto-Deploy', ok: pkg.features.gitWebhooks },
						{ label: 'Dedicated Redis Object Cache', ok: pkg.features.redisCache },
						{ label: 'Scheduled Cron Jobs', ok: pkg.features.cronJobs },
						{ label: 'Webmail SSO (SnappyMail/Roundcube)', ok: pkg.features.webmailSso }
					] as item (item.label)}
						<div
							class="flex items-center justify-between rounded-xl border p-3.5"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
						>
							<span class="font-medium">{item.label}</span>
							{#if item.ok}
								<CheckCircle2 size={16} style="color: var(--ok);" />
							{:else}
								<XCircle size={16} style="color: var(--text-muted);" />
							{/if}
						</div>
					{/each}
				</div>
			</section>
		{/if}
	</div>

	<!-- Smart Reset Password Modal (Uses Core System Mailer OR Manual Fallback Link) -->
	<Modal
		open={resetModalOpen}
		title={`Reset Password — ${tenant.username}`}
		subtitle={`Customer email: ${tenant.ownerEmail}`}
		onclose={() => (resetModalOpen = false)}
	>
		<div class="space-y-4 text-xs">
			{#if panelStore.isSystemMailerReady()}
				<div
					class="rounded-xl border p-3.5 flex items-start gap-2.5"
					style="background: var(--ok-soft); border-color: transparent;"
				>
					<Mail size={15} class="mt-0.5 shrink-0" style="color: var(--ok);" />
					<div>
						<p class="font-semibold" style="color: var(--ok);">
							Core System Outbound Mailer Active
						</p>
						<p class="mt-0.5" style="color: var(--text-secondary);">
							Will email a single-use 30-minute reset link to <strong class="font-mono">{tenant.ownerEmail}</strong> via {panelStore.mailer.mode === 'local-mail-plugin' ? 'Local Mail Server Suite (127.0.0.1:587)' : `${panelStore.mailer.host}:${panelStore.mailer.port}`}.
						</p>
					</div>
				</div>
			{:else}
				<div
					class="rounded-xl border p-3.5 space-y-1.5"
					style="background: var(--warn-soft); border-color: transparent;"
				>
					<p class="font-semibold" style="color: var(--warn);">
						System Outbound SMTP Not Configured — Manual Link Fallback
					</p>
					<p style="color: var(--text-secondary);">
						vPanel uses one central SMTP mailer for Core &amp; all plugins. You can configure Resend/SES/local Mail Server in <a href="/settings/notifications" class="underline font-medium">Settings → Alerts &amp; Notifications</a>, or generate a copyable one-time link below to send via WhatsApp/Telegram.
					</p>
				</div>
			{/if}

			{#if resetResult}
				<div class="vp-card-subtle p-3.5 space-y-2">
					<p class="font-semibold">
						{resetResult.delivery === 'email'
							? `Reset email dispatched via ${resetResult.via}`
							: 'One-Time Password Reset Link (expires in 30 mins)'}
					</p>
					<div class="flex items-center gap-2">
						<input
							type="text"
							readonly
							class="vp-input flex-1 font-mono text-[11px]"
							value={resetResult.resetUrl}
						/>
						<button type="button" class="vp-btn vp-btn-secondary shrink-0 text-xs" onclick={() => void copyResetUrl()}>
							<Copy size={12} />
							Copy
						</button>
					</div>
				</div>
			{/if}
		</div>

		{#snippet footer()}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (resetModalOpen = false)}>
				Close
			</button>
			{#if !resetResult}
				<button type="button" class="vp-btn vp-btn-primary" onclick={triggerReset}>
					<KeyRound size={13} />
					{panelStore.isSystemMailerReady()
						? 'Send Reset Email Now'
						: 'Generate One-Time Reset Link'}
				</button>
			{/if}
		{/snippet}
	</Modal>
{/if}
