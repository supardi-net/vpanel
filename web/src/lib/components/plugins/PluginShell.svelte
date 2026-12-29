<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Badge from '#lib/components/ui/Badge.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Download, Power, RotateCcw, RotateCw, ShieldCheck, Trash2 } from '@lucide/svelte';
	import type { Component, Snippet } from 'svelte';

	export interface PluginNavItem {
		href: string;
		label: string;
		icon: Component<{ size?: number; class?: string }>;
		badge?: string | number;
		badgeTone?: 'neutral' | 'warn' | 'accent';
		isMatch: (pathname: string) => boolean;
	}

	interface Props {
		pluginId: string;
		stackLabel: string;
		navAriaLabel: string;
		navItems: PluginNavItem[];
		children: Snippet;
	}

	let { pluginId, stackLabel, navAriaLabel, navItems, children }: Props = $props();

	const plugin = $derived(panelStore.getPlugin(pluginId));

	async function handleUninstall() {
		if (!plugin) return;
		const ok = await confirmStore.ask({
			title: `Uninstall ${plugin.name}?`,
			description:
				'Stops the plugin sidecar daemon and removes the .vpkg package from this server node.',
			target: `${plugin.name} (v${plugin.version})`,
			consequence:
				'Plugin management endpoints and background workers will immediately stop. Underlying server data remains unless removed separately.',
			confirmLabel: 'Hold to Uninstall',
			mode: 'hold'
		});
		if (!ok) return;
		await panelStore.uninstallPlugin(plugin.id);
		await goto('/plugins');
	}

	async function handleRollback() {
		if (!plugin || !plugin.previousVersion) return;
		const ok = await confirmStore.ask({
			title: `Rollback ${plugin.name}?`,
			description:
				'Atomically reverts this plugin binary back to the previous release snapshot and restarts its sidecar.',
			target: `v${plugin.version} → v${plugin.previousVersion}`,
			confirmLabel: `Rollback to v${plugin.previousVersion}`,
			tone: 'warn'
		});
		if (ok) await panelStore.rollbackPlugin(plugin.id);
	}
</script>

