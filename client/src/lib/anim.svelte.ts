// Card movement animations.
//
// Cards are keyed by id. When a card leaves one place (`send`) and appears in
// another (`receive`) in the same update, it moves there as one solid card.
// When there's no partner (an opponent laid a card, you drew one), it comes
// from the place recorded in `origins` (or goes to `targets`), flipping if it
// gets turned over.
//
// Your hand scrolls sideways, so it clips everything outside its box. Cards
// flying into or out of it are therefore drawn as "ghosts" on an overlay above
// everything, while the real card stays hidden until the ghost has landed.
// Ghosts are also used for moves without any card element (an opponent drawing).

import type { TransitionConfig } from 'svelte/transition';
import { cubicOut } from 'svelte/easing';
import { info, warn } from './debug';
import type { Card } from './types';

export const DURATION = 600;

/** `rect` stands in for the element when it disappears in the same update (captured before). */
export type Place = { selector: string; flip: boolean; delay?: number; rect?: DOMRect };
export type CardParams = { key: number; card: Card };

/** Where a card that appears without a partner comes from. */
// eslint-disable-next-line svelte/prefer-svelte-reactivity -- read by transitions, not rendered
export const origins = new Map<number, Place>();
/** Where a card that disappears without a partner goes to. */
// eslint-disable-next-line svelte/prefer-svelte-reactivity -- read by transitions, not rendered
export const targets = new Map<number, Place>();

/** Clears instructions that weren't used, so they can't affect a later move of the same card. */
export function resetPlaces() {
	origins.clear();
	targets.clear();
}

export function rectOf(place: string | DOMRect): DOMRect | undefined {
	if (typeof place !== 'string') return place;
	return document.querySelector(place)?.getBoundingClientRect();
}

function where(node: Element): string {
	if (node.closest('[data-hand]')) return 'your hand';
	const stack = node.closest('[data-stack]');
	if (stack) return `stack #${stack.getAttribute('data-stack')}`;
	return 'the table';
}

const inHand = (node: Element) => node.closest('[data-hand]') !== null;
const center = (r: DOMRect) => ({ x: r.left + r.width / 2, y: r.top + r.height / 2 });

/** Hidden while a ghost does the flying; shown at the very end. */
function hiddenUntilEnd(delay: number): TransitionConfig {
	return { duration: delay + DURATION, css: (t) => `opacity: ${t >= 1 ? 1 : 0}` };
}

/** The card arrives at `node` from `from`, turning face up if `flip`. */
function arrive(
	node: Element,
	from: DOMRect,
	flip: boolean,
	card: Card,
	delay = 0
): TransitionConfig {
	const to = node.getBoundingClientRect();
	if (inHand(node)) {
		spawnGhost(from, to, card, flip, false, delay, false);
		return hiddenUntilEnd(delay);
	}
	const a = center(from);
	const b = center(to);
	const scale = Math.min(1.3, Math.max(0.4, from.width / Math.max(1, to.width)));
	const turn = flip ? 180 : 0;
	return {
		delay,
		duration: DURATION,
		easing: cubicOut,
		css: (_t, u) =>
			`transform: perspective(900px) translate(${(a.x - b.x) * u}px, ${(a.y - b.y) * u}px) scale(${1 + (scale - 1) * u}) rotateY(${turn * u}deg); z-index: 60;`
	};
}

/** The card leaves `node` towards `to`, turning face down if `flip`. */
function leave(node: Element, to: DOMRect, flip: boolean, card: Card): TransitionConfig {
	const from = node.getBoundingClientRect();
	if (inHand(node)) {
		spawnGhost(from, to, card, false, flip, 0, true);
		return { duration: DURATION, css: () => 'opacity: 0' };
	}
	const a = center(from);
	const b = center(to);
	const scale = Math.min(1.3, Math.max(0.4, to.width / Math.max(1, from.width)));
	const turn = flip ? 180 : 0;
	return {
		duration: DURATION,
		easing: cubicOut,
		css: (_t, u) =>
			`transform: perspective(900px) translate(${(b.x - a.x) * u}px, ${(b.y - a.y) * u}px) scale(${1 + (scale - 1) * u}) rotateY(${turn * u}deg); z-index: 60;`
	};
}

const fadeIn = (): TransitionConfig => ({ duration: 250, css: (t) => `opacity: ${t}` });
const fadeOut = (): TransitionConfig => ({ duration: 250, css: (t) => `opacity: ${t}` });

