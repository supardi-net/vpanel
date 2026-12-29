<script lang="ts">
	import { page } from '$app/state';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import { t, type TranslationKey } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		Clock,
		Cpu,
		FolderOpen,
		LayoutDashboard,
		Plus,
		Puzzle,
		Server,
		Settings,
		Shield,
		Terminal,
		Users,
		X
	} from '@lucide/svelte';

	interface Props {
		desktopOpen?: boolean;
		mobileOpen?: boolean;
		oncloseMobile?: () => void;
	}

	let { desktopOpen = true, mobileOpen = false, oncloseMobile }: Props = $props();

	const coreNav: Array<{
		href: string;
		labelKey: TranslationKey;
		icon: typeof LayoutDashboard;
		badge?: 'plugins' | 'servers';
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
		{ href: '/settings/general', labelKey: 'nav.settings', icon: Settings }
	];

	function isActive(href: string): boolean {
		const pathname = page.url.pathname;
		if (href === '/') return pathname === '/';
		if (href.startsWith('/settings')) return pathname.startsWith('/settings');
		return pathname === href || pathname.startsWith(`${href}/`);
	}

	function handleNavClick() {
		oncloseMobile?.();
	}
</script>

{#snippet sidebarContent(compact: boolean)}
	<div class="flex h-full flex-col">
		<!-- Brand -->
		<div
			class={['flex h-14 items-center border-b', compact ? 'justify-center px-2' : 'justify-between px-4']}
			style="border-color: var(--border-subtle);"
		>
			<a
				href="/"
				onclick={handleNavClick}
				title="vPanel — Rust Micro-Core"
				class="flex items-center gap-2.5"
			>
				<div
					class="flex size-7 shrink-0 items-center justify-center rounded-lg border font-mono text-xs font-bold"
					style="background: var(--text-primary); color: var(--bg-canvas); border-color: var(--border-strong);"
				>
					vP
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
					title="{panelStore.activeServer.name} ({panelStore.system.ipv4}) — {panelStore.servers.length} nodes"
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
								title={compact ? t(item.labelKey) : undefined}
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
									{/if}
								{:else if item.badge === 'plugins' && panelStore.updatesAvailableCount > 0}
									<span
										class="rounded-full px-1.5 py-0.5 font-mono text-[10px] font-semibold"
										style="background: var(--accent); color: #fff;"
									>
										{panelStore.updatesAvailableCount}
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
			<div class={compact ? 'border-t pt-3' : undefined} style="border-color: var(--border-subtle);">
				{#if !compact}
					<div class="mb-1.5 flex items-center justify-between px-2.5">
						<p
							class="text-[11px] font-semibold tracking-wider uppercase"
							style="color: var(--text-muted);"
						>
							{t('nav.activePlugins', { count: panelStore.activePlugins.length })}
						</p>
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

				{#if panelStore.activePlugins.length === 0}
					{#if compact}
						<a
							href="/plugins"
							onclick={handleNavClick}
							title={t('nav.addPluginTooltip')}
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
									title={compact ? plugin.shortName : undefined}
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
				<span
					class="rounded px-1.5 py-1 font-mono text-[10px] font-semibold"
					style="background: var(--bg-surface); color: var(--text-secondary);"
					title="{t('nav.coreBinary')}: {panelStore.system.coreBinaryMb} MB · {t('nav.pluginsInstalled', { count: panelStore.installedPlugins.length })} ({panelStore.totalPluginDiskMb.toFixed(0)} MB)"
				>
					{panelStore.system.coreBinaryMb}M
				</span>
			{:else}
				<div class="flex items-center justify-between">
					<span style="color: var(--text-secondary);">{t('nav.coreBinary')}</span>
					<span class="font-mono font-medium">{panelStore.system.coreBinaryMb} MB</span>
				</div>
				<div class="mt-1 flex items-center justify-between">
					<span style="color: var(--text-secondary);">
						{t('nav.pluginsInstalled', { count: panelStore.installedPlugins.length })}
					</span>
					<span class="font-mono font-medium">{panelStore.totalPluginDiskMb.toFixed(0)} MB</span>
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
					{t('nav.coreFootprintNote', { ram: panelStore.system.coreMemoryMb })}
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
