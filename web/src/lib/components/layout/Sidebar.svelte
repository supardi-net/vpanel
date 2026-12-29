<script lang="ts">
	import { page } from '$app/state';
	import BrandLogo from '#lib/components/ui/BrandLogo.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t, type TranslationKey } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		Clock,
		Cpu,
		FolderOpen,
		LayoutDashboard,
		Plus,
		Puzzle,
		ScrollText,
		Server,
		Settings,
		Shield,
		ShieldCheck,
		Terminal,
		Users,
		X
	} from '@lucide/svelte';

	interface Props {
		desktopOpen?: boolean;
		mobileOpen?: boolean;
		oncloseMobile?: () => void;
	}

	interface TooltipState {
		label: string;
		sub?: string;
		top: number;
		left: number;
	}

	let { desktopOpen = true, mobileOpen = false, oncloseMobile }: Props = $props();
	let tooltip = $state<TooltipState | null>(null);

	const coreNav: Array<{
		href: string;
		labelKey: TranslationKey;
		icon: typeof LayoutDashboard;
		badge?: 'plugins' | 'servers' | 'security';
	}> = [
		{ href: '/', labelKey: 'nav.overview', icon: LayoutDashboard },
		{ href: '/servers', labelKey: 'nav.servers', icon: Server, badge: 'servers' },
		{ href: '/plugins', labelKey: 'nav.pluginStore', icon: Puzzle, badge: 'plugins' },
		{ href: '/terminal', labelKey: 'nav.terminal', icon: Terminal },
		{ href: '/services', labelKey: 'nav.services', icon: Cpu },
		{ href: '/files', labelKey: 'nav.files', icon: FolderOpen },
		{ href: '/cron', labelKey: 'nav.cron', icon: Clock },
		{ href: '/users', labelKey: 'nav.users', icon: Users },
		{ href: '/firewall', labelKey: 'nav.firewall', icon: Shield },
		{ href: '/security', labelKey: 'nav.security', icon: ShieldCheck, badge: 'security' },
		{ href: '/audit', labelKey: 'nav.audit', icon: ScrollText },
		{ href: '/settings/general', labelKey: 'nav.settings', icon: Settings }
	];

	function isActive(href: string): boolean {
		const pathname = page.url.pathname;
		if (href === '/') return pathname === '/';
		if (href.startsWith('/settings')) return pathname.startsWith('/settings');
		return pathname === href || pathname.startsWith(`${href}/`);
	}

	function handleNavClick() {
		tooltip = null;
		oncloseMobile?.();
	}

	function showTip(el: HTMLElement, label: string, sub?: string) {
		const r = el.getBoundingClientRect();
		tooltip = {
			label,
			sub,
			top: r.top + r.height / 2,
			left: r.right + 10
		};
	}

	function hideTip() {
		tooltip = null;
	}

	function tipSubFor(badge?: 'plugins' | 'servers' | 'security'): string | undefined {
		if (badge === 'servers') return `${panelStore.servers.length} nodes`;
		if (badge === 'plugins' && panelStore.updatesAvailableCount > 0) {
			return t('topbar.updatesCount', { count: panelStore.updatesAvailableCount });
		}
		if (badge === 'security') {
			return `${panelStore.securityAudit.score}/100 · ${panelStore.securityAudit.failedCount} issues`;
		}
		return undefined;
	}

	$effect(() => {
		if (desktopOpen) tooltip = null;
	});
</script>

