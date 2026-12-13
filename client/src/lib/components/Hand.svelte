<script lang="ts">
	import Card from '#c/Card.svelte';
	import { receive, send } from '#lib/anim.svelte';
	import type { Card as CardType } from '#lib/types';
	import { tip, type TipContent } from '#lib/ui.svelte';
	import { flip } from 'svelte/animate';
	import { MoveHorizontal } from '@lucide/svelte';

	let {
		cards,
		selected,
		look,
		ontoggle,
		describe
	}: {
		cards: CardType[];
		selected: number[];
		/** Highlighted (can be laid / combined), greyed out, or normal. */
		look: (card: CardType) => 'playable' | 'muted' | 'normal';
		ontoggle: (card: CardType) => void;
		/** Tooltip for a card. */
		describe: (card: CardType) => TipContent;
	} = $props();

	const CARD_W = 72;
	/** Cards overlap down to this much visible width; beyond that the hand scrolls. */
	const MIN_STEP = 46;
	let width = $state(800);
	let step = $derived(
		cards.length <= 1
			? CARD_W
			: Math.max(MIN_STEP, Math.min(CARD_W + 6, (width - 32 - CARD_W) / (cards.length - 1)))
	);
	let overflowing = $derived(CARD_W + step * (cards.length - 1) > width - 32);

	/** Scroll sideways with the mouse wheel when the hand is wider than the screen. */
	function wheelScroll(node: HTMLElement) {
		const onWheel = (e: WheelEvent) => {
			if (node.scrollWidth <= node.clientWidth || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
			e.preventDefault();
			node.scrollLeft += e.deltaY;
		};
		node.addEventListener('wheel', onWheel, { passive: false });
		return { destroy: () => node.removeEventListener('wheel', onWheel) };
	}
</script>

<div
	bind:clientWidth={width}
	class={['hand w-full overflow-x-auto px-4 pt-8 pb-1', overflowing && 'cursor-ew-resize']}
	data-hand
	use:wheelScroll
>
	<div class="mx-auto flex w-max items-end">
		{#each cards as card, i (card.id)}
			{@const isSelected = selected.includes(card.id)}
			{@const state = look(card)}
			<div
				class="relative transform-3d"
				style:margin-left={i === 0 ? '0' : `${step - CARD_W}px`}
				style:z-index={i}
				animate:flip={{ duration: 350 }}
				in:receive|global={{ key: card.id, card }}
				out:send={{ key: card.id, card }}
			>
				<button
					type="button"
					onclick={() => ontoggle(card)}
					use:tip={() => describe(card)}
					class={[
						'block rounded-xl transition-[translate,filter,opacity] duration-200 transform-3d',
						isSelected
							? '-translate-y-6 ring-4 ring-amber-300'
							: state === 'muted'
								? 'opacity-70 grayscale hover:-translate-y-3 hover:opacity-100 hover:grayscale-0'
								: 'hover:-translate-y-3'
					]}
					aria-pressed={isSelected}
				>
					<Card {card} size="lg" />
				</button>
			</div>
		{/each}
	</div>
</div>
{#if overflowing}
	<div class="flex items-center justify-center gap-1 text-xs text-white/50">
		<MoveHorizontal size={14} /> scroll for more cards
	</div>
{/if}

<style>
	.hand {
		scrollbar-width: thin;
		scrollbar-color: rgb(255 255 255 / 0.3) transparent;
	}
</style>
