<script lang="ts">
	import Card from '#c/Card.svelte';
	import EventLog from '#c/EventLog.svelte';
	import Ghosts from '#c/Ghosts.svelte';
	import Hand from '#c/Hand.svelte';
	import Seat from '#c/Seat.svelte';
	import Stack from '#c/Stack.svelte';
	import Timer from '#c/Timer.svelte';
	import { conn } from '#lib/net.svelte';
	import { CARD_INFO } from '#lib/cardinfo';
	import {
		canCombine,
		COLOR_NAMES,
		COLORS,
		isWarm,
		splitSelection,
		validTargets,
		type Target
	} from '#lib/rules';
	import { cardSection } from '#lib/rulesdoc';
	import type { Card as CardType, GameMsg, Rps, StackView } from '#lib/types';
	import { no, ok, tip, ui, warning, type TipContent, type TipLine } from '#lib/ui.svelte';
	import { fade, fly } from 'svelte/transition';
	import {
		Coffee,
		CopyPlus,
		Eraser,
		Hand as HandIcon,
		HandFist,
		HandGrab,
		Layers,
		History,
		Lightbulb,
		LightbulbOff,
		LogOut,
		Megaphone,
		Pause,
		RotateCcw,
		RotateCw,
		Scissors,
		SkipForward,
		WifiOff
	} from '@lucide/svelte';

	let { game }: { game: GameMsg } = $props();

	let view = $derived(game.view);
	let me = $derived(view.you);
	let phase = $derived(view.phase);
	let myStatus = $derived(view.players[me].status);
	let name = (p: number) => (p === me ? 'You' : (game.seats[p]?.name ?? `Player ${p + 1}`));

	let selected = $state<number[]>([]);
	let selectedCards = $derived(
		selected
			.map((id) => view.hand.find((c) => c.id === id))
			.filter((c): c is CardType => c !== undefined)
	);
	const AUTO_MOVE_MS = 800;
	let waiting = $derived(conn.sentEpoch === view.epoch);

	let afk = $derived(game.seats[me]?.afk ?? false);
	// While AFK the bot plays for you, and the server refuses your moves.
	let myTurn = $derived(
		phase.kind === 'turn' && phase.player === me && myStatus === 'active' && !afk
	);
	let turn = $derived(phase.kind === 'turn' ? phase : null);
	let canDraw = $derived(
		myTurn && !!turn && !turn.debt && !turn.drawn && !turn.chain && !turn.played && !waiting
	);
	let canPass = $derived(myTurn && !!turn && !turn.debt && (turn.drawn || turn.chain) && !waiting);
	let canTake = $derived(myTurn && !!turn?.debt && !waiting);
	let choosingStack = $derived(
		phase.kind === 'choose_stack' && phase.player === me && !waiting && !afk
	);
	let giving = $derived(phase.kind === 'give' && phase.winner === me && !waiting && !afk);

	let targets = $derived(waiting ? new Set<Target>() : validTargets(view, selectedCards));

	/** Nothing in the hand fits anywhere: the turn can only go on by drawing (or passing after it). */
	let stuck = $derived(
		myTurn &&
			!waiting &&
			!!turn &&
			!turn.debt &&
			!turn.chain &&
			!turn.played &&
			!view.hand.some((c) => c.value !== 10 && validTargets(view, [c]).size > 0)
	);
	/** Draw automatically when no card fits, and pass when the drawn card doesn't fit either. */
	let autoEpoch = -1;
	$effect(() => {
		if (!stuck || !turn) return;
		const epoch = view.epoch;
		const kind = turn.drawn ? 'pass' : 'draw';
		if (autoEpoch === epoch) return;
		// A short pause, so you can see what's happening.
		const timer = setTimeout(() => {
			autoEpoch = epoch;
			conn.action({ kind });
		}, AUTO_MOVE_MS);
		return () => clearTimeout(timer);
	});

	/** Opponents clockwise from your left, spread over an arc above the table. */
	let opponents = $derived.by(() => {
		const n = view.players.length;
		const others = Array.from({ length: n - 1 }, (_, k) => (me + 1 + k) % n);
		return others.map((seat, k) => {
			const angle = Math.PI - ((k + 1) * Math.PI) / others.length + Math.PI / others.length / 2;
			// Relative to the table area above your controls.
			return { seat, x: 50 + 41 * Math.cos(angle), y: 34 - 24 * Math.sin(angle) };
		});
	});

	function awaits(p: number) {
		switch (phase.kind) {
			case 'turn':
			case 'joker_color':
			case 'choose_stack':
				return phase.player === p;
			case 'rps':
				return (phase.a === p && !phase.a_locked) || (phase.b === p && !phase.b_locked);
			case 'give':
				return phase.winner === p;
			default:
				return false;
		}
	}

	function toggle(card: CardType) {
		if (selected.includes(card.id)) {
			selected = selected.filter((id) => id !== card.id);
			return;
		}
		if (giving) {
			// Any 2 cards can be given.
			if (selected.length < 2) selected = [...selected, card.id];
			return;
		}
		const next = [...selectedCards, card];
		if (canCombine(next, view.hand)) {
			selected = next.map((c) => c.id);
		} else {
			// Doesn't go together with the selection: start over with this card,
			// keeping selected 10s, which can be smuggled with any card.
			const tens = card.value === 10 ? [] : selectedCards.filter((c) => c.value === 10);
			selected = [...tens.map((c) => c.id), card.id];
		}
	}

	/** Whether a card could be laid now, on its own or together with the current selection. */
	function playable(card: CardType): boolean {
		if (card.value === 10) {
			// A 10 is useful if some other card can carry it.
			return view.hand.some((c) => c.value !== 10 && validTargets(view, [c]).size > 0);
		}
		const next = [...selectedCards, card];
		if (!canCombine(next, view.hand)) return false;
		const { cards } = splitSelection(next);
		if (cards.length > 1) {
			// Part of a 6 run (maybe not complete yet): playable if its 6 fits somewhere.
			const six = cards.find((c) => c.value === 6);
			const sixes = six ? [six] : view.hand.filter((c) => c.value === 6);
			return sixes.some((c) => validTargets(view, [c]).size > 0);
		}
		return validTargets(view, [card]).size > 0;
	}

	/** How a hand card looks: highlighted, greyed out, or normal (not your turn). */
	function look(card: CardType): 'playable' | 'muted' | 'normal' {
		if (giving) return 'normal';
		if (!myTurn || waiting) return 'normal';
		return playable(card) ? 'playable' : 'muted';
	}

	function play(target: Target) {
		const { cards, smuggle } = splitSelection(selectedCards);
		conn.action({
			kind: 'play',
			cards: cards.map((c) => c.id),
			stack: target === 'new' ? null : target,
			smuggle: smuggle.map((c) => c.id)
		});
		selected = [];
	}

	function pickStack(id: number) {
		if (choosingStack) conn.action({ kind: 'stack', stack: id });
		else play(id);
	}

	function give() {
		conn.action({ kind: 'give', cards: selected });
		selected = [];
	}

	let phaseText = $derived.by(() => {
		switch (phase.kind) {
			case 'turn':
				if (!myTurn) return `${name(phase.player)}'s turn`;
				if (phase.debt?.value === 5)
					return `Let everyone draw ${plural(phase.debt.count, 'card')}, or stack a 5 on the same stack`;
				if (phase.debt)
					return `Take ${plural(phase.debt.count, 'card')} from ${name(phase.debt.from)}, or stack a 3 on the same stack`;
				if (phase.chain) return 'Lay another card on a different stack, or pass';
				if (phase.drawn) return 'Lay any card, or pass';
				return 'Your turn: lay a card or draw';
			case 'joker_color':
				return phase.player === me
					? 'Pick a color for your joker'
					: `${name(phase.player)} picks a color`;
			case 'choose_stack':
				return phase.player === me
					? `Pick a stack for ${name(phase.target)} to swap their hand with`
					: `${name(phase.player)} picks a stack for ${name(phase.target)}`;
			case 'rps':
				return `Rock paper scissors: ${name(phase.a)} vs ${name(phase.b)}${phase.ties ? ` (${phase.ties} tie${phase.ties === 1 ? '' : 's'})` : ''}`;
			case 'give':
				return phase.winner === me
					? `Pick 2 cards to give to ${name(phase.loser)}`
					: `${name(phase.winner)} gives 2 cards to ${name(phase.loser)}`;
			case 'over':
				return 'Game over';
		}
	});

	let banner = $derived(
		myStatus === 'won'
			? `You finished! · ${phaseText}`
			: myStatus === 'pre_win'
				? `Pre-win, waiting for reports · ${phaseText}`
				: phaseText
	);

	const rpsHands: { hand: Rps; icon: typeof Scissors }[] = [
		{ hand: 'rock', icon: HandFist },
		{ hand: 'paper', icon: HandIcon },
		{ hand: 'scissors', icon: Scissors }
	];
	let rpsMine = $derived(
		phase.kind === 'rps' && (phase.a === me || phase.b === me) && !afk
			? { locked: phase.a === me ? phase.a_locked : phase.b_locked, hand: phase.your_hand }
			: null
	);
	const swatches: Record<number, string> = {
		1: 'bg-red-500',
		2: 'bg-yellow-400',
		3: 'bg-green-600',
		4: 'bg-sky-600'
	};

	/** Small screens: the event log as a sheet. */
	let logOpen = $state(false);
	let isHost = $derived(game.seats[me]?.id === game.host);
	/** The host's restart button asks once more before aborting the game. */
	let confirmRestart = $state(false);
	/** Small screens: opponents in a row instead of an arc. */
	let innerWidth = $state(1024);
	let narrow = $derived(innerWidth < 640);
	/** Touch screens have no hover or right click. */
	const coarse = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;

	let refillText = $derived(
		{
			closed_stacks: 'When it runs out, the closed stacks get shuffled into it.',
			stack:
				'When it runs out, a random stack gives up all cards except its top card. There are no closed stacks to reshuffle.',
			nothing:
				'When it runs out, nothing can refill it: every stack has only one card and none is closed. Drawing gives you nothing.'
		}[view.refill]
	);

	const capitalize = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
	const cardLabel = (c: CardType) =>
		c.value === 100 ? 'Joker' : capitalize(`${COLOR_NAMES[c.color]} ${c.value}`);
	const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;

	/** Tooltip for a card in your hand: what it does and what it can do right now. */
	function describeCard(card: CardType): TipContent {
		const info = CARD_INFO[card.value];
		const lines: TipLine[] = [info.does];
		if (myTurn && !waiting && phase.kind === 'turn') {
			if (card.value === 10) {
				lines.push('Select it together with the card you lay to smuggle it below that card.');
			} else {
				const fits = validTargets(view, [card]);
				if (fits.has('new')) lines.push(ok('Opens a new stack right now'));
				else if (fits.size) lines.push(ok(`Fits on ${plural(fits.size, 'stack')} right now`));
				else if (phase.debt)
					lines.push(
						no(
							phase.debt.value === 5
								? 'First let everyone draw, or stack a 5 on the glowing stack'
								: 'First take the cards, or stack a 3 on the glowing stack'
						)
					);
				else lines.push(no("Doesn't fit on any stack right now"));
			}
			if (card.value === 11 && !phase.buuh) lines.push(warning('Press Buuh! before laying it'));
		}
		if (
			card.value === 7 &&
			view.stacks.some((s) => !s.closed && s.top.value === 6 && s.top.color === card.color)
		) {
			lines.push(
				warning(`There is a ${COLOR_NAMES[card.color]} 6 on the table: this 7 on it wins!`)
			);
		}
		return {
			title: `${cardLabel(card)}: ${info.name}`,
			lines,
			card,
			section: cardSection(card.value)
		};
	}

	/** Tooltip for a stack: what may go on it next. */
	function describeStack(stack: StackView): TipContent {
		const top = stack.top;
		const lines: TipLine[] = [];
		if (stack.closed)
			lines.push(
				no(
					stack.top.value === 100 && stack.wish
						? `Closed: only a joker can be laid here (the ${COLOR_NAMES[stack.wish]} wish stays, but the stack stays closed)`
						: 'Closed: only a joker can be laid here (it stays closed)'
				)
			);
		else if (top.value === 100)
			lines.push(
				stack.wish
					? `Next card must be ${COLOR_NAMES[stack.wish]}`
					: 'The joker color is being picked'
			);
		else if (top.value === 4)
			lines.push(
				`Next card must be ${isWarm(top.color) ? 'cold (green or blue)' : 'warm (red or yellow)'}, any value`
			);
		else if (top.value === 1 || top.value === 10)
			lines.push(`Next card: ${COLOR_NAMES[top.color]} (a ${top.value} can't be laid on top)`);
		else lines.push(`Next card: ${COLOR_NAMES[top.color]}, or any ${top.value}`);
		if (top.value === 6 && !stack.closed)
			lines.push(warning(`A ${COLOR_NAMES[top.color]} 7 laid on this 6 wins instantly`));
		if (top.value === 1 && stack.below.length === 0 && !stack.closed)
			lines.push('An 8 swapped with this lone 1 gives you the 1 back');
		if (targets.has(stack.id)) lines.push(ok('Click to lay your selection here'));
		else if (choosingStack)
			lines.push(
				ok(
					`Click to make ${phase.kind === 'choose_stack' ? name(phase.target) : ''} swap hands with this stack`
				)
			);
		lines.push(`Top card: ${cardLabel(top)} (${CARD_INFO[top.value].name})`);
		lines.push(stack.more ? `${stack.cards}+ cards` : plural(stack.cards, 'card'));
		return {
			title: stack.closed ? 'Closed stack' : 'Stack',
			lines,
			section: cardSection(top.value)
		};
	}

	const waitingTips = [
		coarse
			? 'Press and hold a card to see what it does.'
			: 'Hover over a card to see what it does. Right-click it for the full rule.',
		'Watch the stacks: if new colors show up below a laid card, someone may have smuggled a 10. Report them with the flag next to their name (wrong reports cost 2 cards).',
		'A 6 on top of a stack is dangerous: a 7 of the same color laid on it wins instantly.',
		'Open the rules any time with the Rules button or the ? key.'
	];

	/** A helper line explaining what to do in the current phase. */
	let hint = $derived.by((): string | null => {
		if (phase.kind === 'over') return null;
		if (myStatus === 'won')
			return 'You can keep watching. The game ends when only one player is left.';
		// In pre-win you may still have to play rock paper scissors (and give cards).
		if (myStatus === 'pre_win' && !rpsMine && !giving)
			return "If nobody catches you smuggling before your next turn, you've won. Watch out: a 9 or 12 from the player before you can still pull you back into the game, and so can a 3 or 5 if your hand is empty.";
		if (myStatus !== 'active' && myStatus !== 'pre_win') return null;
		switch (phase.kind) {
			case 'turn': {
				if (!myTurn) return waitingTips[phase.player % waitingTips.length];
				if (phase.debt?.value === 5)
					return `Click "Everyone draws" to make everyone draw ${plural(phase.debt.count, 'card')} and then play normally, or lay a 5 on the glowing stack to pass it on with twice as many cards.`;
				if (phase.debt)
					return `Click "Take" to take ${plural(phase.debt.count, 'random card')} from ${name(phase.debt.from)} and then play normally, or lay a 3 on the glowing stack to pass it on with one more card.`;
				if (phase.chain)
					return "Your 13 lets you lay one more card on a stack you haven't used this turn. Or click Pass.";
				if (selectedCards.length) {
					const { cards, smuggle } = splitSelection(selectedCards);
					if (!cards.length)
						return 'A 10 can only be smuggled: also select the card you want to lay, the 10 goes below it.';
					if (cards.some((c) => c.value === 11) && !phase.buuh)
						return 'Press Buuh! before laying the 11, or it comes back with a penalty card.';
					if (targets.size === 0) {
						if (cards.length > 1)
							return 'Several cards only work as a 6 run: the 6 and consecutive lower values (e.g. 6, 5, 4).';
						return "This doesn't fit anywhere: you need the same color or value as a stack's top card. Click it again to unselect it.";
					}
					if (cards.length === 1 && cards[0].value === 6)
						return 'Click a glowing stack. You can also select a 5 (and 4, 3, ...) to lay them as a run on top of the 6.';
					const smuggling = smuggle.length
						? ` Your ${plural(smuggle.length, '10')} will be smuggled below it. Hope nobody notices!`
						: '';
					return `Click a glowing stack to lay it.${smuggling}`;
				}
				if (phase.drawn)
					return view.draw_count === 0 && view.refill === 'nothing'
						? 'The drawing stack is empty and nothing can refill it, so you may not have gotten a card. Lay a card that fits, or click Pass.'
						: 'You drew a card. Lay any card that fits, or click Pass.';
				const anyFits = view.hand.some((c) => c.value !== 10 && validTargets(view, [c]).size > 0);
				const tens = view.hand.some((c) => c.value === 10)
					? ' Got a 10? Select it along with another card to smuggle it.'
					: '';
				const dry = view.draw_count === 0 && view.refill === 'nothing';
				if (anyFits)
					return `Click a card that isn't greyed out, then a glowing stack.${dry ? " The drawing stack is empty and can't be refilled, drawing gives you nothing." : ' Or click the drawing stack to draw.'}${tens}`;
				return dry
					? 'None of your cards fit, and the drawing stack is empty with nothing to refill it, so you draw nothing and pass.'
					: 'None of your cards fit right now, so you draw a card automatically.';
			}
			case 'joker_color':
				return phase.player === me ? 'Pick the color the next card on your joker must have.' : null;
			case 'choose_stack':
				if (phase.player !== me) return null;
				if (view.players[phase.target].status === 'pre_win')
					return `Click a glowing stack: ${name(phase.target)} takes all its cards, which pulls them out of pre-win back into the game. Their hand becomes the stack (no hand, no stack).`;
				return `Click a glowing stack: ${name(phase.target)} takes all its cards, and their hand becomes the stack. Big stacks hurt!`;
			case 'rps':
				if (!rpsMine || rpsMine.locked) return null;
				return `Pick rock, paper or scissors. The winner gives the loser 2 cards of their choice.${myStatus === 'pre_win' ? ' If you lose, those cards pull you back into the game.' : ''}`;
			case 'give':
				return phase.winner === me
					? `You won! Click 2 cards in your hand for ${name(phase.loser)} to take, then click Give.`
					: null;
			default:
				return null;
		}
	});

	/** The most recent thing that happened, shown above the controls. */
	let latest = $derived.by(() => {
		for (let i = conn.log.length - 1; i >= 0; i--)
			if (conn.log[i].kind !== 'turn') return conn.log[i];
		return null;
	});
	let canReport = (p: number) =>
		myStatus === 'active' && ['active', 'pre_win'].includes(view.players[p].status);
