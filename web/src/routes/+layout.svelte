<script lang="ts">
	import '../app.css';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { untrack } from 'svelte';
	import CommandPalette from '#lib/components/layout/CommandPalette.svelte';
	import Sidebar from '#lib/components/layout/Sidebar.svelte';
	import Topbar from '#lib/components/layout/Topbar.svelte';
	import ConfirmDialog from '#lib/components/ui/ConfirmDialog.svelte';
	import PageSkeleton from '#lib/components/ui/PageSkeleton.svelte';
	import ToastRegion from '#lib/components/ui/ToastRegion.svelte';
	import { i18n } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import type { LayoutProps } from './$types';

	const SIDEBAR_STORAGE_KEY = 'vpanel:sidebar-open';

	let { children }: LayoutProps = $props();
	let mobileMenuOpen = $state(false);
	let desktopSidebarOpen = $state(true);
	let paletteOpen = $state(false);

	const isStandalonePage = $derived(
		page.url.pathname === '/login' ||
			page.url.pathname.startsWith('/portal') ||
			page.url.pathname === '/webmail' ||
			page.url.pathname.startsWith('/webmail/')
	);

	$effect(() => {
		i18n.init();
		themeStore.init();
		panelStore.init();

		try {
			const saved = localStorage.getItem(SIDEBAR_STORAGE_KEY);
			if (saved === 'false') desktopSidebarOpen = false;
		} catch {
			// ignore storage errors
		}
	});

	const needsAuthRedirect = $derived(
		!isStandalonePage &&
			panelStore.backendMode === 'live' &&
			panelStore.authRequired &&
			!panelStore.authenticated
	);

	$effect(() => {
		if (needsAuthRedirect && !panelStore.authChecking) {
			void goto('/login');
		}
	});

	// Route-Aware Lazy On-Demand Fetch: load ONLY the sections & plugin sidecar
	// actually needed by the current page (with 30s TTL cache & in-flight deduplication).
	$effect(() => {
		const pathname = page.url.pathname;
		const standalone = isStandalonePage;
		const serverId = panelStore.activeServerId;
		const mode = panelStore.backendMode;
		const authReq = panelStore.authRequired;
		const authed = panelStore.authenticated;
		if (standalone) return;
		untrack(() => {
			if (mode === 'live' && (!authReq || authed)) {
				void panelStore.ensureRouteData(pathname, { serverId });
			} else {
				void panelStore.ensureRouteData(pathname);
			}
		});
	});

	function toggleSidebar() {
		if (typeof window !== 'undefined' && window.matchMedia('(min-width: 1024px)').matches) {
			desktopSidebarOpen = !desktopSidebarOpen;
			try {
				localStorage.setItem(SIDEBAR_STORAGE_KEY, String(desktopSidebarOpen));
			} catch {
				// ignore
			}
		} else {
			mobileMenuOpen = !mobileMenuOpen;
		}
	}
	const skeletonVariant = $derived.by<'dashboard' | 'cards' | 'table'>(() => {
		const path = page.url.pathname;
		if (path === '/') return 'dashboard';
		if (path === '/plugins' || path.startsWith('/servers')) return 'cards';
		return 'table';
	});
</script>

<svelte:window
	onkeydown={(e) => {
		if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
			e.preventDefault();
			if (!isStandalonePage) paletteOpen = !paletteOpen;
			return;
		}
		if (e.key === 'Escape' && mobileMenuOpen) {
			mobileMenuOpen = false;
		}
	}}
/>

{#if isStandalonePage}
	{@render children()}
{:else if panelStore.authChecking || needsAuthRedirect}
	<div class="flex min-h-dvh items-center justify-center px-4">
		<div class="text-center space-y-2">
			<div
				class="mx-auto flex size-10 items-center justify-center rounded-xl border font-mono text-sm font-bold animate-pulse"
				style="background: var(--text-primary); color: var(--bg-canvas); border-color: var(--border-strong);"
			>
				vP
			</div>
			<p class="text-xs" style="color: var(--text-secondary);">Verifying vPanel session…</p>
		</div>
	</div>
{:else}
	<div class="flex min-h-dvh w-full">
		<Sidebar
			desktopOpen={desktopSidebarOpen}
			mobileOpen={mobileMenuOpen}
			oncloseMobile={() => (mobileMenuOpen = false)}
		/>

		<div class="flex min-w-0 flex-1 flex-col">
			<Topbar
				desktopSidebarOpen={desktopSidebarOpen}
				mobileMenuOpen={mobileMenuOpen}
				ontoggleSidebar={toggleSidebar}
				onopenPalette={() => (paletteOpen = true)}
			/>
			<main class="mx-auto w-full max-w-7xl flex-1 px-4 py-6 lg:px-8">
				{#if panelStore.isLoadingNode}
					<PageSkeleton variant={skeletonVariant} />
				{:else}
					{@render children()}
				{/if}
			</main>
		</div>
	</div>

	<CommandPalette open={paletteOpen} onclose={() => (paletteOpen = false)} />
{/if}

<ConfirmDialog />
<ToastRegion />
