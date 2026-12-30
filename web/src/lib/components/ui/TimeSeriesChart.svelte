<script lang="ts">
	export interface TimeSeriesLine {
		id: string;
		label: string;
		color: string;
		values: number[];
		fill?: boolean;
	}

	interface Props {
		labels: string[];
		series: TimeSeriesLine[];
		unit?: string;
		max?: number;
		height?: number;
		ariaLabel?: string;
	}

	let {
		labels,
		series,
		unit = '%',
		max,
		height = 220,
		ariaLabel = 'Historical metrics chart'
	}: Props = $props();

	const uid = $props.id();
	const vbWidth = 760;
	const vbHeight = 220;
	const padLeft = 46;
	const padRight = 14;
	const padTop = 14;
	const padBottom = 28;
	const plotW = vbWidth - padLeft - padRight;
	const plotH = vbHeight - padTop - padBottom;

	let hoveredIdx = $state<number | null>(null);

	const computedMax = $derived.by(() => {
		const all = series.flatMap((s) => s.values);
		const peak = all.length ? Math.max(...all, 0) : 0;
		if (max !== undefined) return Math.max(max, peak);
		if (peak <= 1) return 1;
		if (peak <= 10) return Math.ceil(peak / 2) * 2;
		return Math.ceil((peak * 1.15) / 5) * 5;
	});

	const yTicks = $derived.by(() => {
		const m = computedMax;
		return [0, 0.25, 0.5, 0.75, 1].map((ratio) => {
			const val = m * (1 - ratio);
			const y = padTop + plotH * ratio;
			return {
				y: Number(y.toFixed(1)),
				label: val >= 10 ? Math.round(val).toString() : val.toFixed(1)
			};
		});
	});

	function xFor(idx: number, total: number): number {
		if (total <= 1) return padLeft + plotW / 2;
		return padLeft + (idx / (total - 1)) * plotW;
	}

	function yFor(val: number): number {
		const clamped = Math.max(0, Math.min(computedMax, val));
		return padTop + plotH - (clamped / computedMax) * plotH;
	}

	const paths = $derived.by(() => {
		const n = labels.length;
		return series.map((s) => {
			if (!n || !s.values.length) {
				return { ...s, line: '', area: '', pts: [] as Array<{ x: number; y: number; v: number }> };
			}
			const pts = s.values.map((v, idx) => ({
				x: Number(xFor(idx, n).toFixed(1)),
				y: Number(yFor(v).toFixed(1)),
				v
			}));
			const line =
				pts.length === 1
					? `M${padLeft},${pts[0].y} L${padLeft + plotW},${pts[0].y}`
					: pts.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x},${p.y}`).join(' ');
			const firstX = pts.length === 1 ? padLeft : pts[0].x;
			const lastX = pts.length === 1 ? padLeft + plotW : pts[pts.length - 1].x;
			const bottomY = padTop + plotH;
			const area = `${line} L${lastX},${bottomY} L${firstX},${bottomY} Z`;
			return { ...s, line, area, pts };
		});
	});

	const xTickIndices = $derived.by(() => {
		const n = labels.length;
		if (n === 0) return [] as number[];
		if (n <= 5) return Array.from({ length: n }, (_, i) => i);
		const ticks = new Set<number>([0, Math.floor((n - 1) * 0.25), Math.floor((n - 1) * 0.5), Math.floor((n - 1) * 0.75), n - 1]);
		return Array.from(ticks).sort((a, b) => a - b);
	});

	const hoveredX = $derived(
		hoveredIdx !== null && labels.length > 0 ? xFor(hoveredIdx, labels.length) : null
	);

	function activeValue(s: TimeSeriesLine): number | undefined {
		if (hoveredIdx !== null && s.values[hoveredIdx] !== undefined) {
			return s.values[hoveredIdx];
		}
		return s.values[s.values.length - 1];
	}

	function handlePointerMove(e: PointerEvent) {
		const n = labels.length;
		if (n === 0) return;
		const el = e.currentTarget as SVGSVGElement;
		const rect = el.getBoundingClientRect();
		const relX = ((e.clientX - rect.left) / rect.width) * vbWidth;
		const ratio = Math.max(0, Math.min(1, (relX - padLeft) / plotW));
		hoveredIdx = Math.round(ratio * (n - 1));
	}
</script>

<div class="space-y-2">
	<!-- Legend & Active Point Readout -->
	<div class="flex flex-wrap items-center justify-between gap-2 text-xs">
		<div class="flex flex-wrap items-center gap-3">
			{#each series as s (s.id)}
				<span class="inline-flex items-center gap-1.5">
					<span class="size-2.5 rounded-full" style="background: {s.color};"></span>
					<span style="color: var(--text-secondary);">{s.label}</span>
					{#if activeValue(s) !== undefined}
						<span class="font-mono font-semibold" style="color: var(--text-primary);">
							{(activeValue(s) ?? 0).toFixed(unit === '%' ? 1 : 2)}{unit === '%' ? '%' : ` ${unit}`}
						</span>
					{/if}
				</span>
			{/each}
		</div>
		<span class="font-mono text-[11px]" style="color: var(--text-muted);">
			{#if hoveredIdx !== null && labels[hoveredIdx]}
				{labels[hoveredIdx]}
			{:else if labels.length > 0}
				Latest: {labels[labels.length - 1]}
			{/if}
		</span>
	</div>

	<div class="relative w-full overflow-hidden rounded-lg border p-1" style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);">
		<svg
			viewBox="0 0 {vbWidth} {vbHeight}"
			class="block w-full select-none"
			style="height: {height}px;"
			role="img"
			aria-label={ariaLabel}
			onpointermove={handlePointerMove}
			onpointerleave={() => (hoveredIdx = null)}
		>
			<defs>
				{#each paths as s (s.id)}
					<linearGradient id="{uid}-{s.id}" x1="0" y1="0" x2="0" y2="1">
						<stop offset="0%" stop-color={s.color} stop-opacity="0.24" />
						<stop offset="100%" stop-color={s.color} stop-opacity="0.01" />
					</linearGradient>
				{/each}
			</defs>

			<!-- Y gridlines & labels -->
			{#each yTicks as tick (tick.y)}
				<line
					x1={padLeft}
					y1={tick.y}
					x2={vbWidth - padRight}
					y2={tick.y}
					stroke="var(--border-subtle)"
					stroke-dasharray="3 3"
					stroke-width="1"
				/>
				<text
					x={padLeft - 6}
					y={tick.y + 3.5}
					text-anchor="end"
					font-size="10"
					font-family="ui-monospace, monospace"
					fill="var(--text-muted)"
				>
					{tick.label}{unit === '%' ? '%' : ''}
				</text>
			{/each}

			<!-- Series area + line -->
			{#each paths as s (s.id)}
				{#if s.fill !== false && s.area}
					<path d={s.area} fill="url(#{uid}-{s.id})" />
				{/if}
				{#if s.line}
					<path
						d={s.line}
						fill="none"
						stroke={s.color}
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
					/>
				{/if}
			{/each}

			<!-- Hover crosshair & dots -->
			{#if hoveredIdx !== null && hoveredX !== null}
				<line
					x1={hoveredX}
					y1={padTop}
					x2={hoveredX}
					y2={padTop + plotH}
					stroke="var(--border-strong)"
					stroke-width="1"
					stroke-dasharray="3 3"
				/>
				{#each paths as s (s.id)}
					{#if s.pts[hoveredIdx]}
						<circle
							cx={s.pts[hoveredIdx].x}
							cy={s.pts[hoveredIdx].y}
							r="4"
							fill={s.color}
							stroke="var(--bg-surface)"
							stroke-width="1.5"
						/>
					{/if}
				{/each}
			{/if}

			<!-- X-axis labels -->
			{#each xTickIndices as idx (idx)}
				<text
					x={xFor(idx, labels.length)}
					y={vbHeight - 8}
					text-anchor={idx === 0 ? 'start' : idx === labels.length - 1 ? 'end' : 'middle'}
					font-size="10"
					font-family="ui-monospace, monospace"
					fill="var(--text-muted)"
				>
					{labels[idx]}
				</text>
			{/each}
		</svg>
	</div>
</div>
