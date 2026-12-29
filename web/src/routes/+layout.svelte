<script lang="ts">
	import '../app.css';
	import favicon from '#lib/assets/favicon.svg';
	import Sidebar from '#lib/components/layout/Sidebar.svelte';
	import Topbar from '#lib/components/layout/Topbar.svelte';
	import ToastRegion from '#lib/components/ui/ToastRegion.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
	let mobileMenuOpen = $state(false);

	$effect(() => {
		themeStore.init();
		panelStore.init();
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<div class="flex min-h-dvh w-full">
	<Sidebar mobileOpen={mobileMenuOpen} oncloseMobile={() => (mobileMenuOpen = false)} />

	<div class="flex min-w-0 flex-1 flex-col">
		<Topbar onopenMobile={() => (mobileMenuOpen = true)} />
		<main class="mx-auto w-full max-w-7xl flex-1 px-4 py-6 lg:px-8">
			{@render children()}
		</main>
	</div>
</div>

<ToastRegion />