/** Partners waiting for each other within one update: key -> node. */
// eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping for transitions
const leaving = new Map<number, Element>();
// eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping for transitions
const appearing = new Map<number, Element>();

/** A card leaves this element. */
export function send(node: Element, params: CardParams) {
	info(`card #${params.key} leaves ${where(node)}`);
	leaving.set(params.key, node);
	return (): TransitionConfig => {
		if (appearing.has(params.key)) {
			// The card shows up somewhere else and flies from here; this copy disappears.
			appearing.delete(params.key);
			return { duration: DURATION, css: () => 'opacity: 0' };
		}
		leaving.delete(params.key);
		const place = targets.get(params.key);
		targets.delete(params.key);
		const what = `card #${params.key} leaves ${where(node)} without a partner`;
		if (!place) {
			if (node.closest('[data-stack]')) {
				// A covered stack top stays until the new card has landed on it.
				info(`${what}: stays below the new top card`);
				// Above the strips of the cards below (z-index up to 10), under the arriving card.
				return { duration: DURATION, css: () => 'z-index: 15' };
			}
			info(`${what}: no instructions, fading`);
			return fadeOut();
		}
		const to = rectOf(place.selector);
		if (!to) {
			warn(`${what}: ${place.selector} not found, fading instead`);
			return fadeOut();
		}
		info(`${what}: flying ${place.flip ? 'and flipping ' : ''}to ${place.selector}`);
		return leave(node, to, place.flip, params.card);
	};
}

/** A card appears in this element. */
export function receive(node: Element, params: CardParams) {
	info(`card #${params.key} appears in ${where(node)}`);
	appearing.set(params.key, node);
	return (): TransitionConfig => {
		const partner = leaving.get(params.key);
		if (partner) {
			leaving.delete(params.key);
			info(`card #${params.key} moves from ${where(partner)} to ${where(node)}`);
			return arrive(node, partner.getBoundingClientRect(), false, params.card);
		}
		appearing.delete(params.key);
		const place = origins.get(params.key);
		origins.delete(params.key);
		const what = `card #${params.key} appears in ${where(node)} without a partner`;
		if (!place) {
			info(`${what}: no instructions, fading in`);
			return fadeIn();
		}
		const from = place.rect ?? rectOf(place.selector);
		if (!from) {
			warn(`${what}: ${place.selector} not found, fading in`);
			return fadeIn();
		}
		info(`${what}: flying ${place.flip ? 'and flipping ' : ''}from ${place.selector}`);
		return arrive(node, from, place.flip, params.card, place.delay ?? 0);
	};
}

export type Ghost = {
	key: number;
	from: DOMRect;
	to: DOMRect;
	card: Card | null;
	/** Face down at the start / at the end. */
	downStart: boolean;
	downEnd: boolean;
	delay: number;
	/** Fade out after landing (when no real card takes its place). */
	fadeOut: boolean;
	size: 'sm' | 'lg';
	scaleStart: number;
	scaleEnd: number;
};

/** Card heights in px of the ghost sizes. */
export const GHOST_SIZES = { sm: { w: 44, h: 64 }, lg: { w: 72, h: 108 } };
const clampScale = (s: number) => Math.min(1.6, Math.max(0.4, s));

export const ghosts: Ghost[] = $state([]);
let nextGhost = 0;

function spawnGhost(
	from: DOMRect,
	to: DOMRect,
	card: Card | null,
	downStart: boolean,
	downEnd: boolean,
	delay: number,
	fadeOut: boolean,
	size: 'sm' | 'lg' = 'lg'
) {
	const h = GHOST_SIZES[size].h;
	ghosts.push({
		key: nextGhost++,
		from,
		to,
		card,
		downStart,
		downEnd,
		delay,
		fadeOut,
		size,
		scaleStart: clampScale(from.height / h),
		scaleEnd: clampScale(to.height / h)
	});
}

/** Animates a card (face down if `card` is null) between two elements (or captured rects). */
export function ghost(
	from: string | DOMRect,
	to: string | DOMRect,
	card: Card | null,
	flip = false,
	delay = 0
) {
	const a = rectOf(from);
	const b = rectOf(to);
	if (!a || !b) return;
	spawnGhost(a, b, card, false, flip, delay, true, 'sm');
}

export function removeGhost(key: number) {
	const i = ghosts.findIndex((g) => g.key === key);
	if (i >= 0) ghosts.splice(i, 1);
}
