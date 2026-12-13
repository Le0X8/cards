<script lang="ts">
	import type { Card } from '#lib/types';

	type Size = 'xs' | 'sm' | 'md' | 'lg';
	let {
		card = null,
		faceUp = true,
		size = 'md'
	}: { card?: Card | null; faceUp?: boolean; size?: Size } = $props();

	const sizes: Record<Size, string> = {
		xs: 'w-8 h-12',
		sm: 'w-11 h-16',
		md: 'w-16 h-24',
		lg: 'w-[4.5rem] h-[6.75rem]'
	};
	const faces: Record<Size, string> = {
		xs: 'rounded-md border-2 text-base',
		sm: 'rounded-lg border-2 text-xl',
		md: 'rounded-xl border-[3px] text-4xl',
		lg: 'rounded-xl border-4 text-5xl'
	};
	const corners: Record<Size, string> = {
		xs: 'hidden',
		sm: 'hidden',
		md: 'text-xs left-1 top-0.5',
		lg: 'text-sm left-1.5 top-1'
	};
	// Same as the top left corner, upside down like on real playing cards.
	const bottomCorners: Record<Size, string> = {
		xs: 'hidden',
		sm: 'hidden',
		md: 'text-xs right-1 bottom-0.5 rotate-180',
		lg: 'text-sm right-1.5 bottom-1 rotate-180'
	};
	const colors: Record<number, string> = {
		1: 'border-red-300 bg-red-500 text-white',
		2: 'border-yellow-200 bg-yellow-400 text-yellow-950',
		3: 'border-green-400 bg-green-600 text-white',
		4: 'border-sky-400 bg-sky-600 text-white'
	};

	let shown = $derived(faceUp && card !== null);
	let joker = $derived(card?.value === 100);
	let label = $derived(card ? (joker ? 'X' : String(card.value)) : '');
</script>

<div
	class={['relative shrink-0 transform-3d', sizes[size]]}
	style:transform="rotateY({shown ? 0 : 180}deg)"
	style:transition="transform 450ms cubic-bezier(0.2, 0.8, 0.2, 1)"
>
	<div
		class={[
			'absolute inset-0 flex items-center justify-center font-bold shadow-md select-none backface-hidden',
			faces[size],
			joker ? 'joker border-zinc-500 bg-zinc-900' : colors[card?.color ?? 0]
		]}
	>
		{#if card}
			<span class={['absolute leading-none', corners[size]]}>{label}</span>
			<span class={['absolute leading-none', bottomCorners[size]]}>{label}</span>
			<span class={['leading-none', (card.value === 6 || card.value === 9) && 'underline']}>
				{label}
			</span>
		{/if}
	</div>
	<div class={['back absolute inset-0 shadow-md backface-hidden', faces[size]]}></div>
</div>

<style>
	.back {
		transform: rotateY(180deg);
		border-color: #e0e7ff;
		background:
			radial-gradient(circle at center, #a5b4fc 0 18%, transparent 19%),
			repeating-linear-gradient(45deg, #3730a3 0 6px, #4f46e5 6px 12px);
	}
	.joker span {
		background: linear-gradient(135deg, #ef4444, #facc15, #16a34a, #0284c7);
		background-clip: text;
		color: transparent;
	}
</style>
