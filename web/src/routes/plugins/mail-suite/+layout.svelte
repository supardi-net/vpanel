<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Badge from '#lib/components/ui/Badge.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import {
		Download,
		FileText,
		Globe,
		Inbox,
		Mail,
		Power,
		RotateCw,
		Shield,
		ShieldCheck,
		SlidersHorizontal,
		Trash2
	} from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const plugin = $derived(panelStore.getPlugin('mail-suite'));

	const mailNav = [
		{ href: '/plugins/mail-suite', label: 'Domains', icon: Globe, match: 'domains' as const },
		{
			href: '/plugins/mail-suite/webmail',
			label: 'Webmail',
			icon: Mail,
			match: 'webmail' as const
		},
		{ href: '/plugins/mail-suite/queue', label: 'Mail Queue', icon: Inbox, match: 'queue' as const },
		{
			href: '/plugins/mail-suite/antispam',
			label: 'Anti-Spam',
			icon: Shield,
			match: 'antispam' as const
		},
		{
			href: '/plugins/mail-suite/smtp',
			label: 'SMTP & Security',
			icon: SlidersHorizontal,
			match: 'smtp' as const
		},
		{ href: '/plugins/mail-suite/logs', label: 'Mail Logs', icon: FileText, match: 'logs' as const }
	];

	function isNavActive(match: (typeof mailNav)[number]['match']): boolean {
		const path = page.url.pathname;
		if (match === 'domains') {
			return path === '/plugins/mail-suite' || path.startsWith('/plugins/mail-suite/domains');
		}
		return path === `/plugins/mail-suite/${match}`;
	}

	async function handleUninstall() {
		if (!plugin) return;
		const ok = await confirmStore.ask({
			title: `Uninstall ${plugin.name}?`,
			description:
				'Stops Postfix, Dovecot, and Rspamd plugin services and removes the Mail Server .vpkg package.',
			target: `${plugin.name} (v${plugin.version})`,
			consequence:
				'Inbound and outbound mail delivery managed by this plugin will stop immediately.',
			confirmLabel: 'Hold to Uninstall',
			mode: 'hold'
		});
		if (!ok) return;
		await panelStore.uninstallPlugin(plugin.id);
		await goto('/plugins');
	}
</script>

{#if !plugin}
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
								TLS 1.3 · Postfix · Dovecot · Rspamd
							</span>
							<span>Disk: {plugin.installedSizeMb} MB</span>
							<span>RAM: ~{plugin.memoryFootprintMb} MB</span>
						</div>
					</div>
				</div>

				<div class="flex flex-wrap items-center gap-2">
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

		<!-- Left Sub-Navigation + Active Mail Route -->
		<div class="flex flex-col gap-6 md:flex-row md:items-start">
			<nav
				aria-label="Mail server navigation"
				class="flex shrink-0 gap-1 overflow-x-auto pb-1 md:w-60 md:flex-col md:overflow-visible md:pb-0"
			>
				{#each mailNav as item (item.href)}
					<a
						href={item.href}
						aria-current={isNavActive(item.match) ? 'page' : undefined}
						class="flex min-w-0 shrink-0 items-center justify-between gap-2 rounded-lg px-3 py-2 text-[13px] font-medium whitespace-nowrap transition-colors md:w-full"
						style={isNavActive(item.match)
							? 'background: var(--accent-soft); color: var(--accent);'
							: 'color: var(--text-secondary);'}
					>
						<span class="flex min-w-0 items-center gap-2">
							<item.icon size={15} class="shrink-0" />
							<span class="truncate">{item.label}</span>
						</span>
						{#if item.match === 'domains'}
							<span
								class="shrink-0 rounded-full px-1.5 py-0.5 font-mono text-[10px]"
								style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
							>
								{panelStore.mail.domains.length}
							</span>
						{:else if item.match === 'webmail' && panelStore.mail.mailboxes.length > 0}
							<span
								class="shrink-0 rounded-full px-1.5 py-0.5 font-mono text-[10px]"
								style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
							>
								{panelStore.mail.mailboxes.length}
							</span>
						{:else if item.match === 'queue' && panelStore.mail.queue.length > 0}
							<span
								class="shrink-0 rounded-full px-1.5 py-0.5 font-mono text-[10px] font-semibold"
								style="background: var(--warn-soft); color: var(--warn);"
							>
								{panelStore.mail.queue.length}
							</span>
						{/if}
					</a>
				{/each}
			</nav>

			<div class="min-w-0 flex-1">
				{@render children()}
			</div>
		</div>
	</div>
{/if}
