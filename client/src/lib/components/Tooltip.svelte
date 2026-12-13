<script lang="ts">
	import { ui } from '#lib/ui.svelte';
	import { Check, TriangleAlert, X } from '@lucide/svelte';

	let width = $state(288);
	let height = $state(0);
	let innerWidth = $state(1024);
	// Above the element if there's room, otherwise below it.
	let style = $derived.by(() => {
		const t = ui.tip;
		if (!t) return '';
		const left = Math.min(Math.max(8, t.x - width / 2), innerWidth - width - 8);
		const top = t.y - height - 12 > 8 ? t.y - height - 12 : t.bottom + 12;
		return `left: ${left}px; top: ${top}px;`;
	});
	const colors = {
		ok: 'text-green-300',
		no: 'text-red-300',
		warn: 'font-semibold text-orange-300'
	};
</script>

<svelte:window bind:innerWidth />

{#if ui.tip}
	<div
		class="pointer-events-none fixed z-[65] w-72 max-w-[calc(100vw-1rem)] rounded-xl border border-white/15 bg-zinc-950/95 p-3 text-sm shadow-2xl"
		{style}
		bind:clientWidth={width}
		bind:clientHeight={height}
		role="tooltip"
	>
		<div class="mb-1 font-bold text-amber-200">{ui.tip.title}</div>
		{#each ui.tip.lines as line, i (i)}
			{#if typeof line === 'string'}
				<p class={['leading-snug', i > 0 && 'mt-1']}>{line}</p>
			{:else}
				<p class={['flex gap-1.5 leading-snug', colors[line.kind], i > 0 && 'mt-1']}>
					{#if line.kind === 'ok'}
						<Check size={16} class="mt-0.5 shrink-0" />
					{:else if line.kind === 'no'}
						<X size={16} class="mt-0.5 shrink-0" />
					{:else}
						<TriangleAlert size={16} class="mt-0.5 shrink-0" />
					{/if}
					<span>{line.text}</span>
				</p>
			{/if}
		{/each}
		{#if ui.tip.section && !ui.tip.touch}
			<p class="mt-2 text-xs text-zinc-500">Right-click for the full rule</p>
		{/if}
	</div>
{/if}
