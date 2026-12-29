<script lang="ts">
	import { page } from '$app/state';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import { Menu, Moon, Puzzle, Server, Sun } from '@lucide/svelte';

	interface Props {
		onopenMobile: () => void;
	}

	let { onopenMobile }: Props = $props();

	const pageTitle = $derived.by(() => {
		const path = page.url.pathname;
		if (path === '/') return 'Overview';
		if (path === '/plugins') return 'Plugin Store';
		if (path.startsWith('/plugins/')) {
			const id = path.split('/')[2];
			return panelStore.getPlugin(id)?.name ?? 'Plugin Workspace';
		}
		if (path.startsWith('/terminal')) return 'Web Terminal';
		if (path.startsWith('/services')) return 'Services (systemd)';
		if (path.startsWith('/files')) return 'File Manager';
		if (path.startsWith('/cron')) return 'Cron Jobs';
		if (path.startsWith('/users')) return 'Users & SSH Keys';
		if (path.startsWith('/firewall')) return 'Firewall';
		if (path.startsWith('/settings')) return 'Settings';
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
			class="vp-btn vp-btn-ghost -ml-1.5 p-2 lg:hidden"
			aria-label="Buka menu navigasi"
			onclick={onopenMobile}
		>
			<Menu size={18} />
		</button>

		<div class="flex min-w-0 items-center gap-2 text-sm">
			<span class="hidden items-center gap-1.5 font-mono text-xs sm:inline-flex" style="color: var(--text-muted);">
				<Server size={13} />
				{panelStore.system.hostname}
			</span>
			<span class="hidden sm:inline" style="color: var(--border-strong);">/</span>
			<h1 class="truncate font-semibold tracking-tight">{pageTitle}</h1>
		</div>
	</div>

	<div class="flex items-center gap-2">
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

		<!-- Quick Plugin Store CTA -->
		<a href="/plugins" class="vp-btn vp-btn-secondary hidden sm:inline-flex">
			<Puzzle size={14} />
			<span>Plugins</span>
			{#if panelStore.updatesAvailableCount > 0}
				<span
					class="rounded-full px-1.5 py-0.2 font-mono text-[10px] font-semibold"
					style="background: var(--accent-soft); color: var(--accent);"
				>
					{panelStore.updatesAvailableCount} update
				</span>
			{/if}
		</a>

		<!-- Smart 2-state Theme Toggle (Modern Web Guidance) -->
		<button
			type="button"
			class="vp-btn vp-btn-secondary p-2"
			onclick={() => themeStore.toggleQuick()}
			aria-label={themeStore.resolved === 'dark' ? 'Beralih ke mode terang' : 'Beralih ke mode gelap'}
			title={themeStore.resolved === 'dark'
				? 'Mode terang (klik untuk ubah)'
				: 'Mode gelap (klik untuk ubah)'}
		>
			{#if themeStore.resolved === 'dark'}
				<Sun size={15} />
			{:else}
				<Moon size={15} />
			{/if}
		</button>
	</div>
</header>
