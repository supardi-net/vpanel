<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Archive, Clock, HardDrive, KeyRound } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/s3-backup',
			label: 'Backup Policies',
			icon: Clock,
			badge: panelStore.backup.policies.length,
			isMatch: (p) => p === '/plugins/s3-backup'
		},
		{
			href: '/plugins/s3-backup/snapshots',
			label: 'Snapshots & Restore',
			icon: Archive,
			badge: panelStore.backup.snapshots.length,
			isMatch: (p) => p === '/plugins/s3-backup/snapshots'
		},
		{
			href: '/plugins/s3-backup/targets',
			label: 'Storage Targets',
			icon: HardDrive,
			badge: panelStore.backup.targets.length,
			isMatch: (p) => p === '/plugins/s3-backup/targets'
		},
		{
			href: '/plugins/s3-backup/vault',
			label: 'Encryption Vault',
			icon: KeyRound,
			isMatch: (p) => p === '/plugins/s3-backup/vault'
		}
	]);
</script>

<PluginShell
	pluginId="s3-backup"
	stackLabel="Restic Incremental · AES-256-GCM Client-Side Encrypted · S3 / R2 / B2"
	navAriaLabel="Cloud backup navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
