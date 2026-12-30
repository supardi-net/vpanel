<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Database, SlidersHorizontal, Table2, Users } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/mariadb-db',
			label: 'Databases',
			icon: Database,
			badge: panelStore.mariadb.databases.length,
			isMatch: (p) => p === '/plugins/mariadb-db'
		},
		{
			href: '/plugins/mariadb-db/browser',
			label: 'Table Browser & SQL',
			icon: Table2,
			isMatch: (p) => p.startsWith('/plugins/mariadb-db/browser')
		},
		{
			href: '/plugins/mariadb-db/users',
			label: 'Users & Grants',
			icon: Users,
			badge: panelStore.mariadb.users.length,
			isMatch: (p) => p.startsWith('/plugins/mariadb-db/users')
		},
		{
			href: '/plugins/mariadb-db/tuning',
			label: 'InnoDB & Slowlog',
			icon: SlidersHorizontal,
			badge: panelStore.mariadb.slowQueries.length,
			isMatch: (p) => p.startsWith('/plugins/mariadb-db/tuning')
		}
	]);
</script>

<PluginShell
	pluginId="mariadb-db"
	stackLabel={`${panelStore.mariadb.version} • InnoDB ${panelStore.mariadb.innodbBufferPoolMb} MB • ${panelStore.mariadb.bindLocalhostOnly ? '127.0.0.1 Locked' : 'Public'}`}
	navAriaLabel="MariaDB navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
