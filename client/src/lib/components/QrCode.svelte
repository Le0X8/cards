<script lang="ts">
	import { encode } from 'uqr';

	let { text, label }: { text: string; label: string } = $props();

	// One path for all dark modules, drawn as SVG (sharp at any size).
	let qr = $derived(encode(text, { ecc: 'M', border: 2 }));
	let path = $derived.by(() => {
		let d = '';
		qr.data.forEach((row, y) =>
			row.forEach((dark, x) => {
				if (dark) d += `M${x} ${y}h1v1h-1z`;
			})
		);
		return d;
	});
</script>

<svg
	viewBox="0 0 {qr.size} {qr.size}"
	class="h-auto w-full rounded-xl bg-white"
	shape-rendering="crispEdges"
	role="img"
	aria-label={label}
>
	<path d={path} fill="#18181b" />
</svg>
