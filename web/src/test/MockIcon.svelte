<script lang="ts">
	let { size = 16, class: className = '' }: { size?: number; class?: string; [key: string]: unknown } =
		$props();
</script>

<svg width={size} height={size} class={className} aria-hidden="true"></svg>
