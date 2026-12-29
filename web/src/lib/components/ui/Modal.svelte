<script lang="ts">
	import { t } from '#lib/i18n/index.svelte';
	import { X } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		open: boolean;
		title: string;
		subtitle?: string;
		size?: 'md' | 'lg';
		onclose: () => void;
		children: Snippet;
		footer?: Snippet;
	}

	let { open, title, subtitle, size = 'md', onclose, children, footer }: Props = $props();

	let dialogEl: HTMLDialogElement | undefined = $state();
	const titleId = `modal-title-${Math.random().toString(36).slice(2, 9)}`;

	$effect(() => {
		if (!dialogEl) return;
		if (open && !dialogEl.open) {
			dialogEl.showModal();
		} else if (!open && dialogEl.open) {
			dialogEl.close();
		}
	});

	let pressedOutside = false;

	function isOutside(e: PointerEvent, el: HTMLDialogElement): boolean {
		const r = el.getBoundingClientRect();
		return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
	}

	function handlePointerDown(e: PointerEvent) {
		if (!dialogEl || 'closedBy' in HTMLDialogElement.prototype) return;
		pressedOutside = isOutside(e, dialogEl);
	}

	function handlePointerUp(e: PointerEvent) {
		if (!dialogEl || 'closedBy' in HTMLDialogElement.prototype) return;
		if (pressedOutside && isOutside(e, dialogEl)) {
			dialogEl.close();
		}
		pressedOutside = false;
	}

	function handleClose() {
		if (dialogEl) dialogEl.returnValue = '';
		if (open) onclose();
	}
</script>

<dialog
	bind:this={dialogEl}
	class={['vp-dialog', size === 'lg' && 'vp-dialog-lg']}
	aria-labelledby={titleId}
	{...{ closedby: 'any' } as Record<string, string>}
	onclose={handleClose}
	onpointerdown={handlePointerDown}
	onpointerup={handlePointerUp}
>
	<div
		class="flex items-start justify-between gap-4 border-b px-5 py-4"
		style="border-color: var(--border-subtle);"
	>
		<div class="min-w-0">
			<h1 id={titleId} class="text-base font-semibold tracking-tight">{title}</h1>
			{#if subtitle}
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">{subtitle}</p>
			{/if}
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-ghost -mr-1.5 -mt-1 p-1.5"
			aria-label={t('common.closeDialog')}
			onclick={() => dialogEl?.close()}
		>
			<X size={16} />
		</button>
	</div>

	<div class="overflow-y-auto px-5 py-4">
		{@render children()}
	</div>

	{#if footer}
		<div
			class="flex items-center justify-end gap-2 border-t px-5 py-3.5"
			style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
		>
			{@render footer()}
		</div>
	{/if}
</dialog>
