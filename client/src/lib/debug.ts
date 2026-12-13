// Debug logging to the browser console. Turn it off with
// localStorage.setItem('cards-debug', 'off') and a reload.

import { COLOR_NAMES, JOKER } from './rules';
import type { Card } from './types';

export const DEBUG =
	typeof localStorage === 'undefined' || localStorage.getItem('cards-debug') !== 'off';

export function info(...args: unknown[]) {
	if (DEBUG) console.info('[cards]', ...args);
}

export function warn(...args: unknown[]) {
	if (DEBUG) console.warn('[cards]', ...args);
}

/** "red 7 #12" */
export function cardLabel(card: Card | undefined, id?: number): string {
	if (!card) return `card #${id ?? '?'}`;
	const name = card.value === JOKER ? 'joker' : `${COLOR_NAMES[card.color] ?? '?'} ${card.value}`;
	return `${name} #${card.id}`;
}
