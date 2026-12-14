// Client-side copy of the server's move validation (server/src/game.rs).
// The server kicks players for invalid moves, so the UI only offers legal ones.

import type { Card, View } from './types';

export const RED = 1;
export const YELLOW = 2;
export const GREEN = 3;
export const BLUE = 4;
export const JOKER = 100;
export const COLORS = [RED, YELLOW, GREEN, BLUE];
export const COLOR_NAMES: Record<number, string> = {
	[RED]: 'red',
	[YELLOW]: 'yellow',
	[GREEN]: 'green',
	[BLUE]: 'blue'
};

/** Red and yellow are warm, green and blue are cold. */
export const isWarm = (color: number) => color === RED || color === YELLOW;

export function canLayOn(card: Card, top: Card, wish: number | null): boolean {
	if (card.value === 1 || card.value === 10) return false;
	if (card.value === JOKER) return true;
	if (top.value === JOKER) return wish === card.color;
	// Warm on a cold 4, cold on a warm 4, whatever the value.
	if (top.value === 4) return isWarm(card.color) !== isWarm(top.color);
	return card.color === top.color || card.value === top.value;
}

/** A selection split into the laid cards (bottom to top) and smuggled 10s. */
export function splitSelection(selected: Card[]) {
	return {
		cards: selected.filter((c) => c.value !== 10).sort((a, b) => a.value - b.value),
		smuggle: selected.filter((c) => c.value === 10)
	};
}

export type Target = number | 'new';

/** Where the selected cards may be laid right now (stack ids, or 'new' for a new stack). */
export function validTargets(view: View, selected: Card[]): Set<Target> {
	const result = new Set<Target>();
	const phase = view.phase;
	if (phase.kind !== 'turn' || phase.player !== view.you) return result;
	if (view.players[view.you].status !== 'active') return result;
	const { cards } = splitSelection(selected);
	if (cards.length === 0) return result;

	const open = view.stacks.filter((s) => !s.closed);
	const usable = open.filter((s) => !(phase.chain && phase.used.includes(s.id)));
	const top = cards[cards.length - 1];

	if (phase.debt) {
		const debt = phase.debt;
		const stack = usable.find((s) => s.id === debt.stack);
		if (
			cards.length === 1 &&
			top.value === debt.value &&
			stack &&
			canLayOn(top, stack.top, stack.wish)
		) {
			result.add(stack.id);
		}
		return result;
	}
	if (cards.length > 1) {
		const len = cards.length;
		const isRun = len <= 6 && cards.every((c, k) => c.value === 7 - len + k);
		if (!isRun) return result;
		for (const s of usable) if (canLayOn(top, s.top, s.wish)) result.add(s.id);
		return result;
	}
	if (top.value === 1) {
		result.add('new');
		return result;
	}
	// A joker may also go on a closed stack (which stays closed).
	if (top.value === JOKER) {
		for (const s of view.stacks) if (!(phase.chain && phase.used.includes(s.id))) result.add(s.id);
		return result;
	}
	for (const s of usable) {
		if (!canLayOn(top, s.top, s.wish)) continue;
		if (top.value === 2 && open.length <= 1) continue;
		result.add(s.id);
	}
	return result;
}

/**
 * Whether cards can be selected together. Any number of 10s can come along (to be
 * smuggled); otherwise only a single card, or a 6 run that the hand can still complete
 * (e.g. a 4 and a 6 while also holding a 5).
 */
export function canCombine(selection: Card[], hand: Card[]): boolean {
	const { cards } = splitSelection(selection);
	if (cards.length <= 1) return true;
	const values = cards.map((c) => c.value);
	if (new Set(values).size !== values.length) return false;
	if (values.some((v) => v < 1 || v > 6)) return false;
	const lowest = Math.min(...values);
	for (let v = lowest; v <= 6; v++) {
		if (!hand.some((c) => c.value === v)) return false;
	}
	return true;
}
