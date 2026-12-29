<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { RotateCcw } from '@lucide/svelte';
</script>

<section class="vp-card flex flex-col justify-between gap-4 p-5 sm:flex-row sm:items-center">
	<div>
		<div class="flex items-center gap-2">
			<h3 class="text-sm font-semibold">{t('settings.resetTitle')}</h3>
			<Badge tone="info">{t('settings.resetBadge')}</Badge>
		</div>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			{t('settings.resetDesc')}
		</p>
	</div>
	<button
		type="button"
		class="vp-btn vp-btn-danger shrink-0 self-start sm:self-auto"
		onclick={async () => {
			const ok = await confirmStore.ask({
				title: 'Reset All Local Demo State?',
				description:
					'Restores installed plugins, firewall rules, cron jobs, mock files, and custom settings back to factory defaults.',
				consequence: 'All unsaved local changes in this browser session will be permanently cleared.',
				confirmLabel: 'Hold to Reset State',
				mode: 'hold'
			});
			if (ok) panelStore.resetDemoState();
		}}
	>
		<RotateCcw size={14} />
		{t('settings.resetBtn')}
	</button>
</section>
