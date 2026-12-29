<script lang="ts">
	import { page } from '$app/state';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		Clock,
		Cpu,
		FolderOpen,
		LayoutDashboard,
		Plus,
		Puzzle,
		Settings,
		Shield,
		Terminal,
		Users,
		X
	} from '@lucide/svelte';

	interface Props {
		mobileOpen?: boolean;
		oncloseMobile?: () => void;
	}

	let { mobileOpen = false, oncloseMobile }: Props = $props();

	const coreNav = [
		{ href: '/', label: 'Overview', icon: LayoutDashboard },
		{ href: '/plugins', label: 'Plugin Store', icon: Puzzle, badge: 'plugins' as const },
		{ href: '/terminal', label: 'Terminal', icon: Terminal },
		{ href: '/services', label: 'Services', icon: Cpu },
		{ href: '/files', label: 'File Manager', icon: FolderOpen },
		{ href: '/cron', label: 'Cron Jobs', icon: Clock },
		{ href: '/users', label: 'Users & SSH', icon: Users },
		{ href: '/firewall', label: 'Firewall', icon: Shield },
		{ href: '/settings', label: 'Settings', icon: Settings }
	];

	function isActive(href: string): boolean {
		const pathname = page.url.pathname;
		if (href === '/') return pathname === '/';
		return pathname === href || pathname.startsWith(`${href}/`);
	}

	function handleNavClick() {
		oncloseMobile?.();
	}
</script>

