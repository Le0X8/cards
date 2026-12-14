// Turns the events of a game update into animation instructions, before the DOM updates.

import { tick } from 'svelte';
import { ghost, origins, rectOf, resetPlaces, targets } from './anim.svelte';
import { cardLabel, info } from './debug';
import type { Card, GameMsg } from './types';

export const DECK = '[data-deck]';
export const CENTER = '[data-center]';
export const stackSel = (id: number) => `[data-stack="${id}"]`;
export const seatSel = (me: number, p: number) => (p === me ? '[data-hand]' : `[data-seat="${p}"]`);

export function choreograph(prev: GameMsg | null, next: GameMsg) {
	const me = next.view.you;
	const seat = (p: number) => seatSel(me, p);
	const prevHand: Card[] = prev?.view.hand ?? [];
	const prevIds = new Set(prevHand.map((c) => c.id));
	const nextIds = new Set(next.view.hand.map((c) => c.id));
	const gained = next.view.hand.filter((c) => !prevIds.has(c.id)).map((c) => c.id);
	const lost = prevHand.filter((c) => !nextIds.has(c.id));
	const nextById = new Map(next.view.hand.map((c) => [c.id, c]));
	const label = (id: number) => cardLabel(nextById.get(id), id);
	resetPlaces();
	if (gained.length || lost.length) {
		info(`hand: +[${gained.map(label).join(', ')}] -[${lost.map((c) => cardLabel(c)).join(', ')}]`);
	}

	if (!prev) {
		// First view of the game: deal the hand from the drawing stack.
		gained.forEach((id, i) => origins.set(id, { selector: DECK, flip: true, delay: i * 70 }));
		info(`dealing ${gained.length} cards from the drawing stack`);
		return;
	}

	const comeFrom = (n: number, selector: string, flip: boolean, rect?: DOMRect) => {
		for (const id of gained.splice(0, n)) {
			origins.set(id, { selector, flip, rect });
			info(`${label(id)} will come from ${selector}${flip ? ', turning face up' : ''}`);
		}
	};
	const goTo = (cards: Card[], selector: string, flip: boolean) => {
		for (const card of cards) {
			const i = lost.indexOf(card);
			if (i < 0) continue;
			lost.splice(i, 1);
			targets.set(card.id, { selector, flip });
			info(`${cardLabel(card)} will go to ${selector}${flip ? ', turning face down' : ''}`);
		}
	};
	// Ghosts need the updated DOM (e.g. a stack that was just opened).
	const later: (() => void)[] = [];
	const ghosts = (n: number, from: string | DOMRect, to: string) => {
		for (let k = 0; k < n; k++) later.push(() => ghost(from, to, null, false, k * 90));
	};

	for (const e of next.events) {
		switch (e.event) {
			case 'drew':
				if (e.player === me) comeFrom(e.count, DECK, true);
				else ghosts(e.count, DECK, seat(e.player));
				break;
			case 'took_cards':
				if (e.player === me) comeFrom(e.count, seat(e.from), true);
				else if (e.from === me) goTo(lost.slice(0, e.count), seat(e.player), true);
				else ghosts(e.count, seat(e.from), seat(e.player));
				break;
			case 'gave_cards':
				if (e.to === me) comeFrom(e.count, seat(e.from), true);
				else if (e.from === me) goTo(lost.slice(0, e.count), seat(e.to), true);
				else ghosts(e.count, seat(e.from), seat(e.to));
				break;
			case 'swapped': {
				// A stack taken by an empty hand is gone after this update: remember where it was.
				const gone = e.removed ? rectOf(stackSel(e.stack)) : undefined;
				if (e.player === me) {
					comeFrom(gained.length, stackSel(e.stack), false, gone);
					goTo([...lost], stackSel(e.stack), true);
				} else {
					if (!e.removed) ghosts(1, seat(e.player), stackSel(e.stack));
					ghosts(1, gone ?? stackSel(e.stack), seat(e.player));
				}
				break;
			}
			case 'laid':
				if (e.player === me) {
					// The top card crossfades; the rest of a run and smuggled 10s go into the stack.
					const ids = new Set(e.cards.map((c) => c.id));
					goTo(
						lost.filter((c) => ids.has(c.id) || c.value === 10),
						stackSel(e.stack),
						false
					);
				} else {
					const top = e.cards[e.cards.length - 1];
					origins.set(top.id, { selector: seat(e.player), flip: true });
					info(`${cardLabel(top)} will come from ${seat(e.player)} onto stack #${e.stack}`);
				}
				break;
			case 'exchanged':
				if (e.player === me) comeFrom(1, stackSel(e.stack), false);
				else {
					origins.set(e.laid.id, { selector: seat(e.player), flip: true });
					later.push(() => ghost(stackSel(e.stack), seat(e.player), e.took, true));
				}
				break;
			case 'report_guilty':
				if (e.target === me) comeFrom(e.returned, CENTER, false);
				else ghosts(e.returned, CENTER, seat(e.target));
				break;
		}
	}
	for (const id of gained) {
		origins.set(id, { selector: DECK, flip: true });
		info(`${label(id)}: no event explains it, will come from the drawing stack`);
	}
	for (const card of lost) {
		if (!next.view.stacks.some((s) => s.top.id === card.id)) {
			info(`${cardLabel(card)}: no event explains where it went, it will fade out`);
		}
	}
	if (later.length) void tick().then(() => later.forEach((f) => f()));
}
