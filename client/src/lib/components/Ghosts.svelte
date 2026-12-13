<script lang="ts">
	import Card from '#c/Card.svelte';
	import { DURATION, GHOST_SIZES, ghosts, removeGhost, type Ghost } from '#lib/anim.svelte';

	function flyGhost(node: HTMLElement, g: Ghost) {
		const dx = g.from.left + g.from.width / 2 - (g.to.left + g.to.width / 2);
		const dy = g.from.top + g.from.height / 2 - (g.to.top + g.to.height / 2);
		const turn = (down: boolean) => (down ? 180 : 0);
		const start = `perspective(900px) translate(${dx}px, ${dy}px) scale(${g.scaleStart}) rotateY(${turn(g.downStart)}deg)`;
		const end = `perspective(900px) translate(0, 0) scale(${g.scaleEnd}) rotateY(${turn(g.downEnd)}deg)`;
		const frames: Keyframe[] = g.fadeOut
			? [
					{ transform: start, opacity: 1 },
					{ transform: end, opacity: 1, offset: 0.85 },
					{ transform: end, opacity: 0 }
				]
			: [
					{ transform: start, opacity: 1 },
					{ transform: end, opacity: 1 }
				];
		const animation = node.animate(frames, {
			duration: g.fadeOut ? DURATION + 150 : DURATION,
			delay: g.delay,
			easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
			fill: 'both'
		});
		animation.finished.then(() => removeGhost(g.key)).catch(() => removeGhost(g.key));
	}
</script>

<div class="pointer-events-none fixed inset-0 z-50">
	{#each ghosts as g (g.key)}
		{@const size = GHOST_SIZES[g.size]}
		<div
			class="absolute transform-3d"
			style:left="{g.to.left + g.to.width / 2 - size.w / 2}px"
			style:top="{g.to.top + g.to.height / 2 - size.h / 2}px"
			use:flyGhost={g}
		>
			<Card card={g.card} faceUp={g.card !== null} size={g.size} />
		</div>
	{/each}
</div>
