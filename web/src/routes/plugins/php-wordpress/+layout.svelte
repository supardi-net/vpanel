<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Cpu, Globe, Layers } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	const stagingCount = $derived(panelStore.phpWp.sites.filter((s) => Boolean(s.stagingDomain)).length);

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/php-wordpress',
			label: 'WordPress & PHP Sites',
			icon: Globe,
			badge: panelStore.phpWp.sites.length,
			isMatch: (p) => p === '/plugins/php-wordpress'
		},
		{
			href: '/plugins/php-wordpress/runtimes',
			label: 'PHP-FPM Runtimes',
			icon: Cpu,
			badge: panelStore.phpWp.runtimes.filter((r) => r.installed).length,
			isMatch: (p) => p.startsWith('/plugins/php-wordpress/runtimes')
		},
		{
			href: '/plugins/php-wordpress/staging',
			label: 'Staging Clones',
			icon: Layers,
			badge: stagingCount,
			isMatch: (p) => p.startsWith('/plugins/php-wordpress/staging')
		}
	]);
</script>

<PluginShell
	pluginId="php-wordpress"
	stackLabel="PHP 8.2 / 8.3 / 8.4 FPM • WP-CLI • LSCache & FastCGI • Auto-Hardened"
	navAriaLabel="PHP and WordPress navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
