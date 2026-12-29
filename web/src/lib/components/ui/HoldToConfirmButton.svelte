<script lang="ts">
	import { t } from '#lib/i18n/index.svelte';
	import { Check, Fingerprint } from '@lucide/svelte';

	interface Props {
		label: string;
		durationMs?: number;
		tone?: 'danger' | 'warn';
		disabled?: boolean;
		class?: string;
		onconfirm: () => void;
		onshortpress?: () => void;
	}

	let {
		label,
		durationMs = 1800,
		tone = 'danger',
		disabled = false,
		class: className = '',
		onconfirm,
		onshortpress
	}: Props = $props();

	let holding = $state(false);
	let progress = $state(0); // 0..1
	let completed = $state(false);
	let rafId: number | null = null;
	let startTime = 0;

	const remainingSec = $derived(
		Math.max(0.1, ((1 - progress) * durationMs) / 1000).toFixed(1)
	);
	const totalSec = $derived((durationMs / 1000).toFixed(1));

	function stopLoop(wasManualRelease: boolean) {
		if (rafId !== null) {
			cancelAnimationFrame(rafId);
			rafId = null;
		}
		const elapsed = startTime ? performance.now() - startTime : 0;
		const wasHolding = holding;
		holding = false;
		if (!completed) {
			progress = 0;
			if (wasManualRelease && wasHolding && elapsed < Math.min(350, durationMs * 0.4)) {
				onshortpress?.();
			}
		}
		startTime = 0;
	}

	function tick(now: number) {
		if (!holding || completed) return;
		const elapsed = now - startTime;
		const next = Math.min(1, elapsed / durationMs);
		progress = next;
		if (next >= 1) {
			completed = true;
			holding = false;
			rafId = null;
			onconfirm();
			return;
		}
		rafId = requestAnimationFrame(tick);
	}

	function startHold() {
		if (disabled || holding || completed) return;
		holding = true;
		progress = 0;
		startTime = performance.now();
		rafId = requestAnimationFrame(tick);
	}

	function handlePointerDown(e: PointerEvent) {
		// Only react to primary mouse button or touch/pen contact
		if (e.pointerType === 'mouse' && e.button !== 0) return;
		startHold();
	}

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === ' ' || e.key === 'Enter') {
			e.preventDefault();
			if (!e.repeat) startHold();
		}
	}

	function handleKeyUp(e: KeyboardEvent) {
		if (e.key === ' ' || e.key === 'Enter') {
			e.preventDefault();
			stopLoop(true);
		}
	}

	$effect(() => {
		return () => {
			if (rafId !== null) cancelAnimationFrame(rafId);
		};
	});
</script>

<button
	type="button"
	{disabled}
	class={[
		'vp-hold-btn',
		tone === 'warn' ? 'vp-hold-btn-warn' : 'vp-hold-btn-danger',
		holding && 'is-holding',
		completed && 'is-completed',
		className
	]}
	aria-label="{label} — {t('confirm.holdAriaHint', { sec: totalSec })}"
	onpointerdown={handlePointerDown}
	onpointerup={() => stopLoop(true)}
	onpointerleave={() => stopLoop(false)}
	onpointercancel={() => stopLoop(false)}
	onkeydown={handleKeyDown}
	onkeyup={handleKeyUp}
	onblur={() => stopLoop(false)}
	oncontextmenu={(e) => e.preventDefault()}
>
	<span
		class="vp-hold-fill"
		aria-hidden="true"
		style="transform: scaleX({progress});"
	></span>

	<span class="relative z-10 inline-flex items-center justify-center gap-2">
		{#if completed}
			<Check size={14} aria-hidden="true" />
			<span>{t('confirm.confirmed')}</span>
		{:else if holding}
			<Fingerprint size={14} aria-hidden="true" />
			<span>{t('confirm.keepHolding', { sec: remainingSec })}</span>
		{:else}
			<Fingerprint size={14} aria-hidden="true" />
			<span>{label}</span>
			<span class="vp-hold-duration font-mono text-[11px] opacity-80">{totalSec}s</span>
		{/if}
	</span>
</button>