{#snippet sidebarContent()}
	<div class="flex h-full flex-col">
		<!-- Brand -->
		<div
			class="flex h-14 items-center justify-between border-b px-4"
			style="border-color: var(--border-subtle);"
		>
			<a href="/" onclick={handleNavClick} class="flex items-center gap-2.5">
				<div
					class="flex size-7 items-center justify-center rounded-lg border font-mono text-xs font-bold"
					style="background: var(--text-primary); color: var(--bg-canvas); border-color: var(--border-strong);"
				>
					vP
				</div>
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
			</a>

			{#if mobileOpen}
				<button
					type="button"
					class="vp-btn vp-btn-ghost p-1.5 lg:hidden"
					aria-label="Tutup menu navigasi"
					onclick={oncloseMobile}
				>
					<X size={16} />
				</button>
			{/if}
		</div>

		<!-- Nav Groups -->
		<nav aria-label="Navigasi utama" class="flex-1 space-y-6 overflow-y-auto px-3 py-4">
			<div>
				<p
					class="mb-1.5 px-2.5 text-[11px] font-semibold tracking-wider uppercase"
					style="color: var(--text-muted);"
				>
					Core System
				</p>
				<ul class="space-y-0.5">
					{#each coreNav as item (item.href)}
						<li>
							<a
								href={item.href}
								onclick={handleNavClick}
								aria-current={isActive(item.href) ? 'page' : undefined}
								class="flex items-center justify-between gap-2.5 rounded-lg px-2.5 py-2 text-[13px] font-medium transition-colors"
								style={isActive(item.href)
									? 'background: var(--accent-soft); color: var(--accent);'
									: 'color: var(--text-secondary);'}
							>
								<span class="flex items-center gap-2.5">
									<item.icon size={16} />
									<span>{item.label}</span>
								</span>
								{#if item.badge === 'plugins' && panelStore.updatesAvailableCount > 0}
									<span
										class="rounded-full px-1.5 py-0.5 font-mono text-[10px] font-semibold"
										style="background: var(--accent); color: #fff;"
									>
										{panelStore.updatesAvailableCount}
									</span>
								{/if}
							</a>
						</li>
					{/each}
				</ul>
			</div>

			<!-- Dynamic Installed Plugins Group -->
			<div>
				<div class="mb-1.5 flex items-center justify-between px-2.5">
					<p
						class="text-[11px] font-semibold tracking-wider uppercase"
						style="color: var(--text-muted);"
					>
						Active Plugins ({panelStore.activePlugins.length})
					</p>
					<a
						href="/plugins"
						onclick={handleNavClick}
						class="rounded p-0.5 transition-colors hover:opacity-80"
						style="color: var(--text-muted);"
						title="Tambah plugin baru"
						aria-label="Tambah plugin baru"
					>
						<Plus size={14} />
					</a>
				</div>

				{#if panelStore.activePlugins.length === 0}
					<div
						class="rounded-lg border border-dashed px-3 py-3 text-xs"
						style="border-color: var(--border-subtle); color: var(--text-muted);"
					>
						Belum ada plugin aktif. Unduh Mail, Nginx, Docker, atau DB di
						<a
							href="/plugins"
							onclick={handleNavClick}
							class="font-medium underline"
							style="color: var(--accent);"
						>
							Plugin Store
						</a>.
					</div>
				{:else}
					<ul class="space-y-0.5">
						{#each panelStore.activePlugins as plugin (plugin.id)}
							<li>
								<a
									href="/plugins/{plugin.id}"
									onclick={handleNavClick}
									aria-current={isActive(`/plugins/${plugin.id}`) ? 'page' : undefined}
									class="flex items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-[13px] font-medium transition-colors"
									style={isActive(`/plugins/${plugin.id}`)
										? 'background: var(--accent-soft); color: var(--accent);'
										: 'color: var(--text-secondary);'}
								>
									<span class="flex min-w-0 items-center gap-2.5">
										<PluginIcon icon={plugin.icon} size={15} class="shrink-0" />
										<span class="truncate">{plugin.shortName}</span>
									</span>
									<span
										class="size-1.5 shrink-0 rounded-full"
										style="background: var(--ok);"
										title="Plugin aktif"
									></span>
								</a>
							</li>
						{/each}
					</ul>
				{/if}
			</div>
		</nav>

		<!-- Footprint Summary Footer -->
		<div
			class="border-t p-3 text-xs"
			style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
		>
			<div class="flex items-center justify-between">
				<span style="color: var(--text-secondary);">Core Binary</span>
				<span class="font-mono font-medium">{panelStore.system.coreBinaryMb} MB</span>
			</div>
			<div class="mt-1 flex items-center justify-between">
				<span style="color: var(--text-secondary);">
					Plugins ({panelStore.installedPlugins.length} terpasang)
				</span>
				<span class="font-mono font-medium">{panelStore.totalPluginDiskMb.toFixed(0)} MB</span>
			</div>
			<div class="mt-2 h-1.5 w-full overflow-hidden rounded-full" style="background: var(--border-subtle);">
				<div
					class="h-full rounded-full transition-all duration-300"
					style="width: {Math.min(100, Math.max(8, (panelStore.system.coreBinaryMb / (panelStore.system.coreBinaryMb + panelStore.totalPluginDiskMb)) * 100))}%; background: var(--accent);"
				></div>
			</div>
			<p class="mt-1.5 text-[11px]" style="color: var(--text-muted);">
				Core RAM {panelStore.system.coreMemoryMb} MB · Mock API Mode
			</p>
		</div>
	</div>
{/snippet}

<!-- Desktop Sidebar -->
<aside
	class="hidden w-64 shrink-0 border-r lg:block"
	style="background: var(--bg-surface); border-color: var(--border-subtle);"
>
	<div class="sticky top-0 h-dvh">
		{@render sidebarContent()}
	</div>
</aside>

<!-- Mobile Drawer -->
{#if mobileOpen}
	<div class="fixed inset-0 z-40 lg:hidden">
		<button
			type="button"
			class="fixed inset-0 bg-black/50 backdrop-blur-xs"
			aria-label="Tutup menu"
			onclick={oncloseMobile}
		></button>
		<aside
			class="fixed inset-y-0 left-0 z-50 w-72 max-w-[85vw] border-r shadow-xl"
			style="background: var(--bg-surface); border-color: var(--border-subtle);"
		>
			{@render sidebarContent()}
		</aside>
	</div>
{/if}
