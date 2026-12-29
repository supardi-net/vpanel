<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import {
		Command,
		LogOut,
		Menu,
		Moon,
		PanelLeftClose,
		PanelLeftOpen,
		Server,
		Sun
	} from '@lucide/svelte';

	interface Props {
		desktopSidebarOpen: boolean;
		mobileMenuOpen: boolean;
		ontoggleSidebar: () => void;
		onopenPalette?: () => void;
	}

	let { desktopSidebarOpen, mobileMenuOpen, ontoggleSidebar, onopenPalette }: Props = $props();

	const pageTitle = $derived.by(() => {
		const path = page.url.pathname;
		if (path === '/') return t('nav.overview');
		if (path.startsWith('/servers')) return t('nav.servers');
		if (path === '/plugins') return t('nav.pluginStore');
		if (path.startsWith('/plugins/')) {
			const id = path.split('/')[2];
			return panelStore.getPlugin(id)?.name ?? t('topbar.pluginWorkspace');
		}
		if (path.startsWith('/terminal')) return t('topbar.webTerminal');
		if (path.startsWith('/services')) return t('topbar.servicesTitle');
		if (path.startsWith('/files')) return t('nav.files');
		if (path.startsWith('/cron')) return t('nav.cron');
		if (path.startsWith('/users')) return t('nav.users');
		if (path.startsWith('/firewall')) return t('nav.firewall');
		if (path.startsWith('/security')) return t('nav.security');
		if (path.startsWith('/audit')) return t('nav.audit');
		if (path.startsWith('/settings')) return t('nav.settings');
		return 'vPanel';
	});
</script>

<header
	class="sticky top-0 z-30 flex h-14 items-center justify-between gap-3 border-b px-4 backdrop-blur-md lg:px-6"
	style="background: color-mix(in srgb, var(--bg-canvas) 86%, transparent); border-color: var(--border-subtle);"
>
	<div class="flex min-w-0 items-center gap-3">
		<button
			type="button"
			class="vp-btn vp-btn-ghost -ml-1.5 p-2"
			aria-label={t('nav.toggleSidebar')}
			aria-expanded={desktopSidebarOpen || mobileMenuOpen}
			title={t('nav.toggleSidebar')}
			onclick={ontoggleSidebar}
		>
			<span class="lg:hidden">
				<Menu size={18} />
			</span>
			<span class="hidden lg:inline-flex">
				{#if desktopSidebarOpen}
					<PanelLeftClose size={18} />
				{:else}
					<PanelLeftOpen size={18} />
				{/if}
			</span>
		</button>

		<div class="flex min-w-0 items-center gap-2 text-sm">
			<a
				href="/servers"
				class="hidden items-center gap-1.5 font-mono text-xs transition-colors hover:underline sm:inline-flex"
				style="color: var(--text-muted);"
			>
				<Server size={13} />
				{panelStore.system.hostname}
			</a>
			<span class="hidden sm:inline" style="color: var(--border-strong);">/</span>
			<h1 class="truncate font-semibold tracking-tight">{pageTitle}</h1>
		</div>
	</div>

	<div class="flex items-center gap-2">
		<!-- Quick Command Palette Trigger (Ctrl+K) -->
		{#if onopenPalette}
			<button
				type="button"
				class="vp-btn vp-btn-secondary hidden items-center gap-1.5 px-2.5 py-1 text-xs sm:inline-flex"
				aria-label="Open Command Palette (Ctrl+K)"
				onclick={onopenPalette}
			>
				<Command size={13} />
				<span class="font-mono text-[11px]" style="color: var(--text-muted);">Ctrl K</span>
			</button>
		{/if}

		<!-- Server Status Pill -->
		<div
			class="hidden items-center gap-2 rounded-full border px-2.5 py-1 text-xs md:flex"
			style="background: var(--bg-surface); border-color: var(--border-subtle);"
		>
			<span class="size-2 rounded-full" style="background: var(--ok);"></span>
			<span class="font-mono text-[11px]" style="color: var(--text-secondary);">
				CPU {panelStore.metrics.cpuPercent}% · RAM {panelStore.metrics.ramPercent}%
			</span>
		</div>

		<!-- Smart 2-state Theme Toggle (Modern Web Guidance) -->
		<button
			type="button"
			class="vp-btn vp-btn-secondary p-2"
			onclick={() => themeStore.toggleQuick()}
			aria-label={themeStore.resolved === 'dark'
				? t('topbar.switchToLight')
				: t('topbar.switchToDark')}
			title={themeStore.resolved === 'dark' ? t('topbar.switchToLight') : t('topbar.switchToDark')}
		>
			{#if themeStore.resolved === 'dark'}
				<Sun size={15} />
			{:else}
				<Moon size={15} />
			{/if}
		</button>

		<!-- Sign Out / Lock Panel -->
		<button
			type="button"
			class="vp-btn vp-btn-secondary p-2"
			aria-label="Sign out"
			title="Sign out of vPanel"
			onclick={async () => {
				panelStore.logoutAdmin();
				await goto('/login');
			}}
		>
			<LogOut size={15} />
		</button>
	</div>
</header>
