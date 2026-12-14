// Short descriptions of what each card does, for tooltips. The full rules are in rules.md.

export const CARD_INFO: Record<number, { name: string; does: string }> = {
	1: { name: 'New stack', does: 'Opens a new stack. Can never be laid on another card.' },
	2: {
		name: 'Close',
		does: "Closes the stack it's laid on. Not allowed on the last open stack."
	},
	3: {
		name: 'Steal',
		does: 'The next player takes a random card from you, unless they stack a 3 on it. Then the player after them takes 2, then 3, ...'
	},
	4: {
		name: 'Warm or cold',
		does: 'On a warm 4 (red, yellow) only a cold card (green, blue) may follow, on a cold 4 only a warm one.'
	},
	5: {
		name: 'Everyone draws',
		does: 'Everyone draws a card, you too, unless the next player stacks a 5 on it. Each stacked 5 doubles the count: 2, 4, 8, ...'
	},
	6: {
		name: 'Run',
		does: 'Lay lower cards on top of it as a run (6-5, 6-5-4, ...). Careful: a 7 of its color on a 6 wins!'
	},
	7: {
		name: 'Instant win',
		does: 'Laid on a 6 of its color, you win right away, unless an 8 takes it before your next turn. Otherwise a normal card.'
	},
	8: {
		name: 'Exchange',
		does: "Swap it with a stack's top card, which goes into your hand. It must fit on the card it replaces. Taking a 7 that won on a 6 undoes that win."
	},
	9: {
		name: 'Rock paper scissors',
		does: 'Play against the next player. The winner gives the loser 2 cards.'
	},
	10: {
		name: 'Smuggling',
		does: "Can't be laid normally. Select it together with the card you lay to smuggle it below. Others may report you!"
	},
	11: {
		name: 'Buuh',
		does: 'Press Buuh! before laying it, or it comes back with a penalty card and the direction of play reverses.'
	},
	12: { name: 'Swap', does: 'Pick a stack: the next player swaps their whole hand with it.' },
	13: { name: 'One more', does: 'Lay another card on a different stack this turn.' },
	100: {
		name: 'Joker',
		does: 'Goes on anything, even a closed stack (it stays closed). You pick the color the next card must have.'
	}
};
