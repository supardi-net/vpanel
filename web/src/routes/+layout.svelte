<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import Sidebar from '#lib/components/layout/Sidebar.svelte';
	import Topbar from '#lib/components/layout/Topbar.svelte';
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
		if (e.key === 'Escape' && mobileMenuOpen) {
			mobileMenuOpen = false;
		}
	}}
/>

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

<ToastRegion />
