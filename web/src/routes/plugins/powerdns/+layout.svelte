<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Globe, ShieldCheck, SlidersHorizontal } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/powerdns',
			label: 'DNS Zones',
			icon: Globe,
			badge: panelStore.powerdns.zones.length,
			isMatch: (p) => p === '/plugins/powerdns' || p.startsWith('/plugins/powerdns/zones')
		},
		{
			href: '/plugins/powerdns/dnssec',
			label: 'DNSSEC',
			icon: ShieldCheck,
			isMatch: (p) => p === '/plugins/powerdns/dnssec'
		},
		{
			href: '/plugins/powerdns/settings',
			label: 'Nameservers & AXFR',
			icon: SlidersHorizontal,
			isMatch: (p) => p === '/plugins/powerdns/settings'
		}
	]);
</script>

<PluginShell
	pluginId="powerdns"
	stackLabel="PowerDNS Authoritative · DNSSEC {panelStore.powerdns.config.dnssecAlgorithm} · SQLite3"
	navAriaLabel="PowerDNS navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
