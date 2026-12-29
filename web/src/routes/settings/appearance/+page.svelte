<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { i18n, LOCALES, t } from '#lib/i18n/index.svelte';
	import { themeStore, type ThemePreference } from '#lib/stores/theme.svelte';
	import { Languages, Monitor, Moon, Sun } from '@lucide/svelte';

	const themeOptions: Array<{
		id: ThemePreference;
		icon: typeof Monitor;
	}> = [
		{ id: 'system', icon: Monitor },
		{ id: 'light', icon: Sun },
		{ id: 'dark', icon: Moon }
	];
</script>

<div class="space-y-5">
	<!-- Language (i18n) Selector -->
	<section class="vp-card p-5">
		<div class="flex items-center gap-2">
			<Languages size={16} style="color: var(--accent);" />
			<h3 class="text-sm font-semibold">{t('settings.languageTitle')}</h3>
		</div>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			{t('settings.languageDesc')}
		</p>

		<div class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2" role="radiogroup" aria-label="Language">
			{#each LOCALES as loc (loc.code)}
				<button
					type="button"
					role="radio"
					aria-checked={i18n.locale === loc.code}
					onclick={() => i18n.setLocale(loc.code)}
					class="flex items-center justify-between rounded-xl border p-3.5 text-left transition-colors"
					style={i18n.locale === loc.code
						? 'background: var(--accent-soft); border-color: var(--accent);'
						: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
				>
					<div>
						<p class="text-sm font-semibold">{loc.nativeLabel}</p>
						<p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
							{loc.label} · <span class="font-mono">{loc.code}</span>
						</p>
					</div>
					{#if i18n.locale === loc.code}
						<Badge tone="accent">{t('common.active')}</Badge>
					{/if}
				</button>
			{/each}
		</div>
	</section>

	<!-- Appearance 3-State Control (Modern Web Guidance) -->
	<section class="vp-card p-5">
		<h3 class="text-sm font-semibold">{t('settings.appearanceTitle')}</h3>
		<p class="mt-1 text-xs" style="color: var(--text-secondary);">
			{t('settings.appearanceDesc')}
		</p>

		<div
			class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-3"
			role="radiogroup"
			aria-label="Color scheme"
		>
			{#each themeOptions as opt (opt.id)}
				<button
					type="button"
					role="radio"
					aria-checked={themeStore.preference === opt.id}
					onclick={() => themeStore.setPreference(opt.id)}
					class="flex flex-col items-start gap-2 rounded-xl border p-3.5 text-left transition-colors"
					style={themeStore.preference === opt.id
						? 'background: var(--accent-soft); border-color: var(--accent);'
						: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
				>
					<div class="flex w-full items-center justify-between">
						<opt.icon
							size={16}
							style={themeStore.preference === opt.id
								? 'color: var(--accent);'
								: 'color: var(--text-secondary);'}
						/>
						{#if themeStore.preference === opt.id}
							<Badge tone="accent">{t('common.active')}</Badge>
						{/if}
					</div>
					<div>
						<p class="text-sm font-semibold">
							{opt.id === 'system'
								? t('settings.themeSystem')
								: opt.id === 'light'
									? t('settings.themeLight')
									: t('settings.themeDark')}
						</p>
						<p class="mt-0.5 text-[11px] leading-snug" style="color: var(--text-secondary);">
							{#if opt.id === 'system'}
								{t('settings.themeSystemDesc', {
									scheme:
										themeStore.systemScheme === 'dark'
											? t('settings.schemeDark')
											: t('settings.schemeLight')
								})}
							{:else if opt.id === 'light'}
								{t('settings.themeLightDesc')}
							{:else}
								{t('settings.themeDarkDesc')}
							{/if}
						</p>
					</div>
				</button>
			{/each}
		</div>
	</section>
</div>
