<script lang="ts">
	import type { SystemService } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		ArrowUpCircle,
		CheckCircle2,
		FileText,
		Play,
		RotateCw,
		Search,
		ShieldAlert,
		Square
	} from '@lucide/svelte';

	let activeSection = $state<'services' | 'os-updates'>('services');
	let search = $state('');
	let filter = $state<'all' | 'active' | 'inactive' | 'plugin'>('all');
	let viewingServiceName = $state<string | null>(null);
	let logQuery = $state('');

	const viewingService = $derived<SystemService | null>(
		viewingServiceName ? panelStore.services.find((s) => s.name === viewingServiceName) ?? null : null
	);

	const filteredServiceLogs = $derived.by(() => {
		if (!viewingService) return [];
		const q = logQuery.trim().toLowerCase();
		if (!q) return viewingService.logs;
		return viewingService.logs.filter((l) => l.toLowerCase().includes(q));
	});

	const filteredServices = $derived.by(() => {
		const q = search.trim().toLowerCase();
		return panelStore.services.filter((s) => {
			if (filter === 'active' && s.status !== 'active') return false;
			if (filter === 'inactive' && s.status === 'active') return false;
			if (filter === 'plugin' && !s.managedByPlugin) return false;
			if (q && !`${s.name} ${s.description}`.toLowerCase().includes(q)) return false;
			return true;
		});
	});
</script>

