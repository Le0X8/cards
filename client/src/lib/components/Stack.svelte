<script lang="ts">
	import Card from '#c/Card.svelte';
	import { receive, send } from '#lib/anim.svelte';
	import { tip, type TipContent } from '#lib/ui.svelte';
	import type { StackView } from '#lib/types';
	import { Lock } from '@lucide/svelte';

	let {
		stack,
		target = false,
		muted = false,
		onpick,
		describe
	}: {
		stack: StackView;
		target?: boolean;
		/** Greyed out: the current selection can't go here. */
		muted?: boolean;
		onpick?: () => void;
		/** Tooltip for the stack. */
		describe: () => TipContent;
	} = $props();

	const strips: Record<number, string> = {
		0: 'border-zinc-500 bg-zinc-900',
		1: 'border-red-300 bg-red-500',
		2: 'border-yellow-200 bg-yellow-400',
		3: 'border-green-400 bg-green-600',
		4: 'border-sky-400 bg-sky-600'
	};
	let count = $derived(stack.more ? `${stack.cards}+` : String(stack.cards));
	const wishColors: Record<number, string> = {
		1: 'bg-red-500',
		2: 'bg-yellow-400',
		3: 'bg-green-600',
		4: 'bg-sky-600'
	};
</script>

<div class="rounded-xl" use:tip={describe}>
	<button
		type="button"
		data-stack={stack.id}
		disabled={!target}
		onclick={onpick}
		class={[
			'relative isolate h-24 w-16 rounded-xl',
			'transition-[filter,opacity] duration-200',
			target && 'cursor-pointer',
			muted && 'opacity-60 grayscale'
		]}
		style:margin-bottom="{stack.below.length * 0.4}rem"
		aria-label="Stack {stack.id}, {count} cards"
	>
		{#each stack.below as color, i (i)}
			<div
				class={['absolute inset-x-0 h-24 rounded-xl border-[3px]', strips[color]]}
				style:top="{(i + 1) * 0.4}rem"
				style:z-index={10 - i}
				style:filter="brightness({0.85 - i * 0.12})"
			></div>
		{/each}
		{#each [stack.top] as card (card.id)}
			<div
				class="absolute inset-0 transform-3d"
				style:z-index="20"
				in:receive|global={{ key: card.id, card }}
				out:send={{ key: card.id, card }}
			>
				<Card {card} size="md" />
			</div>
		{/each}
		<!-- Roughly how many cards it has, counted like other players' hands -->
		<span
			class="absolute -right-2.5 -bottom-1.5 z-35 min-w-5 rounded-full bg-zinc-900 px-1 text-center text-xs font-bold text-white tabular-nums"
		>
			{count}
		</span>
		{#if target}
			<!-- Above all cards of the stack and around the whole stack, strips included -->
			<div
				class="pointer-events-none absolute inset-x-0 top-0 z-40 glow rounded-xl"
				style:height="calc(6rem + {stack.below.length * 0.4}rem)"
			></div>
		{/if}
		{#if stack.wish}
			<div
				class={[
					'absolute -top-2 -right-2 z-30 size-5 rounded-full border-2 border-white shadow',
					wishColors[stack.wish]
				]}
				title="Wished color"
			></div>
		{/if}
		{#if stack.closed}
			<!-- Covers the whole stack, strips included; the lock stays on the top card -->
			<div
				class="absolute inset-x-0 top-0 z-30 rounded-xl bg-black/55"
				style:height="calc(6rem + {stack.below.length * 0.4}rem)"
				title="Closed"
			>
				<div class="flex h-24 items-center justify-center text-white/90"><Lock size={26} /></div>
			</div>
		{/if}
	</button>
</div>