{#if panelStore.isLoadingPlugins}
	<div class="space-y-6" aria-busy="true" data-testid="plugin-shell-skeleton">
		<div class="vp-card p-5">
			<div class="flex items-center gap-3.5">
				<Skeleton class="size-11 rounded-xl" />
				<div class="space-y-2">
					<Skeleton class="h-5 w-48" />
					<Skeleton class="h-3.5 w-72 max-w-full" />
				</div>
			</div>
		</div>
		<div class="flex flex-col gap-6 md:flex-row">
			<div class="space-y-2 md:w-60 shrink-0">
				{#each [1, 2, 3, 4] as item (item)}
					<Skeleton class="h-9 w-full rounded-lg" />
				{/each}
			</div>
			<div class="vp-card flex-1 space-y-3 p-5">
				{#each [1, 2, 3, 4] as row (row)}
					<Skeleton class="h-11 w-full rounded-lg" />
				{/each}
			</div>
		</div>
	</div>
{:else if !plugin}
	<div class="vp-card p-10 text-center">
		<p class="text-sm font-medium">{t('workspace.notFoundTitle')}</p>
		<a href="/plugins" class="vp-btn vp-btn-primary mt-4">{t('workspace.backToStore')}</a>
	</div>
{:else if plugin.status !== 'installed'}
	<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
		<div
			class="flex size-12 items-center justify-center rounded-2xl border"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--accent);"
		>
			<PluginIcon icon={plugin.icon} size={24} />
		</div>
		<h2 class="mt-4 text-base font-semibold">
			{t('workspace.notInstalledTitle', { name: plugin.name })}
		</h2>
		<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
			{t('workspace.notInstalledDesc', { mb: plugin.downloadSizeMb })}
		</p>
		<div class="mt-5 flex items-center gap-2">
			<a href="/plugins" class="vp-btn vp-btn-secondary">{t('workspace.backToStore')}</a>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => void panelStore.installPlugin(plugin.id)}
			>
				<Download size={14} />
				{t('workspace.installNow', { mb: plugin.downloadSizeMb })}
			</button>
		</div>
	</div>
{:else if !plugin.enabled}
	<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
		<h2 class="text-base font-semibold">{t('workspace.disabledTitle', { name: plugin.name })}</h2>
		<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
			{t('workspace.disabledDesc', { shortName: plugin.shortName })}
		</p>
		<div class="mt-5 flex items-center gap-2">
			<a href="/plugins" class="vp-btn vp-btn-secondary">{t('nav.pluginStore')}</a>
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => panelStore.togglePluginEnabled(plugin.id)}
			>
				<Power size={14} />
				{t('workspace.enablePlugin')}
			</button>
		</div>
	</div>
{:else}
	<div class="space-y-6">
		<!-- Plugin Enterprise Header -->
		<section class="vp-card p-5">
			<div class="flex flex-col justify-between gap-4 lg:flex-row lg:items-center">
				<div class="flex items-start gap-3.5">
					<div
						class="flex size-11 shrink-0 items-center justify-center rounded-xl border"
						style="background: var(--accent-soft); border-color: var(--accent-border); color: var(--accent);"
					>
						<PluginIcon icon={plugin.icon} size={22} />
					</div>
					<div>
						<div class="flex flex-wrap items-center gap-2">
							<h2 class="text-lg font-semibold tracking-tight">{plugin.name}</h2>
							<Badge tone="ok" dot>{t('workspace.activeBadge')}</Badge>
							<span class="font-mono text-xs" style="color: var(--text-muted);">
								v{plugin.version}
							</span>
						</div>
						<p class="mt-1 text-xs" style="color: var(--text-secondary);">{plugin.tagline}</p>
						<div
							class="mt-2 flex flex-wrap items-center gap-3 font-mono text-[11px]"
							style="color: var(--text-muted);"
						>
							<span class="inline-flex items-center gap-1">
								<ShieldCheck size={12} style="color: var(--ok);" />
								{stackLabel}
							</span>
							<span>Disk: {plugin.installedSizeMb} MB</span>
							<span>RAM: ~{plugin.memoryFootprintMb} MB</span>
						</div>
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-2">
					{#if plugin.previousVersion}
						<button
							type="button"
							class="vp-btn vp-btn-secondary"
							onclick={() => void handleRollback()}
						>
							<RotateCcw size={14} />
							Rollback v{plugin.previousVersion}
						</button>
					{/if}
					<button
						type="button"
						class="vp-btn vp-btn-secondary"
						disabled={panelStore.restartingPluginId === plugin.id}
						onclick={() => void panelStore.restartPlugin(plugin.id)}
					>
						<RotateCw
							size={14}
							class={panelStore.restartingPluginId === plugin.id ? 'animate-spin' : ''}
						/>
						{panelStore.restartingPluginId === plugin.id
							? t('plugins.restarting')
							: t('plugins.restart')}
					</button>
					<button
						type="button"
						class="vp-btn vp-btn-secondary"
						onclick={() => panelStore.togglePluginEnabled(plugin.id)}
					>
						<Power size={14} />
						{t('plugins.disable')}
					</button>
					<button type="button" class="vp-btn vp-btn-danger" onclick={() => void handleUninstall()}>
						<Trash2 size={14} />
						{t('plugins.uninstall')}
					</button>
				</div>
			</div>
		</section>

		<!-- Left Sub-Navigation + Active Plugin Sub-Route -->
		<div class="flex flex-col gap-6 md:flex-row md:items-start">
			<nav
				aria-label={navAriaLabel}
				class="flex shrink-0 gap-1 overflow-x-auto pb-1 md:sticky md:top-20 md:max-h-[calc(100dvh-6rem)] md:w-60 md:flex-col md:overflow-y-auto md:pb-0"
			>
				{#each navItems as item (item.href)}
					<a
						href={item.href}
						aria-current={item.isMatch(page.url.pathname) ? 'page' : undefined}
						class="flex min-w-0 shrink-0 items-center justify-between gap-2 rounded-lg px-3 py-2 text-[13px] font-medium whitespace-nowrap transition-colors md:w-full"
						style={item.isMatch(page.url.pathname)
							? 'background: var(--accent-soft); color: var(--accent);'
							: 'color: var(--text-secondary);'}
					>
						<span class="flex min-w-0 items-center gap-2">
							<item.icon size={15} class="shrink-0" />
							<span class="truncate">{item.label}</span>
						</span>
						{#if item.badge !== undefined && item.badge !== 0 && item.badge !== ''}
							<span
								class="shrink-0 rounded-full px-1.5 py-0.5 font-mono text-[10px] font-medium"
								style={item.badgeTone === 'warn'
									? 'background: var(--warn-soft); color: var(--warn);'
									: item.badgeTone === 'accent'
										? 'background: var(--accent-soft); color: var(--accent);'
										: 'background: var(--bg-surface-subtle); color: var(--text-secondary);'}
							>
								{item.badge}
							</span>
						{/if}
					</a>
				{/each}
			</nav>

			<div class="min-w-0 flex-1">
				{#if panelStore.pluginLoading[pluginId]}
					<div class="vp-card overflow-hidden" role="status" aria-busy="true" data-testid="plugin-content-skeleton">
						<div class="border-b px-4 py-3" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
							<Skeleton class="h-4 w-44" />
						</div>
						<div class="divide-y" style="border-color: var(--border-subtle);">
							{#each [1, 2, 3, 4] as row (row)}
								<div class="flex items-center justify-between gap-4 px-4 py-3.5">
									<div class="flex-1 space-y-1.5">
										<Skeleton class="h-4 w-44" />
										<Skeleton class="h-3 w-64 max-w-full" />
									</div>
									<Skeleton class="h-5 w-16 rounded-full" />
									<Skeleton class="h-7 w-20 rounded-lg" />
								</div>
							{/each}
						</div>
					</div>
				{:else}
					{@render children()}
				{/if}
			</div>
		</div>
	</div>
{/if}