</script>

<svelte:window bind:innerWidth />

<div
	class="relative flex h-full w-full flex-col overflow-hidden bg-[radial-gradient(ellipse_at_center,#166534_0%,#14532d_55%,#052e16_100%)] perspective-distant"
>
	<!-- The table: opponents around, stacks in the middle -->
	<div class="relative mt-12 min-h-0 flex-1">
		{#if narrow}
			<!-- Small screens: opponents in a row, in turn order from your left -->
			<div class="flex justify-center gap-1 overflow-x-auto px-2 pt-1">
				{#each opponents as o (o.seat)}
					<Seat
						compact
						seat={o.seat}
						info={game.seats[o.seat]}
						player={view.players[o.seat]}
						x={0}
						y={0}
						active={awaits(o.seat)}
						buuh={!!conn.buuhs[o.seat]}
						canReport={canReport(o.seat)}
						onreport={() => conn.action({ kind: 'report', player: o.seat })}
						host={game.seats[o.seat]?.id === game.host}
					/>
				{/each}
			</div>
		{/if}
		<!-- Important events, highlighted above the table for a few seconds -->
		<div
			class="pointer-events-none absolute top-[40%] left-1/2 z-50 flex w-[min(90%,32rem)] -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-1.5"
		>
			{#each conn.highlights as h (h.id)}
				<div
					class="rounded-full bg-amber-300 px-4 py-1.5 text-center text-sm font-semibold text-zinc-900 shadow-xl sm:text-base"
					in:fly={{ y: -12, duration: 250 }}
					out:fade={{ duration: 300 }}
				>
					{h.text}
				</div>
			{/each}
		</div>
		{#each narrow ? [] : opponents as o (o.seat)}
			<Seat
				seat={o.seat}
				info={game.seats[o.seat]}
				player={view.players[o.seat]}
				x={o.x}
				y={o.y}
				active={awaits(o.seat)}
				buuh={!!conn.buuhs[o.seat]}
				canReport={canReport(o.seat)}
				onreport={() => conn.action({ kind: 'report', player: o.seat })}
				host={game.seats[o.seat]?.id === game.host}
			/>
		{/each}

		<div
			class="absolute top-[64%] left-1/2 flex w-[min(94%,52rem)] -translate-x-1/2 -translate-y-1/2 flex-wrap items-start justify-center gap-x-4 gap-y-6 sm:gap-x-6 sm:gap-y-8"
			data-center
		>
			<div
				class="rounded-xl"
				use:tip={() => ({
					title: `Drawing stack: ${plural(view.draw_count, 'card')}`,
					lines: [
						view.draw_count === 0 ? warning(`Empty. ${refillText}`) : refillText,
						canDraw
							? ok('Click to draw a card')
							: 'On your turn, click it to draw a card instead of laying one.'
					],
					section: 'the-drawing-stack'
				})}
			>
				<button
					type="button"
					class={[
						'relative h-24 w-16 rounded-xl',
						canDraw && 'cursor-pointer ring-4 ring-white/70 ring-offset-2 ring-offset-emerald-900'
					]}
					disabled={!canDraw}
					onclick={() => conn.action({ kind: 'draw' })}
					data-deck
				>
					{#if view.draw_count > 0}
						<!-- Thinner pile for fewer cards -->
						{#each [2, 1, 0].filter((o) => o < view.draw_count) as offset (offset)}
							<div class="absolute" style:top="{-offset * 3}px" style:left="{-offset * 2}px">
								<Card faceUp={false} size="md" />
							</div>
						{/each}
					{:else}
						<div
							class="absolute inset-0 flex items-center justify-center rounded-xl border-[3px] border-dashed border-white/40 p-1 text-center text-[0.65rem] leading-tight text-white/70"
						>
							{view.refill === 'nothing' ? 'empty' : 'empty, refills'}
						</div>
					{/if}
					<span
						class={[
							'absolute -right-2 -bottom-2 z-10 rounded-full px-1.5 text-xs font-bold tabular-nums shadow',
							view.draw_count === 0
								? 'bg-red-600 text-white'
								: view.draw_count < 6
									? 'bg-amber-300 text-zinc-900'
									: 'bg-zinc-900 text-white'
						]}
					>
						{view.draw_count}
					</span>
				</button>
			</div>
			<div class="h-24 w-px self-center bg-white/20"></div>
			{#each view.stacks as stack (stack.id)}
				{@const isOption =
					phase.kind === 'choose_stack' && choosingStack && phase.options.includes(stack.id)}
				<Stack
					{stack}
					target={isOption || targets.has(stack.id)}
					muted={(choosingStack && !isOption) ||
						(!choosingStack && selected.length > 0 && !targets.has(stack.id))}
					onpick={() => pickStack(stack.id)}
					describe={() => describeStack(stack)}
				/>
			{/each}
			{#if targets.has('new')}
				<button
					type="button"
					class="flex h-24 w-16 glow cursor-pointer items-center justify-center rounded-xl border-4 border-dashed border-white/70 text-sm text-white/80 hover:bg-white/10"
					onclick={() => play('new')}
				>
					new stack
				</button>
			{/if}
		</div>
	</div>

	<!-- Your area: status, choices, controls and hand -->
	<div class="flex shrink-0 flex-col items-center gap-1.5 pb-2 sm:gap-2 sm:pb-3">
		<div class="h-5 px-2 text-center text-xs text-white/80 sm:h-6 sm:text-sm">
			{#if latest}
				{#key latest.id}
					<span in:fade={{ duration: 300 }}>{latest.text}</span>
				{/key}
			{/if}
		</div>
		<div
			class="mx-2 flex flex-wrap items-center justify-center gap-x-3 gap-y-1 rounded-2xl bg-black/40 px-3 py-1.5 text-sm sm:rounded-full sm:px-4 sm:text-base"
		>
			<span
				class="flex items-center gap-1 text-white/60"
				title={`Turn counter. Play goes ${view.clockwise ? 'clockwise' : 'counter-clockwise'}.`}
			>
				{#if view.clockwise}<RotateCw size={14} />{:else}<RotateCcw size={14} />{/if}
				Turn {view.round}
			</span>
			<span class={['text-center font-semibold', awaits(me) && 'text-amber-300']}>{banner}</span>
			{#if awaits(me) || phase.kind !== 'over'}
				<Timer
					deadlineMs={game.paused ? null : game.deadline_ms}
					receivedAt={conn.receivedAt}
					total={phase.kind === 'turn' ? game.turn_ms : game.choice_ms}
				/>
			{/if}
		</div>
		{#if afk && (myStatus === 'active' || myStatus === 'pre_win')}
			<div
				class="mx-2 flex items-center gap-3 rounded-xl bg-zinc-200 px-4 py-2 text-sm text-zinc-900 shadow-xl"
			>
				<span class="flex items-center gap-2 font-semibold">
					<Coffee size={16} /> You're AFK: a bot is playing for you.
				</span>
				<button
					type="button"
					class="rounded-lg bg-zinc-900 px-3 py-1 font-semibold text-white"
					onclick={() => conn.send({ type: 'afk', on: false })}
				>
					I'm back
				</button>
			</div>
		{/if}
		<!-- Choices -->
		{#if phase.kind === 'joker_color' && phase.player === me && !waiting && !afk}
			<div class="flex gap-3 rounded-2xl bg-black/70 p-3 shadow-xl">
				{#each COLORS as color (color)}
					<button
						type="button"
						class={[
							'size-12 rounded-full border-4 border-white/80 hover:scale-110',
							swatches[color]
						]}
						onclick={() => conn.action({ kind: 'color', color })}
						aria-label="Color {COLOR_NAMES[color]}"
					></button>
				{/each}
			</div>
		{:else if rpsMine}
			<div class="flex items-center gap-3 rounded-2xl bg-black/70 p-3 shadow-xl">
				{#if rpsMine.locked || waiting}
					{@const mine = rpsHands.find((h) => h.hand === rpsMine.hand)}
					<span class="flex items-center gap-2 px-2">
						Locked in {#if mine}<mine.icon size={20} />{/if} · waiting...
					</span>
				{:else}
					{#each rpsHands as h (h.hand)}
						<button
							type="button"
							class="flex size-14 items-center justify-center rounded-xl bg-white/10 hover:scale-110 hover:bg-white/20"
							onclick={() => conn.action({ kind: 'rps', hand: h.hand })}
							title={h.hand}
							aria-label={h.hand}
						>
							<h.icon size={30} />
						</button>
					{/each}
				{/if}
			</div>
		{:else if giving}
			<button
				type="button"
				class="btn-primary rounded-xl px-5 py-2 shadow-xl"
				disabled={selected.length !== 2}
				onclick={give}
			>
				Give {selected.length}/2 cards
			</button>
		{/if}
		{#if ui.hints && hint}
			<p
				class="flex max-w-2xl items-start gap-1.5 px-3 text-xs text-emerald-100/90 sm:px-4 sm:text-sm"
			>
				<Lightbulb size={16} class="mt-px shrink-0" />
				<span>{hint}</span>
			</p>
		{/if}
		<div class="flex flex-wrap items-center justify-center gap-1.5 px-2 sm:gap-2">
			{#if canTake}
				<button
					type="button"
					class="flex btn-primary items-center gap-1.5 rounded-xl px-3 py-1.5 text-sm sm:px-4 sm:py-2 sm:text-base"
					onclick={() => conn.action({ kind: 'take' })}
				>
					{#if turn?.debt?.value === 5}
						<Layers size={16} /> Everyone draws {turn.debt.count}
					{:else}
						<HandGrab size={16} /> Take {turn?.debt?.count} from {name(turn?.debt?.from ?? 0)}
					{/if}
				</button>
			{/if}
			<button
				type="button"
				class="flex btn items-center gap-1.5"
				disabled={!canDraw}
				onclick={() => conn.action({ kind: 'draw' })}
			>
				<CopyPlus size={16} /> Draw
			</button>
			<button
				type="button"
				class="flex btn items-center gap-1.5"
				disabled={!canPass}
				onclick={() => conn.action({ kind: 'pass' })}
			>
				<SkipForward size={16} /> Pass
			</button>
			<button
				type="button"
				class={[
					'flex btn items-center gap-1.5',
					myTurn && turn?.buuh && 'bg-white! text-zinc-900!'
				]}
				onclick={() => conn.send({ type: 'buuh' })}
				title="Say buuh (needed before laying an 11)"
			>
				<Megaphone size={16} /> Buuh!
			</button>
			<button
				type="button"
				class={['flex btn items-center gap-1.5', afk && 'bg-zinc-200! text-zinc-900!']}
				onclick={() => conn.send({ type: 'afk', on: !afk })}
				title="A bot plays for you while you're AFK"
			>
				<Coffee size={16} /> AFK
			</button>
			{#if selected.length > 0}
				<button
					type="button"
					class="flex btn items-center gap-1.5"
					onclick={() => (selected = [])}
					title="Clear selection"
				>
					<Eraser size={16} /> <span class="hidden sm:inline">Clear</span>
				</button>
			{/if}
			<span class="px-1 text-xs text-white/60 sm:px-2 sm:text-sm">
				{plural(view.hand.length, 'card')}
			</span>
		</div>
		<!-- Keep clear of the event log on wide screens -->
		<div class="w-full lg:px-[18.5rem]">
			<Hand cards={view.hand} {selected} {look} ontoggle={toggle} describe={describeCard} />
		</div>
	</div>

	<EventLog entries={conn.log} sheetOpen={logOpen} onclose={() => (logOpen = false)} />

	<div class="absolute top-3 right-3 z-40 flex items-center gap-2 text-xs">
		{#if !conn.online}
			<span class="flex items-center gap-1 rounded bg-red-800 px-2 py-1">
				<WifiOff size={14} /> reconnecting...
			</span>
		{/if}
		<button
			type="button"
			class="flex btn items-center gap-1.5 py-1! text-xs! lg:hidden"
			onclick={() => (logOpen = true)}
			title="What happened"
		>
			<History size={16} />
		</button>
		<button
			type="button"
			class={['flex btn items-center gap-1.5 py-1! text-xs!', !ui.hints && 'opacity-60']}
			onclick={() => ui.toggleHints()}
			title="Show or hide the helper texts"
		>
			{#if ui.hints}<Lightbulb size={16} />{:else}<LightbulbOff size={16} />{/if}
			<span class="hidden sm:inline">Hints {ui.hints ? 'on' : 'off'}</span>
		</button>
		{#if isHost && !conn.ended}
			{#if confirmRestart}
				<button
					type="button"
					class="flex btn items-center gap-1.5 bg-red-800! py-1! text-xs! hover:bg-red-700!"
					onclick={() => {
						confirmRestart = false;
						conn.send({ type: 'restart' });
					}}
				>
					<RotateCcw size={16} /> End this game?
				</button>
				<button
					type="button"
					class="btn py-1! text-xs!"
					onclick={() => (confirmRestart = false)}
					aria-label="Cancel"
				>
					No
				</button>
			{:else}
				<button
					type="button"
					class="flex btn items-center gap-1.5 py-1! text-xs!"
					onclick={() => (confirmRestart = true)}
					title="End this game and go back to the lobby (host only)"
				>
					<RotateCcw size={16} /> <span class="hidden sm:inline">Restart</span>
				</button>
			{/if}
		{/if}
		<button
			type="button"
			class="flex btn items-center gap-1.5 py-1! text-xs!"
			onclick={() => conn.leave()}
			title="Leave the game (a bot plays for you until you come back)"
		>
			<LogOut size={16} /> <span class="hidden sm:inline">Leave</span>
		</button>
	</div>

	{#if game.paused}
		<div
			class="absolute top-14 left-1/2 z-40 flex -translate-x-1/2 items-center gap-2 rounded-xl bg-black/70 px-4 py-2 text-sm"
		>
			<Pause size={16} /> Game paused: waiting for players to come back
		</div>
	{/if}

	<Ghosts />
</div>
