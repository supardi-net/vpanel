<script lang="ts">
	import type { PluginIconKey } from '#lib/api/types';
	import {
		Activity,
		Archive,
		Box,
		Database,
		GitBranch,
		Globe,
		Layers,
		Mail,
		Network,
		ShieldAlert,
		Users,
		Zap
	} from '@lucide/svelte';

	interface Props {
		icon: PluginIconKey;
		size?: number;
		class?: string;
	}

	let { icon, size = 18, class: className = '' }: Props = $props();
</script>

{#if icon === 'mail'}
	<Mail {size} class={className} />
{:else if icon === 'globe'}
	<Globe {size} class={className} />
{:else if icon === 'database'}
	<Database {size} class={className} />
{:else if icon === 'container'}
	<Box {size} class={className} />
{:else if icon === 'network'}
	<Network {size} class={className} />
{:else if icon === 'archive'}
	<Archive {size} class={className} />
{:else if icon === 'zap'}
	<Zap {size} class={className} />
{:else if icon === 'layers'}
	<Layers {size} class={className} />
{:else if icon === 'users'}
	<Users {size} class={className} />
{:else if icon === 'activity'}
	<Activity {size} class={className} />
{:else if icon === 'git-branch'}
	<GitBranch {size} class={className} />
{:else}
	<ShieldAlert {size} class={className} />
{/if}
