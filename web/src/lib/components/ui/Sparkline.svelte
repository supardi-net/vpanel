<script lang="ts">
	interface Props {
		values: number[];
		max?: number;
		color?: string;
		height?: number;
		label?: string;
	}

	let { values, max = 100, color = 'var(--accent)', height = 56, label = 'Grafik metrik' }: Props =
		$props();

	const width = 260;
	const gradientId = `spark-${Math.random().toString(36).slice(2, 9)}`;

	const geometry = $derived.by(() => {
		if (!values.length) return { line: '', area: '' };
		const safeMax = Math.max(max, ...values, 1);
		const stepX = values.length > 1 ? width / (values.length - 1) : width;
		const pts = values.map((v, idx) => {
			const x = idx * stepX;
			const y = height - 4 - (Math.max(0, v) / safeMax) * (height - 10);
			return [Number(x.toFixed(1)), Number(y.toFixed(1))] as const;
		});

		const line = pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${x},${y}`).join(' ');
		const area = `${line} L${width},${height} L0,${height} Z`;
		return { line, area };
	});
</script>

<svg
	viewBox="0 0 {width} {height}"
	preserveAspectRatio="none"
	class="w-full overflow-visible"
	style="height: {height}px;"
	role="img"
	aria-label={label}
>
	<defs>
		<linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
			<stop offset="0%" stop-color={color} stop-opacity="0.24" />
			<stop offset="100%" stop-color={color} stop-opacity="0.0" />
		</linearGradient>
	</defs>
	{#if geometry.area}
		<path d={geometry.area} fill="url(#{gradientId})" />
		<path
			d={geometry.line}
			fill="none"
			stroke={color}
			stroke-width="2"
			stroke-linecap="round"
			stroke-linejoin="round"
			vector-effect="non-scaling-stroke"
		/>
	{/if}
</svg>
