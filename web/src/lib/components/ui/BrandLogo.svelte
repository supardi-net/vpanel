<script lang="ts">
	let {
		size = 24,
		class: className = ''
	}: {
		size?: number;
		class?: string;
	} = $props();

	const uid = $props.id();
	const sectorId = `vp-logo-sector-${uid}`;
</script>

<svg
	xmlns="http://www.w3.org/2000/svg"
	width={size}
	height={size}
	viewBox="0 0 512 512"
	fill="none"
	aria-hidden="true"
	class={className}
>
	<defs>
		<g id={sectorId}>
			<path
				d="M 179.83 109.28 L 152.79 62.46 Q 150.46 58.42 154.64 56.35 A 224.00 224.00 0 0 1 158.22 54.57 Q 162.40 52.49 165.88 55.60 L 190.26 77.31 A 190.40 190.40 0 0 1 223.59 68.38 L 233.76 37.64 Q 235.31 32.96 240.24 32.96 A 224.00 224.00 0 0 1 271.76 32.96 Q 276.69 32.96 278.24 37.64 L 288.41 68.38 A 190.40 190.40 0 0 1 321.74 77.31 L 346.12 55.60 Q 349.60 52.49 353.78 54.57 A 224.00 224.00 0 0 1 357.36 56.35 Q 361.54 58.42 359.21 62.46 L 332.17 109.28 A 165.31 165.31 0 0 0 179.83 109.28 Z"
			/>
			<path
				d="M 238.41 193.06 L 273.59 193.06 L 316.31 119.06 A 149.63 149.63 0 0 0 285.71 109.35 L 256.00 160.80 L 226.29 109.35 A 149.63 149.63 0 0 0 195.69 119.06 Z"
			/>
		</g>
	</defs>
	<g fill="currentColor">
		<use href={`#${sectorId}`} />
		<use href={`#${sectorId}`} transform="rotate(60 256 256)" />
		<use href={`#${sectorId}`} transform="rotate(120 256 256)" />
		<use href={`#${sectorId}`} transform="rotate(180 256 256)" />
		<use href={`#${sectorId}`} transform="rotate(240 256 256)" />
		<use href={`#${sectorId}`} transform="rotate(300 256 256)" />
	</g>
</svg>
