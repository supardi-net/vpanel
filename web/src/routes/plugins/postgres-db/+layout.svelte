<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Database, Shield, SlidersHorizontal, Table2, Users } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/postgres-db',
			label: 'Databases',
			icon: Database,
			badge: panelStore.postgres.databases.length,
			isMatch: (p) =>
				p === '/plugins/postgres-db' || p.startsWith('/plugins/postgres-db/databases')
		},
		{
			href: '/plugins/postgres-db/browser',
			label: 'Table Browser & SQL',
			icon: Table2,
			isMatch: (p) => p.startsWith('/plugins/postgres-db/browser')
		},
		{
			href: '/plugins/postgres-db/roles',
			label: 'Roles & Users',
			icon: Users,
			badge: panelStore.postgres.roles.length,
			isMatch: (p) => p === '/plugins/postgres-db/roles'
		},
		{
			href: '/plugins/postgres-db/security',
			label: 'Access & pg_hba',
			icon: Shield,
			isMatch: (p) => p === '/plugins/postgres-db/security'
		},
		{
			href: '/plugins/postgres-db/tuning',
			label: 'Auto-Tuning',
			icon: SlidersHorizontal,
			isMatch: (p) => p === '/plugins/postgres-db/tuning'
		}
	]);
</script>

<PluginShell
	pluginId="postgres-db"
	stackLabel="PostgreSQL {panelStore.postgres.version} · SCRAM-SHA-256 · TLS · Auto-Tuned"
	navAriaLabel="PostgreSQL navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