{#snippet sidebarContent(compact: boolean)}
	<div class="flex h-full flex-col">
		<!-- Brand -->
		<div
			class={[
				'flex h-14 items-center border-b',
				compact ? 'justify-center px-2' : 'justify-between px-4'
			]}
			style="border-color: var(--border-subtle);"
		>
			<a
				href="/"
				onclick={handleNavClick}
				onmouseenter={(e) => compact && showTip(e.currentTarget, 'vPanel', 'Rust Micro-Core v0.1')}
				onmouseleave={hideTip}
				onfocus={(e) => compact && showTip(e.currentTarget, 'vPanel', 'Rust Micro-Core v0.1')}
				onblur={hideTip}
				aria-label="vPanel"
				class="flex items-center gap-2.5"
			>
				<div
					class="flex size-7 shrink-0 items-center justify-center rounded-lg border"
					style="background: #0B1324; color: #FFFFFF; border-color: var(--border-strong);"
				>
					<BrandLogo size={20} />
				</div>
				{#if !compact}
					<div class="leading-none">
						<div class="flex items-center gap-1.5">
							<span class="text-sm font-semibold tracking-tight">vPanel</span>
							<span
								class="rounded px-1.5 py-0.5 font-mono text-[10px] font-medium"
								style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
							>
								v0.1
							</span>
						</div>
						<span class="text-[11px]" style="color: var(--text-muted);">Rust Micro-Core</span>
					</div>
				{/if}
			</a>

			{#if mobileOpen && !compact}
				<button
					type="button"
					class="vp-btn vp-btn-ghost p-1.5 lg:hidden"
					aria-label={t('nav.closeMenu')}
					onclick={oncloseMobile}
				>
					<X size={16} />
				</button>
			{/if}
		</div>

		<!-- Multi-Server Switcher -->
		<div
			class={['border-b', compact ? 'flex justify-center px-2 py-2.5' : 'px-3 py-2.5']}
			style="border-color: var(--border-subtle);"
		>
			{#if compact}
				<a
					href="/servers"
					onclick={handleNavClick}
					onmouseenter={(e) =>
						showTip(
							e.currentTarget,
							panelStore.activeServer.name,
							`${panelStore.system.ipv4} · ${panelStore.servers.length} nodes`
						)}
					onmouseleave={hideTip}
					onfocus={(e) =>
						showTip(
							e.currentTarget,
							panelStore.activeServer.name,
							`${panelStore.system.ipv4} · ${panelStore.servers.length} nodes`
						)}
					onblur={hideTip}
					aria-label="{t('servers.switchLabel')}: {panelStore.activeServer.name}"
					class="relative flex size-9 items-center justify-center rounded-lg border transition-colors"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-primary);"
				>
					<Server size={16} />
					<span
						class="absolute -top-0.5 -right-0.5 size-2 rounded-full"
						style="background: var(--ok);"
					></span>
				</a>
			{:else}
				<label class="block space-y-1">
					<span
						class="flex items-center justify-between px-1 text-[10px] font-semibold tracking-wider uppercase"
						style="color: var(--text-muted);"
					>
						<span>{t('servers.switchLabel')}</span>
						<a
							href="/servers"
							onclick={handleNavClick}
							class="hover:underline"
							style="color: var(--accent);"
						>
							{panelStore.servers.length} nodes
						</a>
					</span>
					<select
						aria-label={t('servers.switchLabel')}
						value={panelStore.activeServerId}
						onfocus={() => void panelStore.ensureSection('fleet')}
						onpointerdown={() => void panelStore.ensureSection('fleet')}
						onchange={(e) => panelStore.selectServer((e.currentTarget as HTMLSelectElement).value)}
						class="vp-input w-full py-1.5 font-mono text-xs"
					>
						{#each panelStore.servers as srv (srv.id)}
							<option value={srv.id}>
								{srv.name} ({srv.system.ipv4})
							</option>
						{/each}
					</select>
				</label>
			{/if}
		</div>

		<!-- Nav Groups -->
		<nav
			aria-label={t('nav.mainNavAria')}
			onscroll={hideTip}
			class={['flex-1 overflow-y-auto py-4', compact ? 'space-y-4 px-2' : 'space-y-6 px-3']}
		>
			<div>
				{#if !compact}
					<p
						class="mb-1.5 px-2.5 text-[11px] font-semibold tracking-wider uppercase"
						style="color: var(--text-muted);"
					>
						{t('nav.coreSystem')}
					</p>
				{/if}
				<ul class="space-y-0.5">
					{#each coreNav as item (item.href)}
						<li>
							<a
								href={item.href}
								onclick={handleNavClick}
								onmouseenter={(e) =>
									compact && showTip(e.currentTarget, t(item.labelKey), tipSubFor(item.badge))}
								onmouseleave={hideTip}
								onfocus={(e) =>
									compact && showTip(e.currentTarget, t(item.labelKey), tipSubFor(item.badge))}
								onblur={hideTip}
								aria-label={compact ? t(item.labelKey) : undefined}
								aria-current={isActive(item.href) ? 'page' : undefined}
								class={[
									'relative flex items-center rounded-lg text-[13px] font-medium transition-colors',
									compact ? 'justify-center p-2.5' : 'justify-between gap-2.5 px-2.5 py-2'
								]}
								style={isActive(item.href)
									? 'background: var(--accent-soft); color: var(--accent);'
									: 'color: var(--text-secondary);'}
							>
								<span class="flex items-center gap-2.5">
									<item.icon size={16} />
									{#if !compact}
										<span>{t(item.labelKey)}</span>
									{/if}
								</span>

								{#if compact}
									{#if item.badge === 'plugins' && panelStore.updatesAvailableCount > 0}
										<span
											class="absolute top-1.5 right-1.5 size-1.5 rounded-full"
											style="background: var(--accent);"
										></span>
									{:else if item.badge === 'security' && panelStore.securityAudit.failedCount > 0}
										<span
											class="absolute top-1.5 right-1.5 size-1.5 rounded-full"
											style="background: {panelStore.securityAudit.criticalCount > 0 ? 'var(--danger)' : 'var(--warn)'};"
										></span>
									{/if}
								{:else if item.badge === 'plugins' && panelStore.updatesAvailableCount > 0}
									<span
										class="rounded-full px-1.5 py-0.5 font-mono text-[10px] font-semibold"
										style="background: var(--accent); color: #fff;"
									>
										{panelStore.updatesAvailableCount}
									</span>
								{:else if item.badge === 'security' && panelStore.securityAudit.failedCount > 0}
									<span
										class="rounded-full px-1.5 py-0.5 font-mono text-[10px] font-semibold"
										style={panelStore.securityAudit.criticalCount > 0
											? 'background: var(--danger-soft); color: var(--danger);'
											: 'background: var(--warn-soft); color: var(--warn);'}
									>
										{panelStore.securityAudit.failedCount}
									</span>
								{:else if item.badge === 'servers'}
									<span
										class="rounded-full px-1.5 py-0.5 font-mono text-[10px] font-medium"
										style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
									>
										{panelStore.servers.length}
									</span>
								{/if}
							</a>
						</li>
					{/each}
				</ul>
			</div>

			<!-- Dynamic Installed Plugins Group (per active server) -->
			<div
				class={compact ? 'border-t pt-3' : undefined}
				style="border-color: var(--border-subtle);"
			>
				<p class="sr-only-live" aria-live="polite" aria-atomic="true" data-testid="sidebar-plugins-status">
					{panelStore.isLoadingPlugins ? 'Loading active plugins…' : ''}
				</p>
				{#if !compact}
					<div class="mb-1.5 flex items-center justify-between px-2.5">
						{#if panelStore.isLoadingPlugins}
							<Skeleton class="h-3.5 w-28" />
						{:else}
							<p
								class="text-[11px] font-semibold tracking-wider uppercase"
								style="color: var(--text-muted);"
							>
								{t('nav.activePlugins', { count: panelStore.activePlugins.length })}
							</p>
						{/if}
						<a
							href="/plugins"
							onclick={handleNavClick}
							class="rounded p-0.5 transition-colors hover:opacity-80"
							style="color: var(--text-muted);"
							title={t('nav.addPluginTooltip')}
							aria-label={t('nav.addPluginTooltip')}
						>
							<Plus size={14} />
						</a>
					</div>
				{/if}

				{#if panelStore.isLoadingPlugins}
					<ul
						class="space-y-1"
						aria-busy="true"
						aria-hidden="true"
						inert
						data-testid="sidebar-active-plugins-skeleton"
					>
						{#each ['w-24', 'w-28', 'w-20', 'w-24'] as barWidth, idx (idx)}
							<li>
								{#if compact}
									<div class="flex items-center justify-center p-2">
										<Skeleton class="size-5 rounded-md" />
									</div>
								{:else}
									<div class="flex items-center justify-between gap-2 px-2.5 py-2">
										<span class="flex items-center gap-2.5">
											<Skeleton class="size-4 shrink-0 rounded" />
											<Skeleton class="h-3.5 {barWidth}" />
										</span>
										<Skeleton class="size-1.5 shrink-0 rounded-full" />
									</div>
								{/if}
							</li>
						{/each}
					</ul>
				{:else if panelStore.activePlugins.length === 0}
					{#if compact}
						<a
							href="/plugins"
							onclick={handleNavClick}
							onmouseenter={(e) => showTip(e.currentTarget, t('nav.addPluginTooltip'))}
							onmouseleave={hideTip}
							onfocus={(e) => showTip(e.currentTarget, t('nav.addPluginTooltip'))}
							onblur={hideTip}
							aria-label={t('nav.addPluginTooltip')}
							class="flex items-center justify-center rounded-lg border border-dashed p-2.5"
							style="border-color: var(--border-subtle); color: var(--text-muted);"
						>
							<Plus size={15} />
						</a>
					{:else}
						<div
							class="rounded-lg border border-dashed px-3 py-3 text-xs"
							style="border-color: var(--border-subtle); color: var(--text-muted);"
						>
							{t('nav.noActivePlugins')}
							<a
								href="/plugins"
								onclick={handleNavClick}
								class="font-medium underline"
								style="color: var(--accent);"
							>
								{t('nav.pluginStore')}
							</a>.
						</div>
					{/if}
				{:else}
					<ul class="space-y-0.5">
						{#each panelStore.activePlugins as plugin (plugin.id)}
							<li>
								<a
									href="/plugins/{plugin.id}"
									onclick={handleNavClick}
									onmouseenter={(e) =>
										compact && showTip(e.currentTarget, plugin.shortName, `v${plugin.version}`)}
									onmouseleave={hideTip}
									onfocus={(e) =>
										compact && showTip(e.currentTarget, plugin.shortName, `v${plugin.version}`)}
									onblur={hideTip}
									aria-label={compact ? plugin.shortName : undefined}
									aria-current={isActive(`/plugins/${plugin.id}`) ? 'page' : undefined}
									class={[
										'relative flex items-center rounded-lg text-[13px] font-medium transition-colors',
										compact ? 'justify-center p-2.5' : 'justify-between gap-2 px-2.5 py-2'
									]}
									style={isActive(`/plugins/${plugin.id}`)
										? 'background: var(--accent-soft); color: var(--accent);'
										: 'color: var(--text-secondary);'}
								>
									<span class="flex min-w-0 items-center gap-2.5">
										<PluginIcon icon={plugin.icon} size={15} class="shrink-0" />
										{#if !compact}
											<span class="truncate">{plugin.shortName}</span>
										{/if}
									</span>
									{#if compact}
										<span
											class="absolute top-1.5 right-1.5 size-1.5 rounded-full"
											style="background: var(--ok);"
										></span>
									{:else}
										<span
											class="size-1.5 shrink-0 rounded-full"
											style="background: var(--ok);"
											title={t('common.active')}
										></span>
									{/if}
								</a>
							</li>
						{/each}
					</ul>
				{/if}
			</div>
		</nav>

		<!-- Footprint Summary Footer -->
		<div
			class={['border-t text-xs', compact ? 'flex justify-center p-2.5' : 'p-3']}
			style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
		>
			{#if compact}
				<button
					type="button"
					class="rounded px-1.5 py-1 font-mono text-[10px] font-semibold"
					style="background: var(--bg-surface); color: var(--text-secondary);"
					aria-label="{t('nav.coreBinary')}: {panelStore.system.coreBinaryMb} MB"
					onmouseenter={(e) =>
						showTip(
							e.currentTarget,
							`${t('nav.coreBinary')}: ${panelStore.system.coreBinaryMb} MB`,
							`${t('nav.pluginsInstalled', { count: panelStore.installedPlugins.length })} · ${panelStore.totalPluginDiskMb.toFixed(0)} MB`
						)}
					onmouseleave={hideTip}
					onfocus={(e) =>
						showTip(
							e.currentTarget,
							`${t('nav.coreBinary')}: ${panelStore.system.coreBinaryMb} MB`,
							`${t('nav.pluginsInstalled', { count: panelStore.installedPlugins.length })} · ${panelStore.totalPluginDiskMb.toFixed(0)} MB`
						)}
					onblur={hideTip}
				>
					{panelStore.system.coreBinaryMb}M
				</button>
			{:else}
				<div class="flex items-center justify-between">
					<span style="color: var(--text-secondary);">{t('nav.coreBinary')}</span>
					{#if panelStore.isLoadingPlugins}
						<Skeleton class="h-3.5 w-12" />
					{:else}
						<span class="font-mono font-medium">{panelStore.system.coreBinaryMb} MB</span>
					{/if}
				</div>
				<div class="mt-1 flex items-center justify-between">
					{#if panelStore.isLoadingPlugins}
						<Skeleton class="h-3.5 w-24" />
						<Skeleton class="h-3.5 w-10" />
					{:else}
						<span style="color: var(--text-secondary);">
							{t('nav.pluginsInstalled', { count: panelStore.installedPlugins.length })}
						</span>
						<span class="font-mono font-medium">{panelStore.totalPluginDiskMb.toFixed(0)} MB</span>
					{/if}
				</div>
				<div
					class="mt-2 h-1.5 w-full overflow-hidden rounded-full"
					style="background: var(--border-subtle);"
				>
					<div
						class="h-full rounded-full transition-all duration-300"
						style="width: {Math.min(100, Math.max(8, (panelStore.system.coreBinaryMb / (panelStore.system.coreBinaryMb + panelStore.totalPluginDiskMb)) * 100))}%; background: var(--accent);"
					></div>
				</div>
				<p class="mt-1.5 text-[11px]" style="color: var(--text-muted);">
					{panelStore.backendMode === 'live'
						? t('nav.coreFootprintLive', { ram: panelStore.system.coreMemoryMb })
						: t('nav.coreFootprintNote', { ram: panelStore.system.coreMemoryMb })}
				</p>
			{/if}
		</div>
	</div>
{/snippet}

<!-- Desktop Sidebar (Full w-64 <-> Mini Icon-Rail w-16) -->
<aside
	class={[
		'hidden shrink-0 border-r transition-[width] duration-200 ease-out lg:block',
		desktopOpen ? 'w-64' : 'w-16'
	]}
	style="background: var(--bg-surface); border-color: var(--border-subtle);"
>
	<div class="sticky top-0 h-dvh">
		{@render sidebarContent(!desktopOpen)}
	</div>
</aside>

<!-- Floating Tooltip for Mini Sidebar (fixed positioning prevents scroll clipping) -->
{#if tooltip && !desktopOpen}
	<div
		role="tooltip"
		class="pointer-events-none fixed z-50 -translate-y-1/2 rounded-lg border px-2.5 py-1.5 text-xs whitespace-nowrap"
		style="top: {tooltip.top}px; left: {tooltip.left}px; background: var(--bg-elevated); border-color: var(--border-strong); color: var(--text-primary); box-shadow: var(--shadow-md);"
	>
		<span
			class="absolute top-1/2 -left-1 size-2 -translate-y-1/2 rotate-45 border-b border-l"
			style="background: var(--bg-elevated); border-color: var(--border-strong);"
			aria-hidden="true"
		></span>
		<div class="font-medium leading-tight">{tooltip.label}</div>
		{#if tooltip.sub}
			<div class="mt-0.5 font-mono text-[10px]" style="color: var(--text-secondary);">
				{tooltip.sub}
			</div>
		{/if}
	</div>
{/if}

<!-- Mobile Drawer (Always full width) -->
{#if mobileOpen}
	<div class="fixed inset-0 z-40 lg:hidden">
		<button
			type="button"
			class="fixed inset-0 bg-black/50 backdrop-blur-xs"
			aria-label={t('nav.closeMenu')}
			onclick={oncloseMobile}
		></button>
		<aside
			class="fixed inset-y-0 left-0 z-50 w-72 max-w-[85vw] border-r shadow-xl"
			style="background: var(--bg-surface); border-color: var(--border-subtle);"
		>
			{@render sidebarContent(false)}
		</aside>
	</div>
{/if}
