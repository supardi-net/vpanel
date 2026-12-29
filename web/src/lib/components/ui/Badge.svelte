<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		tone?: 'ok' | 'warn' | 'danger' | 'info' | 'neutral' | 'accent';
		dot?: boolean;
		children: Snippet;
	}

	let { tone = 'neutral', dot = false, children }: Props = $props();

	const toneStyles: Record<NonNullable<Props['tone']>, string> = {
		ok: 'background: var(--ok-soft); color: var(--ok);',
		warn: 'background: var(--warn-soft); color: var(--warn);',
		danger: 'background: var(--danger-soft); color: var(--danger);',
		info: 'background: var(--info-soft); color: var(--info);',
		accent: 'background: var(--accent-soft); color: var(--accent);',
		neutral: 'background: var(--bg-surface-subtle); color: var(--text-secondary);'
	};
</script>

<span
	class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium whitespace-nowrap"
	style={toneStyles[tone]}
>
	{#if dot}
		<span class="size-1.5 rounded-full bg-current"></span>
	{/if}
	{@render children()}
</span>
