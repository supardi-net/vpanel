<script lang="ts">
	import DbTableBrowser from '#lib/components/plugins/DbTableBrowser.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';

	const dbNames = $derived(panelStore.mariadb.databases.map((d) => d.name));
</script>

<DbTableBrowser
	pluginId="mariadb-db"
	engineLabel="MariaDB / MySQL"
	databases={dbNames}
/>
