<script lang="ts">
	let {
		deadlineMs,
		receivedAt,
		total
	}: { deadlineMs: number | null; receivedAt: number; total: number } = $props();

	let now = $state(performance.now());
	$effect(() => {
		let frame = requestAnimationFrame(function loop(t) {
			now = t;
			frame = requestAnimationFrame(loop);
		});
		return () => cancelAnimationFrame(frame);
	});

	let left = $derived(deadlineMs === null ? null : Math.max(0, deadlineMs - (now - receivedAt)));
</script>

{#if left !== null}
	<div class="flex items-center gap-2">
		<div class="h-2 w-40 overflow-hidden rounded-full bg-black/40">
			<div
				class={['h-full rounded-full', left < 5000 ? 'bg-red-500' : 'bg-amber-300']}
				style:width="{Math.min(100, (left / total) * 100)}%"
			></div>
		</div>
		<span class="w-8 text-sm tabular-nums">{Math.ceil(left / 1000)}s</span>
	</div>
{/if}
