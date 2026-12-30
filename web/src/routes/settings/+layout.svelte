<script lang="ts">
	import { page } from '$app/state';
	import { t, type TranslationKey } from '#lib/i18n/index.svelte';
	import {
		ArrowUpCircle,
		Bell,
		Palette,
		Puzzle,
		Server,
		SlidersHorizontal,
		Zap
	} from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const settingsNav: Array<{
		href: string;
		labelKey: TranslationKey;
		icon: typeof Server;
	}> = [
		{ href: '/settings/general', labelKey: 'settings.tabGeneral', icon: Server },
		{ href: '/settings/appearance', labelKey: 'settings.tabAppearance', icon: Palette },
		{ href: '/settings/plugins', labelKey: 'settings.tabPlugins', icon: Puzzle },
		{ href: '/settings/notifications', labelKey: 'settings.tabNotifications', icon: Bell },
		{ href: '/settings/webhooks', labelKey: 'settings.tabWebhooks', icon: Zap },
		{ href: '/settings/updates', labelKey: 'settings.tabUpdates', icon: ArrowUpCircle },
		{ href: '/settings/advanced', labelKey: 'settings.tabAdvanced', icon: SlidersHorizontal }
	];

	function isActive(href: string): boolean {
		const path = page.url.pathname;
		if (path === '/settings' && href === '/settings/general') return true;
		return path === href || path.startsWith(`${href}/`);
	}
</script>

<div class="space-y-6">
	<div>
		<h2 class="text-lg font-semibold tracking-tight">{t('settings.title')}</h2>
		<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
			{t('settings.subtitle')}
		</p>
	</div>

	<div class="flex flex-col gap-6 md:flex-row md:items-start">
		<!-- Left-side Category Navigation (vertical on desktop, horizontal scroll on mobile) -->
		<nav
			aria-label="Settings categories"
			class="flex shrink-0 gap-1 overflow-x-auto pb-1 md:sticky md:top-20 md:max-h-[calc(100dvh-6rem)] md:w-56 md:flex-col md:overflow-y-auto md:pb-0"
		>
			{#each settingsNav as item (item.href)}
				<a
					href={item.href}
					aria-current={isActive(item.href) ? 'page' : undefined}
					class="flex shrink-0 items-center gap-2.5 rounded-lg px-3 py-2 text-[13px] font-medium whitespace-nowrap transition-colors"
					style={isActive(item.href)
						? 'background: var(--accent-soft); color: var(--accent);'
						: 'color: var(--text-secondary);'}
				>
					<item.icon size={15} />
					<span>{t(item.labelKey)}</span>
				</a>
			{/each}
		</nav>

		<!-- Active Category Content -->
		<div class="min-w-0 flex-1 max-w-3xl">
			{@render children()}
		</div>
	</div>
</div>
