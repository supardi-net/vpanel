<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import HoldToConfirmButton from '#lib/components/ui/HoldToConfirmButton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { AlertTriangle, ShieldAlert, X } from '@lucide/svelte';

	let dialogEl: HTMLDialogElement | undefined = $state();
	let cancelBtnEl: HTMLButtonElement | undefined = $state();
	let shortPressHint = $state(false);
	let hintTimer: ReturnType<typeof setTimeout> | null = null;

	const req = $derived(confirmStore.active);
	const titleId = 'vp-confirm-dialog-title';
	const descId = 'vp-confirm-dialog-desc';

	$effect(() => {
		if (!dialogEl) return;
		if (req && !dialogEl.open) {
			shortPressHint = false;
			dialogEl.showModal();
			// Focus the safe Cancel action per WAI-ARIA / Modern Web Guidance destructive dialog best practices
			queueMicrotask(() => cancelBtnEl?.focus());
		} else if (!req && dialogEl.open) {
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
		if (confirmStore.active) {
			confirmStore.resolve(false);
		}
	}

	function triggerShortPressHint() {
		shortPressHint = true;
		if (hintTimer) clearTimeout(hintTimer);
		hintTimer = setTimeout(() => {
			shortPressHint = false;
		}, 2600);
	}

	$effect(() => {
		return () => {
			if (hintTimer) clearTimeout(hintTimer);
		};
	});
</script>

<dialog
	bind:this={dialogEl}
	class="vp-dialog vp-dialog-sm"
	aria-labelledby={titleId}
	aria-describedby={descId}
	{...{ closedby: 'any' } as Record<string, string>}
	onclose={handleClose}
	onpointerdown={handlePointerDown}
	onpointerup={handlePointerUp}
>
	{#if req}
		<div
			class="flex items-start justify-between gap-3 border-b px-5 py-4"
			style="border-color: var(--border-subtle);"
		>
			<div class="flex min-w-0 items-start gap-3">
				<div
					class="mt-0.5 flex size-9 shrink-0 items-center justify-center rounded-xl border"
					style={req.tone === 'warn'
						? 'background: var(--warn-soft); color: var(--warn); border-color: color-mix(in srgb, var(--warn) 30%, transparent);'
						: 'background: var(--danger-soft); color: var(--danger); border-color: color-mix(in srgb, var(--danger) 30%, transparent);'}
				>
					{#if req.mode === 'hold'}
						<ShieldAlert size={18} aria-hidden="true" />
					{:else}
						<AlertTriangle size={18} aria-hidden="true" />
					{/if}
				</div>
				<div class="min-w-0">
					<div class="flex flex-wrap items-center gap-2">
						<h1 id={titleId} class="text-sm font-semibold tracking-tight">{req.title}</h1>
						{#if req.mode === 'hold'}
							<Badge tone={req.tone === 'warn' ? 'warn' : 'danger'}>
								{t('confirm.crucialBadge')}
							</Badge>
						{/if}
					</div>
					<p id={descId} class="mt-1 text-xs leading-relaxed" style="color: var(--text-secondary);">
						{req.description}
					</p>
				</div>
			</div>
			<button
				type="button"
				class="vp-btn vp-btn-ghost -mr-1.5 -mt-1 p-1.5"
				aria-label={t('common.closeDialog')}
				onclick={() => confirmStore.resolve(false)}
			>
				<X size={16} aria-hidden="true" />
			</button>
		</div>

		<div class="space-y-3 px-5 py-4">
			{#if req.target}
				<div
					class="flex items-center justify-between gap-2 rounded-lg border px-3 py-2 font-mono text-xs"
					style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
				>
					<span class="text-[11px] font-sans font-medium" style="color: var(--text-muted);">
						{t('confirm.targetLabel')}
					</span>
					<span class="truncate font-semibold" style="color: var(--text-primary);">{req.target}</span>
				</div>
			{/if}

			{#if req.consequence}
				<div
					class="rounded-lg border px-3 py-2.5 text-xs leading-relaxed"
					style={req.tone === 'warn'
						? 'background: var(--warn-soft); border-color: color-mix(in srgb, var(--warn) 32%, transparent); color: var(--text-primary);'
						: 'background: var(--danger-soft); border-color: color-mix(in srgb, var(--danger) 32%, transparent); color: var(--text-primary);'}
				>
					{req.consequence}
				</div>
			{/if}

			{#if req.mode === 'hold'}
				<p
					class="text-[11px] leading-relaxed"
					role="status"
					aria-live="polite"
					style={shortPressHint ? 'color: var(--danger); font-weight: 500;' : 'color: var(--text-muted);'}
				>
					{#if shortPressHint}
						{t('confirm.holdTooShort', { sec: (req.holdDurationMs / 1000).toFixed(1) })}
					{:else}
						{t('confirm.holdInstruction', { sec: (req.holdDurationMs / 1000).toFixed(1) })}
					{/if}
				</p>
			{/if}
		</div>

		<div
			class="flex flex-wrap items-center justify-end gap-2 border-t px-5 py-3.5"
			style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
		>
			<!-- svelte-ignore a11y_autofocus -->
			<button
				bind:this={cancelBtnEl}
				type="button"
				class="vp-btn vp-btn-secondary"
				autofocus
				onclick={() => confirmStore.resolve(false)}
			>
				{req.cancelLabel ?? t('common.cancel')}
			</button>

			{#key req.id}
				{#if req.mode === 'hold'}
					<HoldToConfirmButton
						label={req.confirmLabel ?? t('confirm.holdDefault')}
						durationMs={req.holdDurationMs}
						tone={req.tone}
						onconfirm={() => confirmStore.resolve(true)}
						onshortpress={triggerShortPressHint}
					/>
				{:else}
					<button
						type="button"
						class={['vp-btn', req.tone === 'warn' ? 'vp-btn-warn' : 'vp-btn-danger']}
						onclick={() => confirmStore.resolve(true)}
					>
						{req.confirmLabel ?? t('common.delete')}
					</button>
				{/if}
			{/key}
		</div>
	{/if}
</dialog>
