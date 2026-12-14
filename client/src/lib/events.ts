import { COLOR_NAMES, JOKER } from './rules';
import type { Card, GameEvent } from './types';

const cardName = (c: Card) =>
	c.value === JOKER ? 'a joker' : `${COLOR_NAMES[c.color]} ${c.value}`;
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;

/** A log line for an event, or null for events not worth showing. */
export function describe(e: GameEvent, name: (p: number) => string): string | null {
	switch (e.event) {
		case 'turn_started':
			return name(e.player) === 'You' ? 'Your turn' : `${name(e.player)}'s turn`;
		case 'drew': {
			if (e.count === 0) return `${name(e.player)} drew nothing: the drawing stack is empty`;
			const why = { turn: '', timeout: ' (out of time)', penalty: ' (penalty)', five: ' (5)' }[
				e.reason
			];
			return `${name(e.player)} drew ${plural(e.count, 'card')}${why}`;
		}
		case 'laid':
			return `${name(e.player)} laid ${e.cards.map(cardName).join(', ')}${e.new_stack ? ' on a new stack' : ''}`;
		case 'exchanged':
			return `${name(e.player)} exchanged an 8 for ${cardName(e.took)}`;
		case 'stack_closed':
			return 'A stack got closed';
		case 'three_chain':
			return `${name(e.target)} must take ${plural(e.count, 'card')} from ${name(e.from)}`;
		case 'five_chain':
			return `Everyone draws ${plural(e.count, 'card')}, unless ${name(e.target)} stacks a 5`;
		case 'took_cards':
			return `${name(e.player)} took ${plural(e.count, 'card')} from ${name(e.from)}`;
		case 'rps_started':
			return `${name(e.a)} vs ${name(e.b)}: rock paper scissors!`;
		case 'rps_round':
			return e.winner === null
				? `Tie: ${e.hand_a} vs ${e.hand_b}`
				: `${name(e.winner)} won rock paper scissors (${e.hand_a} vs ${e.hand_b})`;
		case 'rps_no_result':
			return '5 ties in a row: nobody wins';
		case 'gave_cards':
			if (e.count === 0) return `${name(e.from)} had no cards to give`;
			return `${name(e.from)} gave ${plural(e.count, 'card')} to ${name(e.to)}`;
		case 'swapped':
			return e.removed
				? `${name(e.player)} took a whole stack`
				: `${name(e.player)} swapped hands with a stack`;
		case 'joker_color':
			return `Joker color: ${COLOR_NAMES[e.color]}${e.random ? ' (random)' : ''}`;
		case 'buuh':
			return `${name(e.player)}: BUUH!`;
		case 'missing_buuh':
			return `${name(e.player)} forgot to say buuh!`;
		case 'reversed':
			return `Play goes ${e.clockwise ? 'clockwise' : 'counter-clockwise'} now`;
		case 'reported':
			return `${name(e.reporter)} reported ${name(e.target)} for smuggling`;
		case 'report_guilty':
			return `${name(e.target)} got caught smuggling ${plural(e.returned, 'card')}!`;
		case 'report_escaped':
			return `${name(e.target)}'s smuggled cards are gone, no proof`;
		case 'report_innocent':
			return `${name(e.target)} was innocent, reporters draw 2 each`;
		case 'pre_win':
			return `${name(e.player)} met the winning condition, waiting for reports`;
		case 'pulled_back':
			return `${name(e.player)} got pulled back into the game`;
		case 'won':
			return `${name(e.player)} finished in place ${e.place}`;
		case 'kicked':
			return `${name(e.player)} got kicked`;
		case 'refilled':
			return 'The drawing stack got refilled';
		case 'timeout':
			return `${name(e.player)} ran out of time`;
		case 'game_over':
			return 'Game over';
		default:
			return null;
	}
}

/** Events that are also highlighted above the table, not only written to the log. */
export const IMPORTANT: ReadonlySet<GameEvent['event']> = new Set([
	'pre_win',
	'pulled_back',
	'won',
	'kicked',
	'report_guilty',
	'report_innocent',
	'report_escaped',
	'missing_buuh',
	'reversed',
	'swapped',
	'rps_round',
	'rps_no_result',
	'refilled'
]);

/** Whether an event is about player `me`. */
export function involves(e: GameEvent, me: number): boolean {
	const fields = e as Record<string, unknown>;
	return ['player', 'from', 'to', 'target', 'a', 'b', 'reporter'].some((k) => fields[k] === me);
}
