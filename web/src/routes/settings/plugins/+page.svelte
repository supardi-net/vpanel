<script lang="ts">
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Save } from '@lucide/svelte';

	let registryUrl = $state(panelStore.settings.registryUrl);
	let registryChannel = $state(panelStore.settings.registryChannel);
	let autoVerifySignatures = $state(panelStore.settings.autoVerifySignatures);
	let autoCleanPluginCache = $state(panelStore.settings.autoCleanPluginCache);

	$effect(() => {
		registryUrl = panelStore.settings.registryUrl;
		registryChannel = panelStore.settings.registryChannel;
		autoVerifySignatures = panelStore.settings.autoVerifySignatures;
		autoCleanPluginCache = panelStore.settings.autoCleanPluginCache;
	});

	function handleSave(e: SubmitEvent) {
		e.preventDefault();
		panelStore.updateSettings({
			registryUrl: registryUrl.trim(),
			registryChannel,
			autoVerifySignatures,
			autoCleanPluginCache
		});
	}
</script>

<form onsubmit={handleSave} class="vp-card space-y-5 p-5">
	<div>
		<h3 class="text-sm font-semibold">{t('settings.tabPlugins')}</h3>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			{t('settings.hostRegistryDesc')}
		</p>
	</div>

	<div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
		<label class="block space-y-1.5 text-xs font-medium sm:col-span-2">
			<span>{t('settings.registryUrl')}</span>
			<input type="url" bind:value={registryUrl} class="vp-input w-full font-mono text-xs" />
		</label>
		<label class="block space-y-1.5 text-xs font-medium">
			<span>{t('settings.releaseChannel')}</span>
			<select bind:value={registryChannel} class="vp-input w-full">
				<option value="stable">Stable</option>
				<option value="beta">Beta</option>
			</select>
		</label>
	</div>

	<div class="space-y-2.5 border-t pt-4" style="border-color: var(--border-subtle);">
		<label class="flex items-start gap-2.5 text-xs">
			<input
				type="checkbox"
				bind:checked={autoVerifySignatures}
				class="mt-0.5 size-4 accent-indigo-500"
			/>
			<span>
				<strong class="block font-medium">{t('settings.verifyEd25519')}</strong>
				<span style="color: var(--text-secondary);">
					{t('settings.verifyEd25519Desc')}
				</span>
			</span>
		</label>

		<label class="flex items-start gap-2.5 text-xs">
			<input
				type="checkbox"
				bind:checked={autoCleanPluginCache}
				class="mt-0.5 size-4 accent-indigo-500"
			/>
			<span>
				<strong class="block font-medium">{t('settings.cleanCache')}</strong>
				<span style="color: var(--text-secondary);">
					{t('settings.cleanCacheDesc')}
				</span>
			</span>
		</label>
	</div>

	<div class="flex justify-end pt-2">
		<button type="submit" class="vp-btn vp-btn-primary">
			<Save size={14} />
			{t('settings.saveSettings')}
		</button>
	</div>
</form>
