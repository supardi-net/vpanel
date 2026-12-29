<script lang="ts">
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Save } from '@lucide/svelte';

	let hostname = $state(panelStore.settings.hostname);
	let timezone = $state(panelStore.settings.timezone);
	let panelPort = $state(panelStore.settings.panelPort);

	$effect(() => {
		hostname = panelStore.settings.hostname;
		timezone = panelStore.settings.timezone;
		panelPort = panelStore.settings.panelPort;
	});

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateSettings({
			hostname: hostname.trim() || panelStore.settings.hostname,
			timezone,
			panelPort: Number(panelPort) || 8443
		});
	}
</script>

<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
	<div>
		<h3 class="text-sm font-semibold">{t('settings.tabGeneral')}</h3>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			Node: <span class="font-mono font-medium">{panelStore.activeServer.name}</span> ({panelStore
				.system.ipv4})
		</p>
	</div>

	<div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>{t('settings.hostname')}</span>
			<input type="text" bind:value={hostname} class="vp-input w-full font-mono" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>{t('settings.timezone')}</span>
			<select bind:value={timezone} class="vp-input w-full">
				<option value="Asia/Jakarta">Asia/Jakarta (WIB, UTC+7)</option>
				<option value="Asia/Makassar">Asia/Makassar (WITA, UTC+8)</option>
				<option value="Asia/Singapore">Asia/Singapore (UTC+8)</option>
				<option value="Europe/Berlin">Europe/Berlin (CET, UTC+1)</option>
				<option value="UTC">UTC</option>
			</select>
		</label>
	</div>

	<label class="block max-w-[12rem] space-y-1.5 text-xs font-medium">
		<span>{t('settings.panelPort')}</span>
		<input
			type="number"
			min="1024"
			max="65535"
			bind:value={panelPort}
			class="vp-input w-full font-mono"
		/>
	</label>

	<div class="flex justify-end pt-2">
		<button type="submit" class="vp-btn vp-btn-primary">
			<Save size={14} />
			{t('settings.saveSettings')}
		</button>
	</div>
</form>
