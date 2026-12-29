<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Activity, HardDrive, KeyRound, Zap } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/redis-cache',
			label: 'Overview & Memory',
			icon: Zap,
			isMatch: (p) => p === '/plugins/redis-cache'
		},
		{
			href: '/plugins/redis-cache/acl',
			label: 'ACL Users',
			icon: KeyRound,
			badge: panelStore.redis.aclUsers.length,
			isMatch: (p) => p.startsWith('/plugins/redis-cache/acl')
		},
		{
			href: '/plugins/redis-cache/persistence',
			label: 'Persistence',
			icon: HardDrive,
			isMatch: (p) => p.startsWith('/plugins/redis-cache/persistence')
		},
		{
			href: '/plugins/redis-cache/slowlog',
			label: 'Slowlog',
			icon: Activity,
			badge: panelStore.redis.slowlog.length,
			badgeTone: panelStore.redis.slowlog.some((s) => s.durationMs >= 20) ? 'warn' : 'neutral',
			isMatch: (p) => p.startsWith('/plugins/redis-cache/slowlog')
		}
	]);
</script>

<PluginShell
	pluginId="redis-cache"
	stackLabel={`Redis ${panelStore.redis.version} • ACL • Memory Guard`}
	navAriaLabel="Redis Cache sections"
	{navItems}
>
	{@render children()}
</PluginShell>
