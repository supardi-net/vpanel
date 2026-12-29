<script lang="ts">
	import type { MailDomain, PluginManifest } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		AtSign,
		CheckCircle2,
		Copy,
		Forward,
		Globe,
		Mail,
		Plus,
		Power,
		RefreshCw,
		ShieldCheck,
		SlidersHorizontal,
		Trash2
	} from '@lucide/svelte';

	interface Props {
		plugin: PluginManifest;
	}

	let { plugin }: Props = $props();

	let activeTab = $state<'domains' | 'mailboxes' | 'aliases' | 'smtp'>('domains');
	let domainFilter = $state<string>('all');

	// Modals
	let addDomainOpen = $state(false);
	let addMailboxOpen = $state(false);
	let addAliasOpen = $state(false);
	let dnsModalDomainId = $state<string | null>(null);

	// Add Domain form
	let newDomain = $state('');
	let newDomainQuota = $state(5);
	let newDomainMaxMailboxes = $state(25);
	let newDomainCatchAll = $state(false);

	// Add Mailbox form
	let mbLocalPart = $state('');
	let mbDomain = $state('');
	let mbPassword = $state('');
	let mbQuotaGb = $state(5);

	// Add Alias form
	let alLocalPart = $state('');
	let alDomain = $state('');
	let alDestination = $state('');

	const dnsModalDomain = $derived<MailDomain | null>(
		dnsModalDomainId ? panelStore.mail.domains.find((d) => d.id === dnsModalDomainId) ?? null : null
	);

	const filteredMailboxes = $derived(
		domainFilter === 'all'
			? panelStore.mail.mailboxes
			: panelStore.mail.mailboxes.filter((m) => m.domain === domainFilter)
	);

	const totalUsedGb = $derived(
		(panelStore.mail.mailboxes.reduce((sum, m) => sum + m.usedMb, 0) / 1024).toFixed(2)
	);

	function openAddMailboxModal() {
		mbLocalPart = '';
		mbPassword = '';
		mbDomain =
			domainFilter !== 'all'
				? domainFilter
				: (panelStore.mail.domains[0]?.domain ?? '');
		const matchedDomain = panelStore.mail.domains.find((d) => d.domain === mbDomain);
		mbQuotaGb = matchedDomain?.defaultQuotaGb ?? 5;
		addMailboxOpen = true;
	}

	function openAddAliasModal() {
		alLocalPart = '';
		alDestination = '';
		alDomain = panelStore.mail.domains[0]?.domain ?? '';
		addAliasOpen = true;
	}

	function handleAddDomain(e: SubmitEvent) {
		e.preventDefault();
		if (!newDomain.trim()) return;
		const created = panelStore.addMailDomain({
			domain: newDomain,
			defaultQuotaGb: newDomainQuota,
			maxMailboxes: newDomainMaxMailboxes,
			catchAll: newDomainCatchAll
		});
		newDomain = '';
		newDomainCatchAll = false;
		addDomainOpen = false;
		if (created) {
			dnsModalDomainId = created.id;
		}
	}

	function handleAddMailbox(e: SubmitEvent) {
		e.preventDefault();
		if (!mbLocalPart.trim() || !mbDomain) return;
		panelStore.addMailMailbox({
			localPart: mbLocalPart,
			domain: mbDomain,
			quotaGb: mbQuotaGb
		});
		addMailboxOpen = false;
	}

	function handleAddAlias(e: SubmitEvent) {
		e.preventDefault();
		if (!alLocalPart.trim() || !alDomain || !alDestination.trim()) return;
		panelStore.addMailAlias({
			localPart: alLocalPart,
			domain: alDomain,
			destination: alDestination
		});
		addAliasOpen = false;
	}

	async function copyText(val: string, label: string) {
		try {
			await navigator.clipboard.writeText(val);
			toastStore.push(`${label} copied`, { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}

	function mailboxCountFor(domain: string): number {
		return panelStore.mail.mailboxes.filter((m) => m.domain === domain).length;
	}
</script>

<div class="space-y-6">
	<!-- Mail Summary Metrics -->
	<section class="grid grid-cols-2 gap-4 lg:grid-cols-4">
		<div class="vp-card p-4">
			<p class="text-xs" style="color: var(--text-secondary);">Mail Domains</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.domains.length}</p>
			<p class="mt-1 text-[11px]" style="color: var(--text-muted);">Independent from Nginx sites</p>
		</div>
		<div class="vp-card p-4">
			<p class="text-xs" style="color: var(--text-secondary);">Mailboxes</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.mailboxes.length}</p>
			<p class="mt-1 text-[11px]" style="color: var(--text-muted);">{totalUsedGb} GB storage used</p>
		</div>
		<div class="vp-card p-4">
			<p class="text-xs" style="color: var(--text-secondary);">Aliases & Forwarding</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.aliases.length}</p>
			<p class="mt-1 text-[11px]" style="color: var(--text-muted);">
				{panelStore.mail.spamBlockedPercent}% spam blocked (Rspamd)
			</p>
		</div>
		<div class="vp-card p-4">
			<p class="text-xs" style="color: var(--text-secondary);">Mail Queue</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.queueCount}</p>
			<p class="mt-1 text-[11px]" style="color: var(--text-muted);">
				{panelStore.mail.sent24h.toLocaleString()} sent (24h)
			</p>
		</div>
	</section>

	<!-- Standard Mail Server Tabs: Domains -> Mailboxes -> Aliases -> SMTP -->
	<div
		class="flex flex-wrap items-center justify-between gap-3 border-b pb-3"
		style="border-color: var(--border-subtle);"
	>
		<div
			class="inline-flex flex-wrap rounded-lg border p-0.5 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			role="tablist"
			aria-label="Mail server sections"
		>
			{#each [
				{ id: 'domains', label: `1. Mail Domains (${panelStore.mail.domains.length})`, icon: Globe },
				{ id: 'mailboxes', label: `2. Mailboxes (${panelStore.mail.mailboxes.length})`, icon: Mail },
				{ id: 'aliases', label: `3. Aliases (${panelStore.mail.aliases.length})`, icon: Forward },
				{ id: 'smtp', label: '4. SMTP & Anti-Spam', icon: SlidersHorizontal }
			] as tab (tab.id)}
				<button
					type="button"
					role="tab"
					aria-selected={activeTab === tab.id}
					onclick={() => (activeTab = tab.id as typeof activeTab)}
					class="inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium transition-colors"
					style={activeTab === tab.id
						? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
						: 'color: var(--text-secondary);'}
				>
					<tab.icon size={13} />
					<span>{tab.label}</span>
				</button>
			{/each}
		</div>

		{#if activeTab === 'domains'}
			<button type="button" class="vp-btn vp-btn-primary" onclick={() => (addDomainOpen = true)}>
				<Plus size={14} />
				Add Mail Domain
			</button>
		{:else if activeTab === 'mailboxes'}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				disabled={panelStore.mail.domains.length === 0}
				onclick={openAddMailboxModal}
			>
				<Plus size={14} />
				Add Mailbox
			</button>
		{:else if activeTab === 'aliases'}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				disabled={panelStore.mail.domains.length === 0}
				onclick={openAddAliasModal}
			>
				<Plus size={14} />
				Add Alias
			</button>
		{/if}
	</div>

	<!-- TAB 1: MAIL DOMAINS -->
	{#if activeTab === 'domains'}
		<div class="space-y-3">
			<p class="text-xs" style="color: var(--text-secondary);">
				Add domains dedicated to Postfix/Dovecot email routing. Mail domains are managed
				independently from Nginx web virtual hosts.
			</p>

			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Mail domains" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>Mail Domain</th>
							<th>Mailboxes</th>
							<th>DNS Auth (MX / SPF / DKIM / DMARC)</th>
							<th>Default Quota</th>
							<th>Status</th>
							<th class="text-right">{t('common.actions')}</th>
						</tr>
					</thead>
					<tbody>
						{#if panelStore.mail.domains.length === 0}
							<tr>
								<td colspan="6" class="py-10 text-center text-xs" style="color: var(--text-muted);">
									No mail domains configured yet. Add your first mail domain before creating mailboxes.
								</td>
							</tr>
						{:else}
							{#each panelStore.mail.domains as d (d.id)}
								<tr>
									<th scope="row">
										<div class="flex items-center gap-2">
											<span class="font-mono text-xs font-semibold">{d.domain}</span>
											{#if d.catchAll}
												<Badge tone="info">Catch-All</Badge>
											{/if}
										</div>
									</th>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">
										{mailboxCountFor(d.domain)} / {d.maxMailboxes}
									</td>
									<td>
										<div class="flex flex-wrap gap-1 font-mono text-[10px]">
											{#each [
												{ label: 'MX', ok: d.dnsVerified.mx },
												{ label: 'SPF', ok: d.dnsVerified.spf },
												{ label: 'DKIM', ok: d.dnsVerified.dkim },
												{ label: 'DMARC', ok: d.dnsVerified.dmarc }
											] as rec (rec.label)}
												<span
													class="rounded px-1.5 py-0.5 font-semibold"
													style={rec.ok
														? 'background: var(--ok-soft); color: var(--ok);'
														: 'background: var(--warn-soft); color: var(--warn);'}
												>
													{rec.label}
												</span>
											{/each}
										</div>
									</td>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">
										{d.defaultQuotaGb} GB
									</td>
									<td>
										{#if d.status === 'active'}
											<Badge tone="ok" dot>Active</Badge>
										{:else}
											<Badge tone="warn" dot>Pending DNS</Badge>
										{/if}
									</td>
									<td>
										<div class="flex items-center justify-end gap-1">
											<button
												type="button"
												class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
												onclick={() => (dnsModalDomainId = d.id)}
											>
												<ShieldCheck size={13} />
												DNS Records
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
												onclick={() => {
													domainFilter = d.domain;
													activeTab = 'mailboxes';
												}}
											>
												Mailboxes
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label="Delete domain {d.domain}"
												onclick={() => panelStore.removeMailDomain(d.id)}
											>
												<Trash2 size={14} />
											</button>
										</div>
									</td>
								</tr>
							{/each}
						{/if}
					</tbody>
				</table>
			</div>
		</div>

	<!-- TAB 2: MAILBOXES -->
	{:else if activeTab === 'mailboxes'}
		<div class="space-y-3">
			{#if panelStore.mail.domains.length === 0}
				<div class="vp-card flex flex-col items-center justify-center p-10 text-center">
					<p class="text-sm font-medium">Add a Mail Domain first</p>
					<p class="mt-1 text-xs" style="color: var(--text-secondary);">
						Mailboxes must belong to an existing domain configured in the Mail Domains tab.
					</p>
					<button
						type="button"
						class="vp-btn vp-btn-primary mt-4"
						onclick={() => {
							activeTab = 'domains';
							addDomainOpen = true;
						}}
					>
						<Plus size={14} />
						Add Mail Domain
					</button>
				</div>
			{:else}
				<div class="flex flex-wrap items-center gap-2 text-xs">
					<span style="color: var(--text-muted);">Filter domain:</span>
					<button
						type="button"
						class="rounded-full border px-2.5 py-1 font-mono"
						style={domainFilter === 'all'
							? 'background: var(--accent-soft); color: var(--accent); border-color: var(--accent-border);'
							: 'background: var(--bg-surface); color: var(--text-secondary); border-color: var(--border-subtle);'}
						onclick={() => (domainFilter = 'all')}
					>
						All ({panelStore.mail.mailboxes.length})
					</button>
					{#each panelStore.mail.domains as d (d.id)}
						<button
							type="button"
							class="rounded-full border px-2.5 py-1 font-mono"
							style={domainFilter === d.domain
								? 'background: var(--accent-soft); color: var(--accent); border-color: var(--accent-border);'
								: 'background: var(--bg-surface); color: var(--text-secondary); border-color: var(--border-subtle);'}
							onclick={() => (domainFilter = d.domain)}
						>
							{d.domain} ({mailboxCountFor(d.domain)})
						</button>
					{/each}
				</div>

				<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
				<div tabindex="0" role="region" aria-label="Mailboxes" class="vp-table-wrapper">
					<table class="vp-table">
						<thead>
							<tr>
								<th>Mailbox Address</th>
								<th>Domain</th>
								<th>Storage / Quota</th>
								<th>Status</th>
								<th class="text-right">{t('common.actions')}</th>
							</tr>
						</thead>
						<tbody>
							{#each filteredMailboxes as mb (mb.id)}
								<tr>
									<th scope="row" class="font-mono text-xs">{mb.address}</th>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">
										{mb.domain}
									</td>
									<td class="font-mono text-xs" style="color: var(--text-secondary);">
										{mb.usedMb >= 1024
											? `${(mb.usedMb / 1024).toFixed(2)} GB`
											: `${mb.usedMb} MB`} / {mb.quotaGb} GB
									</td>
									<td>
										{#if mb.status === 'active'}
											<Badge tone="ok" dot>Active</Badge>
										{:else}
											<Badge tone="warn" dot>Suspended</Badge>
										{/if}
									</td>
									<td>
										<div class="flex items-center justify-end gap-1">
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												title={mb.status === 'active' ? 'Suspend mailbox' : 'Resume mailbox'}
												aria-label="Toggle {mb.address}"
												onclick={() => panelStore.toggleMailMailboxStatus(mb.id)}
											>
												<Power size={14} />
											</button>
											<button
												type="button"
												class="vp-btn vp-btn-ghost p-1.5"
												style="color: var(--danger);"
												aria-label="Delete {mb.address}"
												onclick={() => panelStore.removeMailMailbox(mb.id)}
											>
												<Trash2 size={14} />
											</button>
										</div>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</div>

	<!-- TAB 3: ALIASES & FORWARDING -->
	{:else if activeTab === 'aliases'}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Mail aliases" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Alias Address</th>
						<th>Forwards To</th>
						<th>Domain</th>
						<th>Status</th>
						<th class="text-right">{t('common.actions')}</th>
					</tr>
				</thead>
				<tbody>
					{#if panelStore.mail.aliases.length === 0}
						<tr>
							<td colspan="5" class="py-8 text-center text-xs" style="color: var(--text-muted);">
								No forwarding aliases yet.
							</td>
						</tr>
					{:else}
						{#each panelStore.mail.aliases as al (al.id)}
							<tr>
								<th scope="row" class="font-mono text-xs">{al.source}</th>
								<td class="font-mono text-xs" style="color: var(--text-secondary);">
									{al.destination}
								</td>
								<td class="font-mono text-xs" style="color: var(--text-muted);">{al.domain}</td>
								<td>
									<Badge tone="ok" dot>Active</Badge>
								</td>
								<td>
									<div class="flex justify-end">
										<button
											type="button"
											class="vp-btn vp-btn-ghost p-1.5"
											style="color: var(--danger);"
											aria-label="Delete alias {al.source}"
											onclick={() => panelStore.removeMailAlias(al.id)}
										>
											<Trash2 size={14} />
										</button>
									</div>
								</td>
							</tr>
						{/each}
					{/if}
				</tbody>
			</table>
		</div>

	<!-- TAB 4: SMTP & ANTI-SPAM -->
	{:else}
		<section class="vp-card p-5">
			<div class="flex items-center justify-between gap-2">
				<div class="flex items-center gap-2">
					<SlidersHorizontal size={15} style="color: var(--accent);" />
					<h3 class="text-sm font-semibold">Postfix, Dovecot & Rspamd Policy</h3>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-secondary"
					onclick={() => toastStore.push('Postfix mail queue flushed (0 pending)', { tone: 'ok' })}
				>
					<RefreshCw size={13} />
					Flush Queue
				</button>
			</div>
			<div class="mt-3 divide-y" style="border-color: var(--border-subtle);">
				{#each plugin.workspace.quickConfig as cfg (cfg.key)}
					<div
						class="flex flex-col justify-between gap-2 py-3 first:pt-1 last:pb-0 sm:flex-row sm:items-center"
					>
						<div>
							<p class="text-sm font-medium">{cfg.label}</p>
							<p class="text-xs" style="color: var(--text-secondary);">{cfg.description}</p>
						</div>
						<span
							class="self-start rounded-md px-2.5 py-1 font-mono text-xs font-medium sm:self-auto"
							style="background: var(--bg-surface-subtle); color: var(--text-primary);"
						>
							{cfg.value}
						</span>
					</div>
				{/each}
			</div>
		</section>
	{/if}
</div>

<!-- MODAL 1: Add Mail Domain -->
<Modal
	open={addDomainOpen}
	title="Add Mail Domain"
	subtitle="Configure a new Postfix/Dovecot domain independently from Nginx sites."
	onclose={() => (addDomainOpen = false)}
>
	<form id="add-mail-domain-form" onsubmit={handleAddDomain} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>Domain Name</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={newDomain}
				placeholder="company.com"
				class="vp-input w-full font-mono"
			/>
		</label>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Default Mailbox Quota (GB)</span>
				<input
					type="number"
					min="1"
					max="500"
					bind:value={newDomainQuota}
					class="vp-input w-full font-mono"
				/>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Max Mailboxes</span>
				<input
					type="number"
					min="1"
					max="1000"
					bind:value={newDomainMaxMailboxes}
					class="vp-input w-full font-mono"
				/>
			</label>
		</div>

		<label class="flex items-start gap-2.5 pt-1 text-xs">
			<input
				type="checkbox"
				bind:checked={newDomainCatchAll}
				class="mt-0.5 size-4 accent-indigo-500"
			/>
			<span>
				<strong class="block font-medium">Enable Catch-All Routing</strong>
				<span style="color: var(--text-secondary);">
					Forward unmatched addresses on this domain to the primary postmaster mailbox.
				</span>
			</span>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addDomainOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-mail-domain-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Add Mail Domain & Generate DKIM
		</button>
	{/snippet}
</Modal>

<!-- MODAL 2: DNS Records Helper (MX, SPF, DKIM, DMARC) -->
<Modal
	open={dnsModalDomain !== null}
	title={dnsModalDomain ? `DNS Records — ${dnsModalDomain.domain}` : ''}
	subtitle="Add these records at your DNS provider (or PowerDNS plugin) for full deliverability."
	size="lg"
	onclose={() => (dnsModalDomainId = null)}
>
	{#if dnsModalDomain}
		<div class="space-y-3 text-xs">
			{#each [
				{
					type: 'MX',
					host: '@',
					value: `10 mail.${dnsModalDomain.domain}`,
					ok: dnsModalDomain.dnsVerified.mx
				},
				{
					type: 'A',
					host: 'mail',
					value: panelStore.system.ipv4,
					ok: dnsModalDomain.dnsVerified.mx
				},
				{
					type: 'TXT (SPF)',
					host: '@',
					value: `v=spf1 mx ip4:${panelStore.system.ipv4} -all`,
					ok: dnsModalDomain.dnsVerified.spf
				},
				{
					type: 'TXT (DKIM)',
					host: `${dnsModalDomain.dkimSelector}._domainkey`,
					value: dnsModalDomain.dkimPublicKey,
					ok: dnsModalDomain.dnsVerified.dkim
				},
				{
					type: 'TXT (DMARC)',
					host: '_dmarc',
					value: `v=DMARC1; p=quarantine; rua=mailto:postmaster@${dnsModalDomain.domain}`,
					ok: dnsModalDomain.dnsVerified.dmarc
				}
			] as rec (rec.type)}
				<div class="vp-card-subtle space-y-1.5 p-3">
					<div class="flex items-center justify-between gap-2">
						<div class="flex items-center gap-2">
							<span class="font-mono font-semibold">{rec.type}</span>
							<span class="font-mono" style="color: var(--text-muted);">Host: {rec.host}</span>
						</div>
						<div class="flex items-center gap-1.5">
							<Badge tone={rec.ok ? 'ok' : 'warn'}>{rec.ok ? 'Verified' : 'Pending'}</Badge>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1"
								aria-label="Copy {rec.type}"
								onclick={() => void copyText(rec.value, rec.type)}
							>
								<Copy size={13} />
							</button>
						</div>
					</div>
					<code
						class="block overflow-x-auto rounded px-2 py-1.5 font-mono text-[11px]"
						style="background: var(--bg-surface); color: var(--text-secondary);"
					>
						{rec.value}
					</code>
				</div>
			{/each}
		</div>
	{/if}

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (dnsModalDomainId = null)}>
			{t('common.close')}
		</button>
		{#if dnsModalDomain}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => {
					if (dnsModalDomain) panelStore.verifyMailDomainDns(dnsModalDomain.id);
				}}
			>
				<CheckCircle2 size={14} />
				Verify DNS Records
			</button>
		{/if}
	{/snippet}
</Modal>

<!-- MODAL 3: Add Mailbox (scoped to existing Mail Domains) -->
<Modal
	open={addMailboxOpen}
	title="Add Mailbox"
	subtitle="Create a new IMAP/SMTP mailbox under an active mail domain."
	onclose={() => (addMailboxOpen = false)}
>
	<form id="add-mailbox-form" onsubmit={handleAddMailbox} class="space-y-4">
		<div class="space-y-1.5">
			<span class="block text-xs font-medium">Email Address</span>
			<div class="flex items-center gap-1.5">
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					bind:value={mbLocalPart}
					placeholder="sales"
					aria-label="Mailbox username"
					class="vp-input min-w-0 flex-1 font-mono"
				/>
				<span class="px-1 font-mono text-sm" style="color: var(--text-muted);">
					<AtSign size={14} />
				</span>
				<select
					bind:value={mbDomain}
					aria-label="Mail domain"
					class="vp-input min-w-[10rem] font-mono"
				>
					{#each panelStore.mail.domains as d (d.id)}
						<option value={d.domain}>{d.domain}</option>
					{/each}
				</select>
			</div>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Initial Password</span>
				<input
					type="password"
					required
					bind:value={mbPassword}
					placeholder="••••••••••••"
					class="vp-input w-full"
				/>
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>Storage Quota (GB)</span>
				<input
					type="number"
					min="1"
					max="500"
					bind:value={mbQuotaGb}
					class="vp-input w-full font-mono"
				/>
			</label>
		</div>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addMailboxOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-mailbox-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Create Mailbox
		</button>
	{/snippet}
</Modal>

<!-- MODAL 4: Add Alias / Forwarding -->
<Modal
	open={addAliasOpen}
	title="Add Alias / Forwarding"
	subtitle="Forward incoming emails from an alias to one or more destinations."
	onclose={() => (addAliasOpen = false)}
>
	<form id="add-alias-form" onsubmit={handleAddAlias} class="space-y-4">
		<div class="space-y-1.5">
			<span class="block text-xs font-medium">Source Alias</span>
			<div class="flex items-center gap-1.5">
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					bind:value={alLocalPart}
					placeholder="info"
					aria-label="Alias username"
					class="vp-input min-w-0 flex-1 font-mono"
				/>
				<span class="px-1 font-mono text-sm" style="color: var(--text-muted);">@</span>
				<select bind:value={alDomain} aria-label="Alias domain" class="vp-input min-w-[10rem] font-mono">
					{#each panelStore.mail.domains as d (d.id)}
						<option value={d.domain}>{d.domain}</option>
					{/each}
				</select>
			</div>
		</div>

		<label class="block space-y-1.5 text-xs font-medium">
			<span>Forward Destination</span>
			<input
				type="email"
				required
				bind:value={alDestination}
				placeholder="admin@vpanel.dev"
				class="vp-input w-full font-mono"
			/>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addAliasOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-alias-form" class="vp-btn vp-btn-primary">
			<Plus size={14} />
			Save Alias
		</button>
	{/snippet}
</Modal>
