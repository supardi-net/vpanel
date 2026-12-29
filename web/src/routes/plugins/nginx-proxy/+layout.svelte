<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { FileText, Globe, Lock, Shield } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const expiringCount = $derived(
		panelStore.nginx.sites.filter((s) => s.ssl.enabled && s.ssl.expiresDays <= 21).length
	);

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/nginx-proxy',
			label: 'Sites',
			icon: Globe,
			badge: panelStore.nginx.sites.length,
			isMatch: (p) => p === '/plugins/nginx-proxy' || p.startsWith('/plugins/nginx-proxy/sites')
		},
		{
			href: '/plugins/nginx-proxy/ssl',
			label: 'SSL Certificates',
			icon: Lock,
			badge: expiringCount > 0 ? `${expiringCount} soon` : undefined,
			badgeTone: 'warn',
			isMatch: (p) => p === '/plugins/nginx-proxy/ssl'
		},
		{
			href: '/plugins/nginx-proxy/security',
			label: 'Security & WAF',
			icon: Shield,
			isMatch: (p) => p === '/plugins/nginx-proxy/security'
		},
		{
			href: '/plugins/nginx-proxy/logs',
			label: 'Access & WAF Logs',
			icon: FileText,
			isMatch: (p) => p === '/plugins/nginx-proxy/logs'
		}
	]);
</script>

<PluginShell
	pluginId="nginx-proxy"
	stackLabel="Nginx · HTTP/3 QUIC · Auto-ACME TLS · WAF"
	navAriaLabel="Nginx proxy navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
