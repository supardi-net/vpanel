<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { FileText, Shield, ShieldAlert, ShieldCheck } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/fail2ban-shield',
			label: 'Jails & Policy',
			icon: Shield,
			badge: panelStore.fail2ban.jails.filter((j) => j.enabled).length,
			isMatch: (p) => p === '/plugins/fail2ban-shield'
		},
		{
			href: '/plugins/fail2ban-shield/bans',
			label: 'Banned IPs',
			icon: ShieldAlert,
			badge: panelStore.fail2ban.bannedIps.length,
			badgeTone: panelStore.fail2ban.bannedIps.length > 0 ? 'warn' : 'neutral',
			isMatch: (p) => p.startsWith('/plugins/fail2ban-shield/bans')
		},
		{
			href: '/plugins/fail2ban-shield/allowlist',
			label: 'Trusted Allowlist',
			icon: ShieldCheck,
			badge: panelStore.fail2ban.ignoreIps.length,
			isMatch: (p) => p.startsWith('/plugins/fail2ban-shield/allowlist')
		},
		{
			href: '/plugins/fail2ban-shield/logs',
			label: 'Ban Logs',
			icon: FileText,
			isMatch: (p) => p.startsWith('/plugins/fail2ban-shield/logs')
		}
	]);
</script>

<PluginShell
	pluginId="fail2ban-shield"
	stackLabel={`Fail2Ban • ${panelStore.fail2ban.backend} backend • Recidive ${panelStore.fail2ban.recidiveEnabled ? 'ON' : 'OFF'}`}
	navAriaLabel="Fail2Ban Shield sections"
	{navItems}
>
	{@render children()}
</PluginShell>
