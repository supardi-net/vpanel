<script lang="ts">
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import {
		fetchLiveMailDeliverability,
		type LiveMailDeliverabilityReport
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		AlertTriangle,
		CheckCircle2,
		ChevronRight,
		Globe,
		Plus,
		RefreshCw,
		ShieldCheck,
		Trash2
	} from '@lucide/svelte';

	let addDomainOpen = $state(false);
	let newDomain = $state('');
	let newDomainQuota = $state(5);
	let newDomainMaxMailboxes = $state(25);
	let newDomainCatchAll = $state(false);
	let deliverability = $state<LiveMailDeliverabilityReport | null>(null);
	let checkingDeliverability = $state(false);
	let deliverabilityExpanded = $state(false);
	let lastDeliverabilityKey: string | null = null;

	async function runDeliverabilityAudit() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		checkingDeliverability = true;
		const res = await fetchLiveMailDeliverability(
			panelStore.liveApiBase,
			untrack(() => panelStore.liveNodeId())
		);
		checkingDeliverability = false;
		if (res) deliverability = res;
	}

	$effect(() => {
		const isLive = panelStore.backendMode === 'live' && panelStore.liveApiBase !== null;
		const srv = panelStore.activeServerId;
		const domCount = panelStore.mail.domains.length;
		if (isLive && srv) {
			const key = `${srv}::${domCount}`;
			if (key !== lastDeliverabilityKey) {
				lastDeliverabilityKey = key;
				untrack(() => {
					void runDeliverabilityAudit();
				});
			}
		} else {
			lastDeliverabilityKey = null;
			deliverability = null;
		}
	});

	const totalUsedGb = $derived(
		(panelStore.mail.mailboxes.reduce((sum, m) => sum + m.usedMb, 0) / 1024).toFixed(2)
	);

	function mailboxCountFor(domain: string): number {
		return panelStore.mail.mailboxes.filter((m) => m.domain === domain).length;
	}

	function aliasCountFor(domain: string): number {
		return panelStore.mail.aliases.filter((a) => a.domain === domain).length;
	}

	async function handleAddDomain(e: SubmitEvent) {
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
			await goto(`/plugins/mail-suite/domains/${encodeURIComponent(created.domain)}?tab=dns`);
		}
	}
</script>

