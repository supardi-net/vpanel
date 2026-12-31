<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import {
		Command,
		KeyRound,
		LogOut,
		Menu,
		Moon,
		PanelLeftClose,
		PanelLeftOpen,
		ScrollText,
		Server,
		ShieldCheck,
		Sun,
		User
	} from '@lucide/svelte';

	interface Props {
		desktopSidebarOpen: boolean;
		mobileMenuOpen: boolean;
		ontoggleSidebar: () => void;
		onopenPalette?: () => void;
	}

	let { desktopSidebarOpen, mobileMenuOpen, ontoggleSidebar, onopenPalette }: Props = $props();

	let userMenuOpen = $state(false);
	let logoutConfirmOpen = $state(false);
	let menuWrapperEl = $state<HTMLDivElement | null>(null);

	const currentUser = $derived(
		panelStore.users.find((u) => u.role === 'owner') ??
			panelStore.users[0] ?? {
				username: 'admin',
				fullName: 'Administrator',
				email: '',
				role: 'owner' as const
			}
	);

	function handleWindowClick(e: MouseEvent) {
		if (userMenuOpen && menuWrapperEl && !menuWrapperEl.contains(e.target as Node)) {
			userMenuOpen = false;
		}
	}

	async function confirmLogout() {
		logoutConfirmOpen = false;
		userMenuOpen = false;
		panelStore.logoutAdmin(currentUser.username);
		await goto('/login');
	}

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
		if (path.startsWith('/account')) return 'Account & Security';
		if (path.startsWith('/firewall')) return t('nav.firewall');
		if (path.startsWith('/security')) return t('nav.security');
		if (path.startsWith('/audit')) return t('nav.audit');
		if (path.startsWith('/settings')) return t('nav.settings');
		return 'vPanel';
	});
</script>

<svelte:window
	onclick={handleWindowClick}
	onkeydown={(e) => {
		if (e.key === 'Escape' && userMenuOpen) userMenuOpen = false;
	}}
/>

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

		<!-- User Account Menu (Click username -> menu -> Logout with confirmation) -->
		<div bind:this={menuWrapperEl} class="relative">
			<button
				type="button"
				class="vp-btn vp-btn-secondary flex items-center gap-2 py-1 pr-2.5 pl-1.5 text-xs"
				aria-haspopup="menu"
				aria-expanded={userMenuOpen}
				aria-label="Account menu ({currentUser.username})"
				onclick={() => (userMenuOpen = !userMenuOpen)}
			>
				<span
					class="flex size-6 items-center justify-center rounded-full font-mono text-[11px] font-bold uppercase"
					style="background: var(--accent-soft); color: var(--accent);"
				>
					{currentUser.username.slice(0, 1)}
				</span>
				<span class="hidden max-w-28 truncate font-mono text-xs font-medium sm:inline">
					{currentUser.username}
				</span>
			</button>

			{#if userMenuOpen}
				<div
					role="menu"
					aria-label="User account actions"
					class="absolute right-0 mt-2 w-60 rounded-xl border p-1.5 shadow-xl"
					style="background: var(--bg-surface); border-color: var(--border-strong);"
				>
					<div class="border-b px-3 py-2.5" style="border-color: var(--border-subtle);">
						<div class="flex items-center justify-between gap-2">
							<span class="truncate font-mono text-xs font-semibold">{currentUser.username}</span>
							<Badge tone="accent">{currentUser.role}</Badge>
						</div>
						<p class="mt-0.5 truncate text-[11px]" style="color: var(--text-muted);">
							{currentUser.email}
						</p>
					</div>

					<div class="py-1 space-y-0.5">
						<a
							href="/account"
							role="menuitem"
							class="flex items-center gap-2 rounded-lg px-3 py-2 text-xs transition-colors hover:bg-[var(--bg-surface-subtle)]"
							onclick={() => (userMenuOpen = false)}
						>
							<User size={14} style="color: var(--text-muted);" />
							<span>Account &amp; Security</span>
						</a>
						<a
							href="/users"
							role="menuitem"
							class="flex items-center gap-2 rounded-lg px-3 py-2 text-xs transition-colors hover:bg-[var(--bg-surface-subtle)]"
							onclick={() => (userMenuOpen = false)}
						>
							<KeyRound size={14} style="color: var(--text-muted);" />
							<span>Sessions &amp; API Tokens</span>
						</a>
						<a
							href="/security"
							role="menuitem"
							class="flex items-center gap-2 rounded-lg px-3 py-2 text-xs transition-colors hover:bg-[var(--bg-surface-subtle)]"
							onclick={() => (userMenuOpen = false)}
						>
							<ShieldCheck size={14} style="color: var(--text-muted);" />
							<span>Security &amp; 2FA</span>
						</a>
						<a
							href="/audit"
							role="menuitem"
							class="flex items-center gap-2 rounded-lg px-3 py-2 text-xs transition-colors hover:bg-[var(--bg-surface-subtle)]"
							onclick={() => (userMenuOpen = false)}
						>
							<ScrollText size={14} style="color: var(--text-muted);" />
							<span>Audit Logs</span>
						</a>
					</div>

					<div class="border-t pt-1" style="border-color: var(--border-subtle);">
						<button
							type="button"
							role="menuitem"
							class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-xs font-medium transition-colors hover:bg-[var(--danger-soft)]"
							style="color: var(--danger);"
							onclick={() => {
								userMenuOpen = false;
								logoutConfirmOpen = true;
							}}
						>
							<LogOut size={14} />
							<span>Sign Out</span>
						</button>
					</div>
				</div>
			{/if}
		</div>
	</div>
</header>

<Modal
	open={logoutConfirmOpen}
	title="Confirm Sign Out"
	subtitle={`Signed in as ${currentUser.username} on ${panelStore.system.hostname}`}
	onclose={() => (logoutConfirmOpen = false)}
>
	<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
		Are you sure you want to sign out of the vPanel Control Plane? Your active browser session will be revoked and logged to the Audit Trail.
	</p>
	{#snippet footer()}
		<button
			type="button"
			class="vp-btn vp-btn-secondary"
			onclick={() => (logoutConfirmOpen = false)}
		>
			{t('common.cancel')}
		</button>
		<button type="button" class="vp-btn vp-btn-danger" onclick={() => void confirmLogout()}>
			<LogOut size={14} />
			Sign Out
		</button>
	{/snippet}
</Modal>
