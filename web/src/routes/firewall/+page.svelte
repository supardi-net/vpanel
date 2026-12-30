<script lang="ts">
	import type { FirewallRule } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Lock, Plus, Power, Shield, ShieldCheck, ShieldOff, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let port = $state('');
	let protocol = $state<FirewallRule['protocol']>('tcp');
	let direction = $state<FirewallRule['direction']>('in');
	let action = $state<FirewallRule['action']>('allow');
	let source = $state('Anywhere');
	let comment = $state('');

	const firewallBackend = $derived(panelStore.settings.firewallBackend ?? 'ufw');
	const backendBadge = $derived.by(() => {
		const b = firewallBackend.toLowerCase();
		if (b === 'ufw') return { label: 'Engine: UFW', tone: 'accent' as const };
		if (b === 'nftables') return { label: 'Engine: nftables (Fallback)', tone: 'warn' as const };
		if (b === 'none') return { label: 'No Firewall Engine', tone: 'danger' as const };
		return { label: `Engine: ${firewallBackend.toUpperCase()}`, tone: 'neutral' as const };
	});

	const quickPresets = [
		{
			label: 'Mail (25,465,587,993)',
			port: '25, 465, 587, 993',
			protocol: 'tcp' as const,
			comment: 'SMTP / IMAP Mail'
		},
		{
			label: 'WireGuard (51820/udp)',
			port: '51820',
			protocol: 'udp' as const,
			comment: 'WireGuard VPN'
		},
		{ label: 'DNS (53)', port: '53', protocol: 'any' as const, comment: 'Authoritative DNS' }
	];

	function isAntiLockoutProtected(rule: FirewallRule): boolean {
		const ports = rule.port.split(',').map((p) => p.trim());
		const panelPortStr = String(panelStore.settings.panelPort);
		return rule.action === 'allow' && (ports.includes('22') || ports.includes(panelPortStr));
	}

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!port.trim()) return;
		panelStore.addFirewallRule({
			port: port.trim(),
			protocol,
			direction,
			action,
			source: source.trim() || 'Anywhere',
			comment: comment.trim() || `Port ${port.trim()}`
		});
		port = '';
		comment = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<section class="vp-card p-5">
		<div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
			<div class="flex items-start gap-3.5">
				<div
					class="flex size-10 shrink-0 items-center justify-center rounded-xl"
					style={panelStore.settings.firewallEnabled
						? 'background: var(--ok-soft); color: var(--ok);'
						: 'background: var(--danger-soft); color: var(--danger);'}
				>
					{#if panelStore.settings.firewallEnabled}
						<ShieldCheck size={20} />
					{:else}
						<ShieldOff size={20} />
					{/if}
				</div>
				<div>
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="text-base font-semibold tracking-tight">{t('firewall.title')}</h2>
						<Badge tone={panelStore.settings.firewallEnabled ? 'ok' : 'danger'} dot>
							{panelStore.settings.firewallEnabled ? t('common.active') : t('common.disabled')}
						</Badge>
						<Badge tone={backendBadge.tone}>
							{backendBadge.label}
						</Badge>
					</div>
					<p class="mt-1 text-xs" style="color: var(--text-secondary);">
						{t('firewall.subtitle', {
							policy: panelStore.settings.defaultInboundPolicy.toUpperCase()
						})}
					</p>
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs font-mono"
					onclick={() =>
						panelStore.updateSettings({
							defaultInboundPolicy:
								panelStore.settings.defaultInboundPolicy === 'deny' ? 'allow' : 'deny'
						})}
				>
					Default: {panelStore.settings.defaultInboundPolicy.toUpperCase()}
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary"
					onclick={() => panelStore.toggleFirewallGlobal()}
				>
					<Power size={14} />
					{panelStore.settings.firewallEnabled
						? t('firewall.disableFirewall')
						: t('firewall.enableFirewall')}
				</button>
				<button type="button" class="vp-btn vp-btn-primary" onclick={() => (addOpen = true)}>
					<Plus size={14} />
					{t('firewall.addRule')}
				</button>
			</div>
		</div>
	</section>

	<div class="flex flex-wrap items-center gap-2 text-xs">
		<span style="color: var(--text-muted);">{t('firewall.quickPreset')}</span>
		{#each quickPresets as preset (preset.label)}
			<button
				type="button"
				class="rounded-md border px-2.5 py-1 transition-colors"
				style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-secondary);"
				onclick={() =>
					panelStore.addFirewallRule({
						port: preset.port,
						protocol: preset.protocol,
						direction: 'in',
						action: 'allow',
						source: 'Anywhere',
						comment: preset.comment
					})}
			>
				+ {preset.label}
			</button>
		{/each}
	</div>

	{#if !panelStore.isSectionLoading('firewall') && panelStore.firewallRules.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<Shield size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No firewall rules configured yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Add custom port rules or use a quick preset above to control inbound and outbound traffic.
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				{t('firewall.addRule')}
			</button>
		</div>
	{:else}
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label={t('firewall.title')} class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>{t('firewall.colPort')}</th>
					<th>{t('firewall.colAction')}</th>
					<th>{t('firewall.colDirection')}</th>
					<th>{t('firewall.colSource')}</th>
					<th>{t('firewall.colComment')}</th>
					<th class="text-right">{t('firewall.colControl')}</th>
				</tr>
			</thead>
			<tbody>
				{#if panelStore.isSectionLoading('firewall')}
					{#each [1, 2, 3, 4] as row (row)}
						<tr aria-busy="true">
							<td colspan="6" class="py-3">
								<div class="flex items-center justify-between gap-4">
									<Skeleton class="h-4 w-24" />
									<Skeleton class="h-5 w-16 rounded-full" />
									<Skeleton class="h-4 w-48" />
									<Skeleton class="h-6 w-16" />
								</div>
							</td>
						</tr>
					{/each}
				{:else}
				{#each panelStore.firewallRules as rule (rule.id)}
					<tr style:opacity={rule.enabled ? '1' : '0.55'}>
						<th scope="row">
							<div class="flex items-center gap-2">
								<Shield size={14} style="color: var(--text-muted);" />
								<span class="font-mono text-xs font-semibold">{rule.port}/{rule.protocol}</span>
							</div>
						</th>
						<td>
							<Badge tone={rule.action === 'allow' ? 'ok' : 'danger'}>
								{rule.action.toUpperCase()}
							</Badge>
						</td>
						<td class="font-mono text-xs uppercase" style="color: var(--text-secondary);">
							{rule.direction}
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">{rule.source}</td>
						<td>
							<div class="flex flex-wrap items-center gap-2 text-xs">
								<span>{rule.comment}</span>
								{#if isAntiLockoutProtected(rule)}
									<Badge tone="ok">Anti-Lockout Protected</Badge>
								{/if}
								{#if rule.managedByPlugin}
									<Badge tone="accent">Plugin: {rule.managedByPlugin}</Badge>
								{/if}
							</div>
						</td>
						<td>
							<div class="flex items-center justify-end gap-1">
								{#if isAntiLockoutProtected(rule)}
									<span
										class="inline-flex items-center gap-1 px-2 py-1 text-[11px]"
										style="color: var(--text-muted);"
										title="Protected so you cannot lock yourself out of SSH or vPanel"
									>
										<Lock size={12} /> Locked
									</span>
								{:else}
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										aria-label="Toggle rule {rule.port}"
										onclick={() => panelStore.toggleFirewallRule(rule.id)}
									>
										<Power size={14} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										aria-label="{t('common.delete')} rule {rule.port}"
										onclick={async () => {
											const isCrucialPort = /\b(80|443|2083|8443|22|5432|3306)\b/.test(rule.port);
											const ok = await confirmStore.ask({
												title: 'Delete Firewall Rule?',
												description:
													'Removes this rule from the server firewall immediately, altering inbound/outbound traffic filtering.',
												target: `${rule.action.toUpperCase()} ${rule.port}/${rule.protocol} (${rule.source})`,
												consequence: isCrucialPort
													? 'This rule governs a critical web/service port. Removing it may drop live user traffic.'
													: undefined,
												confirmLabel: isCrucialPort ? 'Hold to Delete Rule' : 'Delete Rule',
												mode: isCrucialPort ? 'hold' : 'click'
											});
											if (ok) panelStore.deleteFirewallRule(rule.id);
										}}
									>
										<Trash2 size={14} />
									</button>
								{/if}
							</div>
						</td>
					</tr>
				{/each}
				{/if}
			</tbody>
		</table>
	</div>
	{/if}
</div>

<Modal open={addOpen} title={t('firewall.modalTitle')} onclose={() => (addOpen = false)}>
	<form id="add-fw-form" onsubmit={handleAdd} class="space-y-3.5">
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('firewall.portLabel')}</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					bind:value={port}
					placeholder="8080 or 3000:3010"
					class="vp-input w-full font-mono"
				/>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('firewall.protocolLabel')}</span>
				<select bind:value={protocol} class="vp-input w-full font-mono">
					<option value="tcp">TCP</option>
					<option value="udp">UDP</option>
					<option value="any">TCP & UDP</option>
				</select>
			</label>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('firewall.actionLabel')}</span>
				<select bind:value={action} class="vp-input w-full">
					<option value="allow">ALLOW</option>
					<option value="deny">DENY</option>
				</select>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('firewall.directionLabel')}</span>
				<select bind:value={direction} class="vp-input w-full">
					<option value="in">Inbound</option>
					<option value="out">Outbound</option>
				</select>
			</label>
		</div>

		<label class="block space-y-1 text-xs font-medium">
			<span>{t('firewall.sourceLabel')}</span>
			<input
				type="text"
				bind:value={source}
				placeholder="Anywhere or 10.0.0.0/8"
				class="vp-input w-full font-mono"
			/>
		</label>

		<label class="block space-y-1 text-xs font-medium">
			<span>{t('firewall.commentLabel')}</span>
			<input type="text" bind:value={comment} placeholder="Internal App API" class="vp-input w-full" />
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-fw-form" class="vp-btn vp-btn-primary">
			{t('firewall.applyRule')}
		</button>
	{/snippet}
</Modal>