<div class="space-y-5">
	<!-- Section Switcher: Systemd Services vs OS Security Updates -->
	<div
		class="inline-flex rounded-xl border p-1 text-xs"
		style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
		role="tablist"
		aria-label="Services and OS Updates"
	>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'services'}
			class="rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'services'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => (activeSection = 'services')}
		>
			Systemd Units ({panelStore.services.length})
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={activeSection === 'os-updates'}
			class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-medium transition-colors"
			style={activeSection === 'os-updates'
				? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
				: 'color: var(--text-secondary);'}
			onclick={() => (activeSection = 'os-updates')}
		>
			<span>OS Security Updates (apt/dnf)</span>
			{#if panelStore.pendingSecurityOsUpdatesCount > 0}
				<Badge tone="warn">{panelStore.pendingSecurityOsUpdatesCount} CVE</Badge>
			{/if}
		</button>
	</div>

	{#if activeSection === 'services'}
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h2 class="text-lg font-semibold tracking-tight">{t('services.title')}</h2>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				{t('services.subtitle')}
			</p>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<div class="relative">
				<Search
					size={14}
					class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					bind:value={search}
					placeholder={t('services.searchPlaceholder')}
					aria-label={t('services.searchAria')}
					class="vp-input pl-9"
				/>
			</div>

			<div
				class="inline-flex rounded-lg border p-0.5 text-xs"
				style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
			>
				{#each [
					{ id: 'all', label: t('common.all') },
					{ id: 'active', label: t('common.active') },
					{ id: 'inactive', label: t('common.inactive') },
					{ id: 'plugin', label: t('services.tabPlugin') }
				] as tab (tab.id)}
					<button
						type="button"
						onclick={() => (filter = tab.id as typeof filter)}
						class="rounded-md px-2.5 py-1.5 font-medium"
						style={filter === tab.id
							? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
							: 'color: var(--text-secondary);'}
					>
						{tab.label}
					</button>
				{/each}
			</div>
		</div>
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label={t('services.title')} class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>{t('services.colUnit')}</th>
					<th>{t('common.status')}</th>
					<th>{t('services.colBoot')}</th>
					<th>{t('services.colResource')}</th>
					<th>{t('services.colUptime')}</th>
					<th class="text-right">{t('common.actions')}</th>
				</tr>
			</thead>
			<tbody>
				{#if panelStore.isSectionLoading('services')}
					{#each [1, 2, 3, 4, 5] as row (row)}
						<tr aria-busy="true">
							<td colspan="6" class="py-3">
								<div class="flex items-center justify-between gap-4">
									<div class="space-y-1.5 flex-1">
										<Skeleton class="h-4 w-40" />
										<Skeleton class="h-3 w-64" />
									</div>
									<Skeleton class="h-5 w-16 rounded-full" />
									<Skeleton class="h-4 w-24" />
								</div>
							</td>
						</tr>
					{/each}
				{:else}
				{#each filteredServices as svc (svc.name)}
					<tr>
						<th scope="row">
							<div class="flex flex-col gap-0.5">
								<div class="flex items-center gap-2">
									<span class="font-mono text-xs font-semibold">{svc.name}</span>
									{#if svc.managedByPlugin}
										<Badge tone="accent">{t('services.tabPlugin')}</Badge>
									{/if}
								</div>
								<span class="text-xs font-normal" style="color: var(--text-secondary);">
									{svc.description}
								</span>
							</div>
						</th>
						<td>
							{#if svc.status === 'active'}
								<Badge tone="ok" dot>active</Badge>
							{:else if svc.status === 'failed'}
								<Badge tone="danger" dot>failed</Badge>
							{:else}
								<Badge tone="neutral" dot>inactive</Badge>
							{/if}
						</td>
						<td>
							<button
								type="button"
								class="rounded-md border px-2 py-0.5 font-mono text-xs"
								style={svc.enabledAtBoot
									? 'background: var(--ok-soft); color: var(--ok); border-color: transparent;'
									: 'background: var(--bg-surface-subtle); color: var(--text-muted); border-color: var(--border-subtle);'}
								onclick={() => panelStore.controlService(svc.name, 'toggleBoot')}
							>
								{svc.enabledAtBoot ? 'enabled' : 'disabled'}
							</button>
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">
							{svc.memoryMb} MB · {svc.cpuPercent}%
							{#if svc.pid}
								<span style="color: var(--text-muted);">(PID {svc.pid})</span>
							{/if}
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">{svc.uptime}</td>
						<td>
							<div class="flex items-center justify-end gap-1">
								{#if svc.status === 'active'}
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										title="Restart"
										aria-label="Restart {svc.name}"
										onclick={() => panelStore.controlService(svc.name, 'restart')}
									>
										<RotateCw size={14} />
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										title="Stop"
										aria-label="Stop {svc.name}"
										disabled={svc.name === 'vpaneld.service'}
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Stop Systemd Service?',
												description:
													'Stopping a running daemon immediately interrupts active connections and workloads served by this unit.',
												target: svc.name,
												consequence:
													'Any websites, databases, or background jobs depending on this service will go offline until started again.',
												confirmLabel: 'Hold to Stop Service',
												tone: 'warn',
												mode: 'hold'
											});
											if (ok) panelStore.controlService(svc.name, 'stop');
										}}
									>
										<Square size={14} />
									</button>
								{:else}
									<button
										type="button"
										class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
										onclick={() => panelStore.controlService(svc.name, 'start')}
									>
										<Play size={13} />
										{t('services.start')}
									</button>
								{/if}
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									title="View journalctl logs"
									aria-label="Logs {svc.name}"
									onclick={() => {
										viewingServiceName = svc.name;
										void panelStore.loadLiveServiceLogs(svc.name);
									}}
								>
									<FileText size={14} />
								</button>
							</div>
						</td>
					</tr>
				{/each}
				{/if}
			</tbody>
		</table>
	</div>
	{:else}
	<!-- OS Security Updates Panel (Strictly Isolated from .vpkg Plugins) -->
	<section class="space-y-4">
		<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
			<div>
				<div class="flex items-center gap-2">
					<ShieldAlert size={16} style="color: var(--warn);" />
					<h2 class="text-base font-semibold tracking-tight">OS Package &amp; Security CVE Updates</h2>
				</div>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Managed via native distro repository (<code class="font-mono">apt</code>/<code class="font-mono">dnf</code>) and strictly isolated from vPanel <code class="font-mono">.vpkg</code> plugin updates.
				</p>
			</div>
			<div class="flex flex-wrap items-center gap-2 shrink-0">
				<button
					type="button"
					class="vp-btn vp-btn-primary text-xs"
					disabled={panelStore.pendingSecurityOsUpdatesCount === 0}
					onclick={() => panelStore.applyOsSecurityUpdates(true)}
				>
					<ArrowUpCircle size={14} />
					Apply Security CVEs Only ({panelStore.pendingSecurityOsUpdatesCount})
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary text-xs"
					disabled={panelStore.osUpdates.length === 0}
					onclick={() => panelStore.applyOsSecurityUpdates(false)}
				>
					Upgrade All ({panelStore.osUpdates.length})
				</button>
			</div>
		</div>

		{#if panelStore.isSectionLoading('osUpdates')}
			<div class="vp-card space-y-3 p-5" aria-busy="true">
				{#each [1, 2, 3] as row (row)}
					<div class="flex items-center justify-between gap-4">
						<Skeleton class="h-4 w-48" />
						<Skeleton class="h-5 w-24 rounded-full" />
						<Skeleton class="h-4 w-32" />
					</div>
				{/each}
			</div>
		{:else if panelStore.osUpdates.length === 0}
			<div class="vp-card flex flex-col items-center justify-center p-10 text-center">
				<CheckCircle2 size={28} style="color: var(--ok);" />
				<p class="mt-3 text-sm font-semibold">Operating System is fully patched!</p>
				<p class="mt-1 text-xs" style="color: var(--text-secondary);">
					Zero pending CVE or package advisories for {panelStore.system.os}.
				</p>
			</div>
		{:else}
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Pending OS package updates" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>Package</th>
							<th>Advisory</th>
							<th>Installed → Candidate</th>
							<th>Download</th>
						</tr>
					</thead>
					<tbody>
						{#each panelStore.osUpdates as upd (upd.id)}
							<tr>
								<th scope="row" class="font-mono text-xs font-semibold">{upd.pkg}</th>
								<td>
									{#if upd.isSecurityCve}
										<Badge tone="danger" dot>{upd.cveId ?? 'Security CVE'}</Badge>
									{:else}
										<Badge tone="neutral">Bugfix / Minor</Badge>
									{/if}
								</td>
								<td class="font-mono text-xs">
									<span style="color: var(--text-muted);">{upd.currentVersion}</span>
									<span> → </span>
									<span style="color: var(--ok);">{upd.candidateVersion}</span>
								</td>
								<td class="font-mono text-xs" style="color: var(--text-secondary);">
									{upd.sizeKb} KB
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</section>
	{/if}
</div>

<Modal
	open={viewingService !== null}
	title={viewingService ? t('services.logsTitle', { name: viewingService.name }) : ''}
	subtitle={viewingService?.description}
	size="lg"
	onclose={() => {
		viewingServiceName = null;
		logQuery = '';
	}}
>
	{#if viewingService}
		<div class="space-y-3">
			<div class="relative">
				<Search
					size={13}
					class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2"
					style="color: var(--text-muted);"
				/>
				<input
					type="search"
					aria-label="Filter journalctl logs"
					placeholder="Filter log lines (e.g. error, warn, started)..."
					class="vp-input w-full pl-9 text-xs font-mono"
					bind:value={logQuery}
				/>
			</div>
			<div
				class="rounded-lg border p-4 font-mono text-xs leading-relaxed"
				style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
			>
				{#if filteredServiceLogs.length === 0}
					<div class="text-slate-400">No log lines match your filter.</div>
				{:else}
					{#each filteredServiceLogs as line, idx (idx)}
						<div class="py-0.5">{line}</div>
					{/each}
				{/if}
			</div>
		</div>
	{/if}

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (viewingServiceName = null)}>
			{t('common.close')}
		</button>
	{/snippet}
</Modal>
