<script lang="ts">
	import { goto } from '$app/navigation';

	$effect(() => {
		void goto('/settings/general', { replaceState: true });
	});
</script>
