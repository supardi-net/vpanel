<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { fetchLiveMailHealth, type LiveMailHealth } from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import PluginIcon from '#lib/components/ui/PluginIcon.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		AlertTriangle,
		Copy,
		Download,
		FileText,
		Globe,
		Inbox,
		Mail,
		Power,
		RefreshCw,
		RotateCw,
		Shield,
		ShieldCheck,
		SlidersHorizontal,
		Terminal,
		Trash2
	} from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const plugin = $derived(panelStore.getPlugin('mail-suite'));
	let mailHealth = $state<LiveMailHealth | null>(null);
	let checkingHealth = $state(false);

	const mailDomainHint = $derived(
		panelStore.mail.domains[0]?.domain ??
			(panelStore.system.hostname.includes('.')
				? panelStore.system.hostname.replace(/^[^.]+\./, '')
				: 'yourdomain.com')
	);

	const mailSetupCommand = $derived(
		`curl -fsSL https://raw.githubusercontent.com/supardi-net/vpanel/main/scripts/setup-stack.sh | sudo sh -s -- --mail --mail-domain ${mailDomainHint}`
	);

	const mailStackNeedsSetup = $derived.by(() => {
		if (!mailHealth) return false;
		const smtpReady = mailHealth.postfixInstalled && mailHealth.smtpSubmissionActive !== false;
		const imapReady = mailHealth.dovecotInstalled && mailHealth.imapActive !== false;
		return !smtpReady || !imapReady || !mailHealth.opendkimInstalled;
	});

	async function refreshMailHealth() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		checkingHealth = true;
		try {
			mailHealth = await fetchLiveMailHealth(panelStore.liveApiBase, panelStore.liveNodeId());
		} finally {
			checkingHealth = false;
		}
	}

	$effect(() => {
		const isLive = panelStore.backendMode === 'live' && panelStore.liveApiBase !== null;
		const srv = panelStore.activeServerId;
		const installed = plugin?.status === 'installed' && plugin?.enabled;
		if (isLive && srv && installed) {
			void refreshMailHealth();
		}
	});

	async function copyMailSetupCommand() {
		try {
			await navigator.clipboard.writeText(mailSetupCommand);
			toastStore.push('Mail stack install command copied', { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}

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

		<!-- Live OS Mail Daemon Prerequisite Check -->
		{#if mailStackNeedsSetup && mailHealth}
			<section
				class="rounded-xl border p-4 space-y-3"
				style="background: var(--warn-soft); border-color: color-mix(in srgb, var(--warn) 40%, var(--border-subtle));"
			>
				<div class="flex flex-col justify-between gap-3 lg:flex-row lg:items-start">
					<div class="space-y-1.5">
						<div class="flex flex-wrap items-center gap-2">
							<AlertTriangle size={16} style="color: var(--warn);" />
							<h3 class="text-xs font-semibold" style="color: var(--text-primary);">
								Mail Server OS Daemons Required (Postfix / Dovecot / OpenDKIM)
							</h3>
						</div>
						<p class="text-xs leading-relaxed" style="color: var(--text-secondary);">
							The vPanel Mail plugin is active, but one or more Linux mail daemons are not installed or listening yet. Sending/receiving email will fail until you provision the mail stack on this VPS.
						</p>
						<div class="flex flex-wrap items-center gap-1.5 pt-0.5">
							<Badge
								tone={mailHealth.postfixInstalled && mailHealth.smtpSubmissionActive !== false
									? 'ok'
									: 'danger'}
								dot
							>
								Postfix SMTP :587 {mailHealth.postfixInstalled && mailHealth.smtpSubmissionActive !== false ? 'Ready' : 'Not Listening'}
							</Badge>
							<Badge
								tone={mailHealth.dovecotInstalled && mailHealth.imapActive !== false
									? 'ok'
									: 'danger'}
								dot
							>
								Dovecot IMAP :993 {mailHealth.dovecotInstalled && mailHealth.imapActive !== false ? 'Ready' : 'Not Listening'}
							</Badge>
							<Badge
								tone={mailHealth.opendkimInstalled && mailHealth.dkimMilterActive
									? 'ok'
									: 'warn'}
								dot
							>
								OpenDKIM :8891 {mailHealth.opendkimInstalled && mailHealth.dkimMilterActive ? 'Active' : 'Missing'}
							</Badge>
						</div>
					</div>

					<div class="flex flex-wrap items-center gap-2 shrink-0">
						<a href="/terminal" class="vp-btn vp-btn-secondary text-xs">
							<Terminal size={12} />
							Open Web Terminal
						</a>
						<button
							type="button"
							class="vp-btn vp-btn-secondary text-xs"
							disabled={checkingHealth}
							onclick={() => void refreshMailHealth()}
						>
							<RefreshCw size={12} class={checkingHealth ? 'animate-spin' : ''} />
							{checkingHealth ? 'Checking...' : 'Re-Check Daemons'}
						</button>
					</div>
				</div>

				<div class="flex flex-col gap-2 sm:flex-row sm:items-center">
					<code
						class="flex-1 overflow-x-auto rounded-lg border px-3 py-2 font-mono text-[11px]"
						style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
					>
						{mailSetupCommand}
					</code>
					<button
						type="button"
						class="vp-btn vp-btn-primary shrink-0 text-xs"
						onclick={() => void copyMailSetupCommand()}
					>
						<Copy size={13} />
						Copy 1-Line Setup
					</button>
				</div>
			</section>
		{/if}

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
