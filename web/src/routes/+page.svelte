<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import Sparkline from '#lib/components/ui/Sparkline.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		Activity,
		ArrowDownLeft,
		ArrowUpRight,
		Cpu,
		HardDrive,
		MemoryStick,
		Network,
		Plus,
		Puzzle,
		Server,
		ShieldAlert,
		ShieldCheck,
		Terminal
	} from '@lucide/svelte';

	function formatUptime(sec: number): string {
		const days = Math.floor(sec / 86400);
		const hours = Math.floor((sec % 86400) / 3600);
		const mins = Math.floor((sec % 3600) / 60);
		return `${days}d ${hours}h ${mins}m`;
	}

	const cpuHistory = $derived(panelStore.metrics.history.map((h) => h.cpu));
	const ramHistory = $derived(panelStore.metrics.history.map((h) => h.ram));
	const netHistory = $derived(panelStore.metrics.history.map((h) => h.netInMbps + h.netOutMbps));
	const runningServicesCount = $derived(
		panelStore.services.filter((s) => s.status === 'active').length
	);
</script>

<div class="space-y-6">
	<!-- Top Hero Host Bar -->
	<section class="vp-card p-5">
		<div class="flex flex-col justify-between gap-4 md:flex-row md:items-center">
			{#if panelStore.isSectionLoading('summary')}
				<div class="space-y-2.5" aria-busy="true" data-testid="dashboard-summary-skeleton">
					<div class="flex items-center gap-2">
						<Skeleton class="h-5 w-16 rounded-full" />
						<Skeleton class="h-4 w-28" />
						<Skeleton class="h-4 w-24" />
					</div>
					<Skeleton class="h-7 w-56" />
					<Skeleton class="h-3.5 w-80 max-w-full" />
				</div>
			{:else}
				<div class="space-y-1.5">
					<div class="flex flex-wrap items-center gap-2">
						<Badge tone="ok" dot>{t('dashboard.online')}</Badge>
						<span class="font-mono text-xs" style="color: var(--text-secondary);">
							{panelStore.system.ipv4}
						</span>
						<span class="text-xs" style="color: var(--text-muted);">·</span>
						<span class="text-xs" style="color: var(--text-secondary);">
							{panelStore.system.region}
						</span>
					</div>
					<h2 class="text-xl font-semibold tracking-tight">{panelStore.system.hostname}</h2>
					<p class="text-xs" style="color: var(--text-secondary);">
						{panelStore.system.os} · Kernel {panelStore.system.kernel} ({panelStore.system.arch}) ·
						{t('dashboard.uptime')}
						<span class="font-mono">{formatUptime(panelStore.system.uptimeSeconds)}</span>
					</p>
				</div>
			{/if}

			<div class="flex flex-wrap items-center gap-2">
				<a href="/terminal" class="vp-btn vp-btn-secondary">
					<Terminal size={15} />
					{t('dashboard.webTerminal')}
				</a>
				<a href="/plugins" class="vp-btn vp-btn-primary">
					<Puzzle size={15} />
					{t('dashboard.managePlugins')}
				</a>
			</div>
		</div>
	</section>

	<!-- Security Posture & OS Security Patches Strip -->
	<section class="grid grid-cols-1 gap-3 md:grid-cols-2">
		{#if panelStore.isSectionLoading('security')}
			<div class="vp-card flex items-center justify-between gap-4 p-4" aria-busy="true" data-testid="dashboard-security-skeleton">
				<div class="flex items-center gap-3">
					<Skeleton class="size-10 rounded-xl" />
					<div class="space-y-1.5">
						<Skeleton class="h-4 w-44" />
						<Skeleton class="h-3 w-56" />
					</div>
				</div>
				<Skeleton class="h-4 w-12" />
			</div>
		{:else}
		<a
			href="/security"
			class="vp-card flex items-center justify-between gap-4 p-4 transition-colors hover:border-[var(--border-strong)]"
		>
			<div class="flex items-center gap-3">
				<div
					class="flex size-10 shrink-0 items-center justify-center rounded-xl font-mono text-sm font-bold"
					style={panelStore.securityAudit.score >= 85
						? 'background: var(--ok-soft); color: var(--ok);'
						: 'background: var(--warn-soft); color: var(--warn);'}
				>
					{panelStore.securityAudit.grade}
				</div>
				<div>
					<div class="flex items-center gap-2">
						<span class="text-xs font-semibold">Security Posture Score</span>
						<span class="font-mono text-xs font-semibold">
							{panelStore.securityAudit.score}/100
						</span>
					</div>
					<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
						{panelStore.securityAudit.failedCount === 0
							? 'All CIS & OWASP baseline checks passed'
							: `${panelStore.securityAudit.failedCount} check(s) need attention (${panelStore.securityAudit.criticalCount} critical)`}
					</p>
				</div>
			</div>
			<span class="text-xs font-medium shrink-0" style="color: var(--accent);">Audit →</span>
		</a>
		{/if}

		{#if panelStore.isSectionLoading('osUpdates')}
			<div class="vp-card flex items-center justify-between gap-4 p-4" aria-busy="true" data-testid="dashboard-os-updates-skeleton">
				<div class="flex items-center gap-3">
					<Skeleton class="size-10 rounded-xl" />
					<div class="space-y-1.5">
						<Skeleton class="h-4 w-48" />
						<Skeleton class="h-3 w-56" />
					</div>
				</div>
				<Skeleton class="h-4 w-14" />
			</div>
		{:else}
		<a
			href="/services"
			class="vp-card flex items-center justify-between gap-4 p-4 transition-colors hover:border-[var(--border-strong)]"
		>
			<div class="flex items-center gap-3">
				<div
					class="flex size-10 shrink-0 items-center justify-center rounded-xl"
					style={panelStore.pendingSecurityOsUpdatesCount > 0
						? 'background: var(--warn-soft); color: var(--warn);'
						: 'background: var(--ok-soft); color: var(--ok);'}
				>
					{#if panelStore.pendingSecurityOsUpdatesCount > 0}
						<ShieldAlert size={18} />
					{:else}
						<ShieldCheck size={18} />
					{/if}
				</div>
				<div>
					<div class="flex items-center gap-2">
						<span class="text-xs font-semibold">OS Security Patches (apt/dnf)</span>
						<Badge tone={panelStore.pendingSecurityOsUpdatesCount > 0 ? 'warn' : 'ok'}>
							{panelStore.pendingSecurityOsUpdatesCount > 0
								? `${panelStore.pendingSecurityOsUpdatesCount} CVE`
								: 'Up to date'}
						</Badge>
					</div>
					<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
						{panelStore.osUpdates.length > 0
							? `${panelStore.osUpdates.length} OS package update(s) ready (isolated from .vpkg plugins)`
							: 'Kernel, OpenSSL, and OpenSSH are fully patched'}
					</p>
				</div>
			</div>
			<span class="text-xs font-medium shrink-0" style="color: var(--accent);">Manage →</span>
		</a>
		{/if}
	</section>

	<!-- Live System Metrics -->
	<section aria-label="System Monitor" class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
		<!-- CPU -->
		<article class="vp-card flex flex-col justify-between p-4">
			<div class="flex items-start justify-between">
				<div>
					<p class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.cpuUsage')}
					</p>
					<p class="mt-1 font-mono text-2xl font-semibold tracking-tight">
						{panelStore.metrics.cpuPercent}%
					</p>
				</div>
				<div
					class="flex size-8 items-center justify-center rounded-lg"
					style="background: var(--accent-soft); color: var(--accent);"
				>
					<Cpu size={16} />
				</div>
			</div>
			<div class="my-3">
				<Sparkline values={cpuHistory} max={100} color="var(--accent)" label={t('dashboard.cpuUsage')} />
			</div>
			<div class="flex items-center justify-between text-xs" style="color: var(--text-muted);">
				<span>{panelStore.system.cpuCores} vCPU</span>
				<span class="font-mono">
					Load {panelStore.metrics.loadAvg.join(' / ')}
				</span>
			</div>
		</article>

		<!-- RAM -->
		<article class="vp-card flex flex-col justify-between p-4">
			<div class="flex items-start justify-between">
				<div>
					<p class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.memory')}
					</p>
					<p class="mt-1 font-mono text-2xl font-semibold tracking-tight">
						{panelStore.metrics.ramPercent}%
					</p>
				</div>
				<div
					class="flex size-8 items-center justify-center rounded-lg"
					style="background: var(--ok-soft); color: var(--ok);"
				>
					<MemoryStick size={16} />
				</div>
			</div>
			<div class="my-3">
				<Sparkline values={ramHistory} max={100} color="var(--ok)" label={t('dashboard.memory')} />
			</div>
			<div class="flex items-center justify-between text-xs" style="color: var(--text-muted);">
				<span class="font-mono">
					{panelStore.metrics.ramUsedGb} / {panelStore.system.totalMemoryGb} GB
				</span>
				<span>Core {panelStore.system.coreMemoryMb} MB</span>
			</div>
		</article>

		<!-- Disk -->
		<article class="vp-card flex flex-col justify-between p-4">
			<div class="flex items-start justify-between">
				<div>
					<p class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.storage')}
					</p>
					<p class="mt-1 font-mono text-2xl font-semibold tracking-tight">
						{panelStore.metrics.diskPercent}%
					</p>
				</div>
				<div
					class="flex size-8 items-center justify-center rounded-lg"
					style="background: var(--warn-soft); color: var(--warn);"
				>
					<HardDrive size={16} />
				</div>
			</div>
			<div class="my-5 space-y-2">
				<div
					class="h-2.5 w-full overflow-hidden rounded-full"
					style="background: var(--bg-surface-subtle);"
				>
					<div
						class="h-full rounded-full transition-all duration-300"
						style="width: {panelStore.metrics.diskPercent}%; background: var(--warn);"
					></div>
				</div>
				<div
					class="flex items-center justify-between text-[11px]"
					style="color: var(--text-muted);"
				>
					<span>{t('dashboard.diskCore', { mb: panelStore.system.coreBinaryMb })}</span>
					<span>{t('dashboard.diskPlugins', { mb: panelStore.totalPluginDiskMb.toFixed(0) })}</span>
				</div>
			</div>
			<div class="flex items-center justify-between text-xs" style="color: var(--text-muted);">
				<span class="font-mono">
					{panelStore.metrics.diskUsedGb} / {panelStore.system.totalDiskGb} GB
				</span>
				<span>ext4 · /</span>
			</div>
		</article>

		<!-- Network -->
		<article class="vp-card flex flex-col justify-between p-4">
			<div class="flex items-start justify-between">
				<div>
					<p class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.networkIo')}
					</p>
					<p class="mt-1 font-mono text-2xl font-semibold tracking-tight">
						{(panelStore.metrics.netInMbps + panelStore.metrics.netOutMbps).toFixed(1)}
						<span class="text-xs font-normal" style="color: var(--text-muted);">Mbps</span>
					</p>
				</div>
				<div
					class="flex size-8 items-center justify-center rounded-lg"
					style="background: var(--info-soft); color: var(--info);"
				>
					<Network size={16} />
				</div>
			</div>
			<div class="my-3">
				<Sparkline values={netHistory} max={120} color="var(--info)" label={t('dashboard.networkIo')} />
			</div>
			<div
				class="flex items-center justify-between font-mono text-xs"
				style="color: var(--text-muted);"
			>
				<span class="inline-flex items-center gap-1">
					<ArrowDownLeft size={12} style="color: var(--ok);" />
					{panelStore.metrics.netInMbps} Mbps
				</span>
				<span class="inline-flex items-center gap-1">
					<ArrowUpRight size={12} style="color: var(--info);" />
					{panelStore.metrics.netOutMbps} Mbps
				</span>
			</div>
		</article>
	</section>

	<!-- Dynamic Plugin Widgets Slot -->
	<section class="space-y-3">
		<div class="flex items-center justify-between">
			<div>
				<h3 class="text-sm font-semibold tracking-tight">{t('dashboard.activePluginWidgets')}</h3>
				<p class="text-xs" style="color: var(--text-secondary);">
					{t('dashboard.activePluginWidgetsDesc')}
				</p>
			</div>
			<a href="/plugins" class="text-xs font-medium hover:underline" style="color: var(--accent);">
				{t('dashboard.openMarketplace')}
			</a>
		</div>

		<p class="sr-only-live" aria-live="polite" aria-atomic="true">
			{panelStore.isLoadingPlugins ? 'Loading active plugin widgets…' : ''}
		</p>
		{#if panelStore.isLoadingPlugins}
			<div
				class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3"
				aria-busy="true"
				aria-hidden="true"
				inert
				data-testid="dashboard-active-plugins-skeleton"
			>
				{#each [1, 2, 3] as item (item)}
					<div class="vp-card flex min-h-[138px] flex-col justify-between p-4">
						<div class="flex items-start justify-between gap-2">
							<div class="flex items-center gap-2.5">
								<Skeleton class="size-9 rounded-lg" />
								<div class="space-y-1.5">
									<Skeleton class="h-4 w-28" />
									<Skeleton class="h-3 w-20" />
								</div>
							</div>
							<Skeleton class="h-5 w-14 rounded-full" />
						</div>
						<div
							class="mt-4 grid grid-cols-2 gap-3 border-t pt-3"
							style="border-color: var(--border-subtle);"
						>
							<div class="space-y-1.5">
								<Skeleton class="h-5 w-14" />
								<Skeleton class="h-3 w-20" />
							</div>
							<div class="space-y-1.5">
								<Skeleton class="h-5 w-16" />
								<Skeleton class="h-3 w-20" />
							</div>
						</div>
					</div>
				{/each}
			</div>
		{:else}
		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
			{#each panelStore.activePlugins as plugin (plugin.id)}
				<a
					href="/plugins/{plugin.id}"
					class="vp-card group flex flex-col justify-between p-4 transition-colors"
					style="border-color: var(--border-subtle);"
				>
					<div class="flex items-start justify-between gap-2">
						<div class="flex items-center gap-2.5">
							<div
								class="flex size-9 items-center justify-center rounded-lg border"
								style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--accent);"
							>
								<PluginIcon icon={plugin.icon} size={17} />
							</div>
							<div>
								<p class="text-sm font-semibold group-hover:underline">{plugin.widget.title}</p>
								<p class="font-mono text-[11px]" style="color: var(--text-muted);">
									v{plugin.version} · ~{plugin.memoryFootprintMb} MB RAM
								</p>
							</div>
						</div>
						<Badge tone={plugin.widget.status === 'healthy' ? 'ok' : 'warn'} dot>
							{plugin.widget.status === 'healthy' ? t('common.active') : t('dashboard.idle')}
						</Badge>
					</div>

					<div
						class="mt-4 grid grid-cols-2 gap-3 border-t pt-3"
						style="border-color: var(--border-subtle);"
					>
						{#if panelStore.pluginLoading[plugin.id]}
							<div class="space-y-1.5" aria-busy="true">
								<Skeleton class="h-5 w-14" />
								<Skeleton class="h-3 w-20" />
							</div>
							<div class="space-y-1.5" aria-busy="true">
								<Skeleton class="h-5 w-16" />
								<Skeleton class="h-3 w-20" />
							</div>
						{:else}
							<div>
								<p class="font-mono text-base font-semibold">{plugin.widget.primaryValue}</p>
								<p class="text-[11px]" style="color: var(--text-secondary);">
									{plugin.widget.primaryLabel}
								</p>
							</div>
							<div>
								<p class="font-mono text-base font-semibold">{plugin.widget.secondaryValue}</p>
								<p class="text-[11px]" style="color: var(--text-secondary);">
									{plugin.widget.secondaryLabel}
								</p>
							</div>
						{/if}
					</div>
				</a>
			{/each}

			<!-- CTA Slot to download more plugins -->
			<a
				href="/plugins"
				class="flex min-h-[138px] flex-col items-center justify-center gap-2 rounded-xl border border-dashed p-5 text-center transition-colors"
				style="border-color: var(--border-strong); background: var(--bg-surface-subtle);"
			>
				<div
					class="flex size-9 items-center justify-center rounded-full"
					style="background: var(--accent-soft); color: var(--accent);"
				>
					<Plus size={18} />
				</div>
				<div>
					<p class="text-sm font-medium">{t('dashboard.addFeatureViaPlugin')}</p>
					<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
						{t('dashboard.addFeatureViaPluginDesc')}
					</p>
				</div>
			</a>
		</div>
		{/if}
	</section>

	<!-- Bottom 2-column Grid: Core Footprint & Activity Feed -->
	<section class="grid grid-cols-1 gap-4 lg:grid-cols-5">
		<div class="vp-card p-5 lg:col-span-2">
			<div class="flex items-center justify-between">
				<h3 class="text-sm font-semibold">{t('dashboard.footprintTitle')}</h3>
				<Server size={15} style="color: var(--text-muted);" />
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				{t('dashboard.footprintDesc')}
			</p>

			<dl class="mt-4 space-y-3 text-sm">
				<div
					class="flex items-center justify-between rounded-lg px-3 py-2.5"
					style="background: var(--bg-surface-subtle);"
				>
					<dt class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.coreFootprintLabel')}
					</dt>
					<dd class="font-mono text-xs font-semibold">
						{panelStore.system.coreBinaryMb} MB · {panelStore.system.coreMemoryMb} MB RAM
					</dd>
				</div>

				<div
					class="flex items-center justify-between rounded-lg px-3 py-2.5"
					style="background: var(--bg-surface-subtle);"
				>
					<dt class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.installedPluginsLabel', {
							installed: panelStore.installedPlugins.length,
							total: panelStore.plugins.length
						})}
					</dt>
					<dd class="font-mono text-xs font-semibold">
						{panelStore.totalPluginDiskMb.toFixed(0)} MB disk · {panelStore.totalPluginMemoryMb} MB RAM
					</dd>
				</div>

				<div
					class="flex items-center justify-between rounded-lg px-3 py-2.5"
					style="background: var(--bg-surface-subtle);"
				>
					<dt class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.activeServicesLabel')}
					</dt>
					<dd class="font-mono text-xs font-semibold">
						{#if panelStore.isSectionLoading('services')}
							<Skeleton class="h-3.5 w-24" />
						{:else}
							{t('dashboard.units', {
								active: runningServicesCount,
								total: panelStore.services.length
							})}
						{/if}
					</dd>
				</div>

				<div
					class="flex items-center justify-between rounded-lg px-3 py-2.5"
					style="background: var(--bg-surface-subtle);"
				>
					<dt class="text-xs font-medium" style="color: var(--text-secondary);">
						{t('dashboard.activeFirewallLabel')}
					</dt>
					<dd class="font-mono text-xs font-semibold">
						{#if panelStore.isSectionLoading('firewall')}
							<Skeleton class="h-3.5 w-24" />
						{:else}
							{t('dashboard.rules', {
								count: panelStore.firewallRules.filter((r) => r.enabled).length,
								state: panelStore.settings.firewallEnabled ? t('common.active') : t('common.disabled')
							})}
						{/if}
					</dd>
				</div>
			</dl>
		</div>

		<div class="vp-card p-5 lg:col-span-3">
			<div class="flex items-center justify-between">
				<h3 class="text-sm font-semibold">{t('dashboard.recentActivity')}</h3>
				<Activity size={15} style="color: var(--text-muted);" />
			</div>

			{#if panelStore.isSectionLoading('audit')}
				<div class="mt-4 space-y-3.5" aria-busy="true" data-testid="dashboard-audit-skeleton">
					{#each [1, 2, 3, 4] as item (item)}
						<div class="flex items-start justify-between gap-3">
							<div class="flex-1 space-y-1.5">
								<Skeleton class="h-4 w-3/4" />
								<Skeleton class="h-3 w-1/3" />
							</div>
							<Skeleton class="h-3.5 w-12" />
						</div>
					{/each}
				</div>
			{:else}
			<ul class="mt-4 divide-y" style="border-color: var(--border-subtle);">
				{#each panelStore.activities.slice(0, 6) as event (event.id)}
					<li class="flex items-start justify-between gap-3 py-2.5 first:pt-0 last:pb-0">
						<div class="flex min-w-0 items-start gap-2.5">
							<span
								class="mt-1.5 size-2 shrink-0 rounded-full"
								style="background: {event.tone === 'ok'
									? 'var(--ok)'
									: event.tone === 'warn'
										? 'var(--warn)'
										: event.tone === 'danger'
											? 'var(--danger)'
											: 'var(--info)'};"
							></span>
							<div class="min-w-0">
								<p class="text-sm leading-snug">{event.message}</p>
								<p class="mt-0.5 font-mono text-[11px]" style="color: var(--text-muted);">
									{event.actor} · {event.category}
								</p>
							</div>
						</div>
						<span class="shrink-0 font-mono text-xs" style="color: var(--text-muted);">
							{event.timestamp}
						</span>
					</li>
				{/each}
			</ul>
			{/if}
		</div>
	</section>
</div>