<div class="space-y-5">
	<!-- Quick Enterprise Overview Metrics -->
	<section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Mail Domains</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.domains.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">Independent from Nginx</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Total Mailboxes</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.mailboxes.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">{totalUsedGb} GB used</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Spam Blocked</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.spamBlockedPercent}%</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
				Rspamd {panelStore.mail.antiSpam.preset}
			</p>
		</div>
		<div class="vp-card p-3.5">
			<p class="text-xs" style="color: var(--text-secondary);">Delivery Queue</p>
			<p class="mt-1 font-mono text-xl font-semibold">{panelStore.mail.queue.length}</p>
			<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
				{panelStore.mail.sent24h.toLocaleString()} sent (24h)
			</p>
		</div>
	</section>

	<!-- Deliverability & Mail-Tester 10/10 Readiness Card (Live Sidecar) -->
	{#if deliverability}
		<section class="vp-card p-4 space-y-3">
			<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
				<div class="flex items-center gap-3">
					<div
						class="flex size-10 shrink-0 items-center justify-center rounded-xl font-mono text-sm font-bold"
						style={deliverability.score >= 9.0
							? 'background: var(--ok-soft); color: var(--ok);'
							: deliverability.score >= 7.0
								? 'background: var(--accent-soft); color: var(--accent);'
								: 'background: var(--warn-soft); color: var(--warn);'}
					>
						{deliverability.score.toFixed(1)}
					</div>
					<div>
						<div class="flex flex-wrap items-center gap-2">
							<h3 class="text-xs font-semibold">Mail-Tester 10/10 Deliverability Readiness</h3>
							<Badge tone={deliverability.score >= 9.0 ? 'ok' : deliverability.score >= 7.0 ? 'info' : 'warn'} dot>
								{deliverability.score.toFixed(1)} / {deliverability.maxScore} · {deliverability.grade}
							</Badge>
							{#if deliverability.dkimMilterActive}
								<Badge tone="ok">OpenDKIM Signing Active</Badge>
							{/if}
							{#if deliverability.headerPrivacyActive}
								<Badge tone="ok">Anti-PBL Header Privacy</Badge>
							{/if}
						</div>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							HELO: <span class="font-mono">{deliverability.postfixHostname || 'unset'}</span> ·
							Audited {deliverability.checkedAt}
						</p>
					</div>
				</div>
				<div class="flex items-center gap-2">
					<button
						type="button"
						class="vp-btn vp-btn-ghost text-xs"
						onclick={() => (deliverabilityExpanded = !deliverabilityExpanded)}
					>
						{deliverabilityExpanded ? 'Hide Checklist' : 'View Checklist'}
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-xs"
						disabled={checkingDeliverability}
						onclick={() => void runDeliverabilityAudit()}
					>
						<RefreshCw size={13} class={checkingDeliverability ? 'animate-spin' : ''} />
						Re-check
					</button>
				</div>
			</div>

			{#if deliverabilityExpanded}
				<div class="grid gap-2 border-t pt-3 md:grid-cols-2" style="border-color: var(--border-subtle);">
					{#each deliverability.checks as chk (chk.id)}
						<div
							class="rounded-lg border p-3 text-xs space-y-1"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
						>
							<div class="flex items-center justify-between gap-2">
								<span class="flex items-center gap-1.5 font-medium">
									{#if chk.passed}
										<CheckCircle2 size={14} style="color: var(--ok);" />
									{:else}
										<AlertTriangle size={14} style="color: var(--warn);" />
									{/if}
									{chk.title}
								</span>
								<span class="font-mono text-[11px] font-semibold">
									{chk.points.toFixed(1)}/{chk.maxPoints.toFixed(1)}
								</span>
							</div>
							<p class="text-[11px]" style="color: var(--text-secondary);">{chk.detail}</p>
							{#if !chk.passed}
								<p class="text-[11px]" style="color: var(--warn);">Fix: {chk.hint}</p>
							{/if}
						</div>
					{/each}
				</div>
			{/if}
		</section>
	{/if}

	<!-- Domains Section Header -->
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Mail Domains</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Select any domain to open its mailboxes, aliases, DKIM/DNS records, and rate limits.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-primary shrink-0 self-start sm:self-auto"
			onclick={() => (addDomainOpen = true)}
		>
			<Plus size={14} />
			Add Mail Domain
		</button>
	</div>

	<!-- Domain List (Click to drill down) -->
	{#if panelStore.mail.domains.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<div
				class="flex size-11 items-center justify-center rounded-xl"
				style="background: var(--accent-soft); color: var(--accent);"
			>
				<Globe size={20} />
			</div>
			<h4 class="mt-3 text-sm font-semibold">No mail domains yet</h4>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Start by adding a domain dedicated to email. vPanel will generate DKIM keys and guide you
				through DNS setup automatically.
			</p>
			<button
				type="button"
				class="vp-btn vp-btn-primary mt-4"
				onclick={() => (addDomainOpen = true)}
			>
				<Plus size={14} />
				Add First Mail Domain
			</button>
		</div>
	{:else}
		<div class="space-y-3">
			{#each panelStore.mail.domains as d (d.id)}
				<article class="vp-card p-4 transition-colors">
					<div class="flex flex-col justify-between gap-4 lg:flex-row lg:items-center">
						<div class="min-w-0 space-y-2">
							<div class="flex flex-wrap items-center gap-2">
								<a
									href="/plugins/mail-suite/domains/{encodeURIComponent(d.domain)}"
									class="font-mono text-sm font-semibold hover:underline"
								>
									{d.domain}
								</a>
								{#if d.status === 'active'}
									<Badge tone="ok" dot>Active</Badge>
								{:else}
									<Badge tone="warn" dot>Pending DNS</Badge>
								{/if}
								{#if d.catchAll}
									<Badge tone="info">Catch-All</Badge>
								{/if}
							</div>

							<div
								class="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs"
								style="color: var(--text-secondary);"
							>
								<span class="font-mono">
									{mailboxCountFor(d.domain)} / {d.maxMailboxes} mailboxes
								</span>
								<span class="font-mono">{aliasCountFor(d.domain)} aliases</span>
								<span class="font-mono">Default {d.defaultQuotaGb} GB</span>
								<span class="font-mono">Limit {d.rateLimitPerHour}/hr</span>
							</div>

							<!-- DNS Health Pills -->
							<div class="flex flex-wrap items-center gap-1.5 font-mono text-[10px]">
								{#each [
									{ label: 'MX', ok: d.dnsVerified.mx },
									{ label: 'SPF', ok: d.dnsVerified.spf },
									{ label: `DKIM ${d.dkimBits}`, ok: d.dnsVerified.dkim },
									{ label: 'DMARC', ok: d.dnsVerified.dmarc }
								] as rec (rec.label)}
									<span
										class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold"
										style={rec.ok
											? 'background: var(--ok-soft); color: var(--ok);'
											: 'background: var(--warn-soft); color: var(--warn);'}
									>
										{#if rec.ok}
											<ShieldCheck size={10} />
										{/if}
										{rec.label}
									</span>
								{/each}
							</div>
						</div>

						<div class="flex shrink-0 items-center gap-1.5">
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-2"
								style="color: var(--danger);"
								aria-label="Delete domain {d.domain}"
								onclick={async () => {
									const ok = await confirmStore.ask({
										title: 'Delete Mail Domain Permanently?',
										description:
											'Removes this mail domain along with all associated mailboxes, forwarding aliases, and DKIM keys.',
										target: `${d.domain} (${mailboxCountFor(d.domain)} mailboxes · ${aliasCountFor(d.domain)} aliases)`,
										consequence:
											'Incoming emails for this domain will bounce and stored mailbox data will be removed.',
										confirmLabel: 'Hold to Delete Domain',
										mode: 'hold'
									});
									if (ok) panelStore.removeMailDomain(d.id);
								}}
							>
								<Trash2 size={14} />
							</button>
							<a
								href="/plugins/mail-suite/domains/{encodeURIComponent(d.domain)}"
								class="vp-btn vp-btn-secondary"
							>
								<span>Manage Domain</span>
								<ChevronRight size={14} />
							</a>
						</div>
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>

<!-- Add Mail Domain Modal -->
<Modal
	open={addDomainOpen}
	title="Add Mail Domain"
	subtitle="Creates an isolated Postfix/Dovecot domain with automatic 2048-bit DKIM keys."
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
			Add Domain & Setup DNS
		</button>
	{/snippet}
</Modal>
