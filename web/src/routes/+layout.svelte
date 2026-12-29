<script lang="ts">
	import '../app.css';
	import Sidebar from '#lib/components/layout/Sidebar.svelte';
	import Topbar from '#lib/components/layout/Topbar.svelte';
	import ToastRegion from '#lib/components/ui/ToastRegion.svelte';
	import { i18n } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
	let mobileMenuOpen = $state(false);

	$effect(() => {
		i18n.init();
		themeStore.init();
		panelStore.init();
	});
</script>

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
