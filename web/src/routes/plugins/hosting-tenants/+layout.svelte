<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { KeyRound, Layers, Users } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/hosting-tenants',
			label: 'Customer Accounts',
			icon: Users,
			badge: panelStore.hosting.tenants.length,
			isMatch: (p) =>
				p === '/plugins/hosting-tenants' || p.startsWith('/plugins/hosting-tenants/accounts')
		},
		{
			href: '/plugins/hosting-tenants/packages',
			label: 'Hosting Packages',
			icon: Layers,
			badge: panelStore.hosting.packages.length,
			isMatch: (p) => p.startsWith('/plugins/hosting-tenants/packages')
		},
		{
			href: '/plugins/hosting-tenants/billing',
			label: 'WHMCS / Billing API',
			icon: KeyRound,
			isMatch: (p) => p.startsWith('/plugins/hosting-tenants/billing')
		}
	]);
</script>

<PluginShell
	pluginId="hosting-tenants"
	stackLabel="Multi-Tenant WHM • cgroups v2 CPU/RAM Isolation • Disk Quotas • Billing API"
	navAriaLabel="Hosting Accounts navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
