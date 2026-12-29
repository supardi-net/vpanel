<script lang="ts">
	import PluginShell, { type PluginNavItem } from '#lib/components/plugins/PluginShell.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Box, HardDrive, Layers, Shield } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const unusedCount = $derived(
		panelStore.docker.images.filter((i) => !i.inUse).length +
			panelStore.docker.volumes.filter((v) => !v.inUse).length
	);

	const navItems = $derived<PluginNavItem[]>([
		{
			href: '/plugins/docker-engine',
			label: 'Containers',
			icon: Box,
			badge: panelStore.docker.containers.length,
			isMatch: (p) =>
				p === '/plugins/docker-engine' || p.startsWith('/plugins/docker-engine/containers')
		},
		{
			href: '/plugins/docker-engine/stacks',
			label: 'Compose Stacks',
			icon: Layers,
			badge: panelStore.docker.stacks.length,
			isMatch: (p) => p === '/plugins/docker-engine/stacks'
		},
		{
			href: '/plugins/docker-engine/images',
			label: 'Images & Volumes',
			icon: HardDrive,
			badge: unusedCount > 0 ? `${unusedCount} unused` : undefined,
			badgeTone: 'warn',
			isMatch: (p) => p === '/plugins/docker-engine/images'
		},
		{
			href: '/plugins/docker-engine/security',
			label: 'Daemon Hardening',
			icon: Shield,
			isMatch: (p) => p === '/plugins/docker-engine/security'
		}
	]);
</script>

<PluginShell
	pluginId="docker-engine"
	stackLabel="Docker {panelStore.docker.engineVersion} · Compose v2 · Rootless/Hardened Ready"
	navAriaLabel="Docker navigation"
	{navItems}
>
	{@render children()}
</PluginShell>
