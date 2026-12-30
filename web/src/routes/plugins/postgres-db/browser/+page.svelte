<script lang="ts">
	import DbTableBrowser from '#lib/components/plugins/DbTableBrowser.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';

	const dbNames = $derived(panelStore.postgres.databases.map((d) => d.name));
</script>

<DbTableBrowser
	pluginId="postgres-db"
	engineLabel="PostgreSQL"
	databases={dbNames}
/>
