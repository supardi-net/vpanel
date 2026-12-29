<script lang="ts">
	import Skeleton from './Skeleton.svelte';

	interface Props {
		variant?: 'dashboard' | 'cards' | 'table';
	}

	let { variant = 'dashboard' }: Props = $props();
</script>

<div role="status" aria-busy="true" aria-label="Loading server data..." class="space-y-6">
	<!-- Top Banner Skeleton -->
	<div class="vp-card p-5">
		<div class="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
			<div class="space-y-2.5">
				<div class="flex items-center gap-2">
					<Skeleton class="h-5 w-16 rounded-full" />
					<Skeleton class="h-4 w-28" />
				</div>
				<Skeleton class="h-6 w-56" />
				<Skeleton class="h-3.5 w-72" />
			</div>
			<div class="flex items-center gap-2">
				<Skeleton class="h-9 w-28 rounded-lg" />
				<Skeleton class="h-9 w-32 rounded-lg" />
			</div>
		</div>
	</div>

	{#if variant === 'dashboard'}
		<!-- 4 Metric Cards -->
		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
			{#each [1, 2, 3, 4] as item (item)}
				<div class="vp-card space-y-4 p-4">
					<div class="flex items-start justify-between">
						<div class="space-y-2">
							<Skeleton class="h-3.5 w-20" />
							<Skeleton class="h-7 w-16" />
						</div>
						<Skeleton class="size-8 rounded-lg" />
					</div>
					<Skeleton class="h-14 w-full rounded-lg" />
					<div class="flex justify-between">
						<Skeleton class="h-3 w-16" />
						<Skeleton class="h-3 w-24" />
					</div>
				</div>
			{/each}
		</div>

		<!-- Plugin Widgets Grid -->
		<div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
			{#each [1, 2, 3] as item (item)}
				<div class="vp-card space-y-4 p-4">
					<div class="flex items-center gap-3">
						<Skeleton class="size-9 rounded-lg" />
						<div class="space-y-1.5">
							<Skeleton class="h-4 w-28" />
							<Skeleton class="h-3 w-20" />
						</div>
					</div>
					<div class="grid grid-cols-2 gap-3 border-t pt-3" style="border-color: var(--border-subtle);">
						<Skeleton class="h-8 w-full" />
						<Skeleton class="h-8 w-full" />
					</div>
				</div>
			{/each}
		</div>
	{:else if variant === 'cards'}
		<!-- Card Grid (Plugins / Servers) -->
		<div class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
			{#each [1, 2, 3, 4, 5, 6] as item (item)}
				<div class="vp-card space-y-4 p-5">
					<div class="flex items-start justify-between">
						<div class="flex items-center gap-3">
							<Skeleton class="size-10 rounded-xl" />
							<div class="space-y-1.5">
								<Skeleton class="h-4 w-32" />
								<Skeleton class="h-3 w-24" />
							</div>
						</div>
						<Skeleton class="h-5 w-16 rounded-full" />
					</div>
					<Skeleton class="h-10 w-full" />
					<div class="flex justify-between border-t pt-3" style="border-color: var(--border-subtle);">
						<Skeleton class="h-7 w-24" />
						<Skeleton class="h-8 w-20 rounded-lg" />
					</div>
				</div>
			{/each}
		</div>
	{:else}
		<!-- Table Rows Skeleton -->
		<div class="vp-card overflow-hidden">
			<div class="border-b px-4 py-3" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
				<Skeleton class="h-4 w-48" />
			</div>
			<div class="divide-y" style="border-color: var(--border-subtle);">
				{#each [1, 2, 3, 4, 5] as row (row)}
					<div class="flex items-center justify-between gap-4 px-4 py-3.5">
						<div class="flex-1 space-y-1.5">
							<Skeleton class="h-4 w-44" />
							<Skeleton class="h-3 w-64" />
						</div>
						<Skeleton class="h-5 w-16 rounded-full" />
						<Skeleton class="h-4 w-24" />
						<Skeleton class="h-7 w-20 rounded-lg" />
					</div>
				{/each}
			</div>
		</div>
	{/if}
</div>
