// Short descriptions of what each card does, for tooltips. The full rules are in rules.md.

export const CARD_INFO: Record<number, { name: string; does: string }> = {
	1: { name: 'New stack', does: 'Opens a new stack. Can never be laid on another card.' },
	2: {
		name: 'Close',
		does: "Closes the stack it's laid on. Not allowed on the last open stack."
	},
	3: {
		name: 'Steal',
		does: 'The next player takes a random card from you, unless they stack a 3 on it. Then the player after them takes 2, and so on.'
	},
	4: { name: 'Red or yellow', does: 'Only red or yellow cards may be laid on it next.' },
	5: { name: 'Everyone draws', does: 'Every other player draws a card.' },
	6: {
		name: 'Run',
		does: 'Lay lower cards with it as a run below it (5-6, 4-5-6, ...). Careful: a 7 on a 6 wins!'
	},
	7: { name: 'Instant win', does: 'Laid on any 6, you win right away. Otherwise a normal card.' },
	8: {
		name: 'Exchange',
		does: "Swap it with a stack's top card, which goes into your hand. It must fit on the card it replaces."
	},
	9: {
		name: 'Rock paper scissors',
		does: 'Play against the next player. The winner gives the loser 2 cards.'
	},
	10: {
		name: 'Smuggling',
		does: "Can't be laid normally. Select it together with the card you lay to smuggle it below. Others may report you!"
	},
	11: { name: 'Buuh', does: 'Press Buuh! before laying it, or it comes back with a penalty card.' },
	12: { name: 'Swap', does: 'Pick a stack: the next player swaps their whole hand with it.' },
	13: { name: 'One more', does: 'Lay another card on a different stack this turn.' },
	100: { name: 'Joker', does: 'Goes on anything. You pick the color the next card must have.' }
};
