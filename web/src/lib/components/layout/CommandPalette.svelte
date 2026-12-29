<script lang="ts">
	import { goto } from '$app/navigation';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import {
		Command,
		Lock,
		Puzzle,
		ScrollText,
		Search,
		Server,
		ShieldCheck,
		Sun,
		Terminal,
		Zap
	} from '@lucide/svelte';

	interface Props {
		open: boolean;
		onclose: () => void;
	}

	interface PaletteItem {
		id: string;
		group: 'Navigation' | 'Active Plugins' | 'Switch Server' | 'Quick Actions';
		label: string;
		hint?: string;
		keywords: string;
		run: () => void | Promise<void>;
	}

	let { open, onclose }: Props = $props();
	let dialogEl = $state<HTMLDialogElement | null>(null);
	let query = $state('');
	let selectedIndex = $state(0);

	$effect(() => {
		if (!dialogEl) return;
		if (open) {
			query = '';
			selectedIndex = 0;
			if (!dialogEl.open) dialogEl.showModal();
		} else if (dialogEl.open) {
			dialogEl.close();
		}
	});

	const allItems = $derived.by<PaletteItem[]>(() => {
		const navItems: PaletteItem[] = [
			{ id: 'nav-home', group: 'Navigation', label: 'Overview Dashboard', hint: '/', keywords: 'home dashboard overview', run: () => goto('/') },
			{ id: 'nav-servers', group: 'Navigation', label: 'Multi-Server Fleet', hint: '/servers', keywords: 'servers vps nodes cluster', run: () => goto('/servers') },
			{ id: 'nav-plugins', group: 'Navigation', label: 'Plugin Store & Updates', hint: '/plugins', keywords: 'plugins marketplace install update', run: () => goto('/plugins') },
			{ id: 'nav-security', group: 'Navigation', label: 'Security Center & CIS Audit', hint: '/security', keywords: 'security audit cis owasp hardening 2fa', run: () => goto('/security') },
			{ id: 'nav-audit', group: 'Navigation', label: 'Global Audit Logs', hint: '/audit', keywords: 'audit logs compliance export', run: () => goto('/audit') },
			{ id: 'nav-terminal', group: 'Navigation', label: 'Web Terminal', hint: '/terminal', keywords: 'terminal ssh shell console', run: () => goto('/terminal') },
			{ id: 'nav-services', group: 'Navigation', label: 'Services & OS CVE Updates', hint: '/services', keywords: 'services systemd apt os updates', run: () => goto('/services') },
			{ id: 'nav-files', group: 'Navigation', label: 'File Manager', hint: '/files', keywords: 'files chmod permissions editor', run: () => goto('/files') },
			{ id: 'nav-cron', group: 'Navigation', label: 'Cron Jobs & Execution Logs', hint: '/cron', keywords: 'cron schedule tasks', run: () => goto('/cron') },
			{ id: 'nav-users', group: 'Navigation', label: 'Users, SSH Keys & API Tokens', hint: '/users', keywords: 'users ssh sessions tokens rbac', run: () => goto('/users') },
			{ id: 'nav-firewall', group: 'Navigation', label: 'Firewall Rules', hint: '/firewall', keywords: 'firewall ufw nftables ports', run: () => goto('/firewall') },
			{ id: 'nav-alerts', group: 'Navigation', label: 'Alert Channels (Telegram, WhatsApp, Discord)', hint: '/settings/notifications', keywords: 'alerts notifications telegram whatsapp wa discord slack webhook', run: () => goto('/settings/notifications') },
			{ id: 'nav-webhooks', group: 'Navigation', label: 'Deploy Webhooks (GitHub Actions / CI)', hint: '/settings/webhooks', keywords: 'webhooks github actions gitlab ci deploy auto', run: () => goto('/settings/webhooks') },
			{ id: 'nav-settings', group: 'Navigation', label: 'Settings', hint: '/settings/general', keywords: 'settings language theme registry', run: () => goto('/settings/general') }
		];

		const pluginItems: PaletteItem[] = panelStore.activePlugins.map((p) => ({
			id: `plug-${p.id}`,
			group: 'Active Plugins',
			label: p.name,
			hint: `/plugins/${p.id}`,
			keywords: `${p.id} ${p.name} ${p.shortName} ${p.category}`,
			run: () => goto(`/plugins/${p.id}`)
		}));

		const serverItems: PaletteItem[] = panelStore.servers.map((s) => ({
			id: `srv-${s.id}`,
			group: 'Switch Server',
			label: s.name,
			hint: s.system.ipv4,
			keywords: `server switch ${s.name} ${s.system.hostname} ${s.system.ipv4}`,
			run: () => panelStore.selectServer(s.id)
		}));

		const actionItems: PaletteItem[] = [
			{
				id: 'act-scan',
				group: 'Quick Actions',
				label: 'Run Live Security Audit Scan',
				hint: `${panelStore.securityAudit.score}/100`,
				keywords: 'scan security cis audit',
				run: () => {
					panelStore.runSecurityAuditScan();
					return goto('/security');
				}
			},
			{
				id: 'act-theme',
				group: 'Quick Actions',
				label: 'Toggle Light / Dark Theme',
				hint: themeStore.resolved,
				keywords: 'theme dark light color scheme',
				run: () => themeStore.toggleQuick()
			},
			{
				id: 'act-lock',
				group: 'Quick Actions',
				label: 'Sign Out / Admin Login Screen (2FA & Passkey)',
				hint: '/login',
				keywords: 'login logout sign out lock passkey 2fa',
				run: () => {
					panelStore.logoutAdmin();
					return goto('/login');
				}
			},
			{
				id: 'act-portal',
				group: 'Quick Actions',
				label: 'Open Customer Hosting Portal Login (cPanel Mode)',
				hint: '/portal/login',
				keywords: 'customer portal hosting cpanel login tenant',
				run: () => goto('/portal/login')
			}
		];

		return [...navItems, ...pluginItems, ...serverItems, ...actionItems];
	});

	const filtered = $derived.by(() => {
		const q = query.trim().toLowerCase();
		if (!q) return allItems.slice(0, 12);
		return allItems
			.filter(
				(item) =>
					item.label.toLowerCase().includes(q) ||
					item.keywords.toLowerCase().includes(q) ||
					(item.hint?.toLowerCase().includes(q) ?? false)
			)
			.slice(0, 14);
	});

	$effect(() => {
		if (selectedIndex >= filtered.length) selectedIndex = 0;
	});

	async function execute(item: PaletteItem) {
		onclose();
		await item.run();
	}

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'ArrowDown') {
			e.preventDefault();
			selectedIndex = filtered.length ? (selectedIndex + 1) % filtered.length : 0;
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			selectedIndex = filtered.length ? (selectedIndex - 1 + filtered.length) % filtered.length : 0;
		} else if (e.key === 'Enter' && filtered[selectedIndex]) {
			e.preventDefault();
			void execute(filtered[selectedIndex]);
		}
	}

	function handleBackdropClick(e: MouseEvent) {
		if (e.target === dialogEl) onclose();
	}
