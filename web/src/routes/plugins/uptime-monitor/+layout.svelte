<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { uptimeStore } from '#lib/stores/uptime.svelte';
	import { Activity, BellRing } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	$effect(() => {
		const isLive = panelStore.backendMode === 'live' && panelStore.liveApiBase !== null;
		const srv = panelStore.activeServerId;
		if (isLive && srv) {
			void uptimeStore.load();
		}
	});

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/uptime-monitor',
			label: 'Endpoint Monitors',
			icon: Activity,
			badge: uptimeStore.state.summary.total,
			badgeTone: uptimeStore.state.summary.down > 0 ? 'warn' : 'accent',
			isMatch: (p) => p === '/plugins/uptime-monitor'
		},
		{
			href: '/plugins/uptime-monitor/alerts',
			label: 'Incidents & Alerts',
			icon: BellRing,
			badge: uptimeStore.state.incidents.length,
			badgeTone: uptimeStore.state.summary.down > 0 ? 'warn' : 'neutral',
			isMatch: (p) => p.startsWith('/plugins/uptime-monitor/alerts')
		}
	]);
</script>

<PluginShell
	pluginId="uptime-monitor"
	stackLabel={`Uptime Monitor • ${uptimeStore.state.summary.up}/${uptimeStore.state.summary.total} Up • ${uptimeStore.state.summary.overallUptime24h}% (24h)`}
	navAriaLabel="Uptime Monitor sections"
	{navItems}
>
	{@render children()}
</PluginShell>
