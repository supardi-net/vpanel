<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { gitAppsStore } from '#lib/stores/gitApps.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { GitBranch, KeyRound } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	$effect(() => {
		const isLive = panelStore.backendMode === 'live' && panelStore.liveApiBase !== null;
		const srv = panelStore.activeServerId;
		if (isLive && srv) {
			void gitAppsStore.load();
		}
	});

	const runningCount = $derived(gitAppsStore.state.apps.filter((a) => a.status === 'running').length);

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/git-apps',
			label: 'Applications',
			icon: GitBranch,
			badge: gitAppsStore.state.apps.length,
			badgeTone: 'accent',
			isMatch: (p) => p === '/plugins/git-apps'
		},
		{
			href: '/plugins/git-apps/keys',
			label: 'SSH Deploy Keys',
			icon: KeyRound,
			isMatch: (p) => p.startsWith('/plugins/git-apps/keys')
		}
	]);
</script>

<PluginShell
	pluginId="git-apps"
	stackLabel={`Git Deploy Engine • ${runningCount}/${gitAppsStore.state.apps.length} Running • Ed25519 + HMAC-SHA256`}
	navAriaLabel="Git Deploy & App Manager sections"
	{navItems}
>
	{@render children()}
</PluginShell>
