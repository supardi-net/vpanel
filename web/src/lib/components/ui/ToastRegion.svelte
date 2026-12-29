<script lang="ts">
	import { t } from '#lib/i18n/index.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { AlertTriangle, CheckCircle2, Info, X, XCircle } from '@lucide/svelte';
</script>

<!-- Accessible live region fallback when document.ariaNotify is unavailable -->
<div class="sr-only-live" aria-live="polite" aria-atomic="true">
	{toastStore.liveAnnouncement}
</div>

<div
	role="region"
	aria-label={t('common.notificationsLabel')}
	class="pointer-events-none fixed right-4 bottom-4 z-50 flex w-[min(23rem,calc(100vw-2rem))] flex-col gap-2"
>
	{#each toastStore.items as item (item.id)}
		<div
			role="status"
			class="pointer-events-auto flex items-start gap-3 rounded-xl border px-3.5 py-3 text-sm shadow-lg"
			style="background: var(--bg-elevated); border-color: var(--border-strong); box-shadow: var(--shadow-md);"
			onmouseenter={() => toastStore.pauseDismiss(item.id)}
			onmouseleave={() => toastStore.scheduleDismiss(item.id, 3000)}
			onfocusin={() => toastStore.pauseDismiss(item.id)}
			onfocusout={() => toastStore.scheduleDismiss(item.id, 3000)}
		>
			<div class="mt-0.5 shrink-0">
				{#if item.tone === 'ok'}
					<CheckCircle2 size={16} style="color: var(--ok);" />
				{:else if item.tone === 'warn'}
					<AlertTriangle size={16} style="color: var(--warn);" />
				{:else if item.tone === 'danger'}
					<XCircle size={16} style="color: var(--danger);" />
				{:else}
					<Info size={16} style="color: var(--info);" />
				{/if}
			</div>
			<div class="min-w-0 flex-1">
				<p class="font-medium leading-snug">{item.title}</p>
				{#if item.description}
					<p class="mt-0.5 text-xs leading-relaxed" style="color: var(--text-secondary);">
						{item.description}
					</p>
				{/if}
			</div>
			<button
				type="button"
				class="rounded-md p-1 transition-colors hover:opacity-80"
				style="color: var(--text-muted);"
				aria-label={t('common.closeNotification')}
				onclick={() => toastStore.dismiss(item.id)}
			>
				<X size={14} />
			</button>
		</div>
	{/each}
</div>