</script>

<dialog
	bind:this={dialogEl}
	closedby="any"
	aria-label="Command Palette"
	oncancel={(e) => {
		e.preventDefault();
		onclose();
	}}
	onclick={handleBackdropClick}
	class="m-auto mt-20 w-[calc(100%-2rem)] max-w-xl rounded-2xl border p-0 shadow-2xl"
	style="background: var(--bg-surface); border-color: var(--border-strong); color: var(--text-primary);"
>
	<div class="flex items-center gap-2.5 border-b px-4 py-3" style="border-color: var(--border-subtle);">
		<Search size={16} style="color: var(--text-muted);" />
		<!-- svelte-ignore a11y_autofocus -->
		<input
			type="search"
			aria-label="Search commands, routes, plugins, or servers"
			placeholder="Jump to route, plugin, VPS node, or action..."
			class="w-full bg-transparent text-sm outline-none"
			autofocus
			bind:value={query}
			onkeydown={handleKeyDown}
		/>
		<kbd
			class="rounded border px-1.5 py-0.5 font-mono text-[10px]"
			style="border-color: var(--border-subtle); color: var(--text-muted);"
		>
			ESC
		</kbd>
	</div>

	<div class="max-h-96 overflow-y-auto p-2">
		{#if filtered.length === 0}
			<p class="py-8 text-center text-xs" style="color: var(--text-muted);">
				No matching commands or routes.
			</p>
		{:else}
			<ul role="listbox" aria-label="Command results" class="space-y-0.5">
				{#each filtered as item, idx (item.id)}
					<li role="option" aria-selected={idx === selectedIndex}>
						<button
							type="button"
							class="flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-xs transition-colors"
							style={idx === selectedIndex
								? 'background: var(--accent-soft); color: var(--accent);'
								: 'color: var(--text-primary);'}
							onmouseenter={() => (selectedIndex = idx)}
							onclick={() => void execute(item)}
						>
							<span class="flex items-center gap-2.5 min-w-0">
								{#if item.group === 'Active Plugins'}
									<Puzzle size={14} />
								{:else if item.group === 'Switch Server'}
									<Server size={14} />
								{:else if item.id === 'act-scan'}
									<ShieldCheck size={14} />
								{:else if item.id === 'act-theme'}
									<Sun size={14} />
								{:else if item.id === 'act-lock'}
									<Lock size={14} />
								{:else if item.id === 'nav-audit'}
									<ScrollText size={14} />
								{:else if item.id === 'nav-terminal'}
									<Terminal size={14} />
								{:else}
									<Zap size={14} />
								{/if}
								<span class="truncate font-medium">{item.label}</span>
								<span
									class="rounded px-1.5 py-0.5 text-[10px]"
									style="background: var(--bg-surface-subtle); color: var(--text-muted);"
								>
									{item.group}
								</span>
							</span>
							{#if item.hint}
								<span class="font-mono text-[11px] shrink-0" style="color: var(--text-muted);">
									{item.hint}
								</span>
							{/if}
						</button>
					</li>
				{/each}
			</ul>
		{/if}
	</div>

	<div
		class="flex items-center justify-between border-t px-4 py-2 text-[11px]"
		style="border-color: var(--border-subtle); color: var(--text-muted);"
	>
		<span class="inline-flex items-center gap-1">
			<Command size={11} />
			Use ↑↓ and Enter to navigate
		</span>
		<span class="font-mono">{panelStore.system.hostname}</span>
	</div>
</dialog>
