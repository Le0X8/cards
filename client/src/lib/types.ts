// Mirrors server/src/protocol.rs and server/src/game.rs.

export type Card = { id: number; color: number; value: number };

export type Status = 'active' | 'pre_win' | 'won' | 'kicked';
export type Rps = 'rock' | 'paper' | 'scissors';

export type PlayerView = { cards: number; more: boolean; status: Status; reported_by_you: boolean };
export type StackView = {
	id: number;
	top: Card;
	/** Height of the stack, fuzzy like other players' hands: exact below 5, else rounded down. */
	cards: number;
	/** `cards` is rounded ("5+", "10+", ...). */
	more: boolean;
	/** Colors of up to 4 cards below the top, nearest first. */
	below: number[];
	closed: boolean;
	wish: number | null;
};
/** An open chain of 3s (take `count` cards from `from`) or 5s (everyone draws `count`). */
export type Debt = { value: 3 | 5; count: number; from: number; stack: number };

export type PhaseView =
	| {
			kind: 'turn';
			player: number;
			drawn: boolean;
			chain: boolean;
			played: boolean;
			debt: Debt | null;
			used: number[];
			buuh: boolean;
	  }
	| { kind: 'joker_color'; player: number; stack: number }
	| { kind: 'choose_stack'; player: number; target: number; options: number[] }
	| {
			kind: 'rps';
			a: number;
			b: number;
			ties: number;
			a_locked: boolean;
			b_locked: boolean;
			your_hand: Rps | null;
	  }
	| { kind: 'give'; winner: number; loser: number }
	| { kind: 'over' };

export type View = {
	you: number;
	hand: Card[];
	players: PlayerView[];
	stacks: StackView[];
	phase: PhaseView;
	epoch: number;
	ranking: number[] | null;
	/** Cards left in the drawing stack. */
	draw_count: number;
	/** What refills the drawing stack once it's empty. */
	refill: 'closed_stacks' | 'stack' | 'nothing';
	/** Turn counter: 1 at the start, +1 whenever the first player is at their turn again. */
	round: number;
	/** Direction of play: clockwise means up the seat indices (reversed by a forgotten buuh). */
	clockwise: boolean;
};

export type GameEvent =
	| { event: 'turn_started'; player: number }
	| {
			event: 'drew';
			player: number;
			count: number;
			reason: 'turn' | 'timeout' | 'penalty' | 'five';
	  }
	| { event: 'laid'; player: number; stack: number; cards: Card[]; new_stack: boolean }
	| { event: 'exchanged'; player: number; stack: number; laid: Card; took: Card }
	| { event: 'stack_closed'; stack: number }
	| { event: 'three_chain'; from: number; target: number; count: number }
	| { event: 'five_chain'; from: number; target: number; count: number }
	| { event: 'took_cards'; player: number; from: number; count: number }
	| { event: 'rps_started'; a: number; b: number }
	| { event: 'rps_round'; a: number; b: number; hand_a: Rps; hand_b: Rps; winner: number | null }
	| { event: 'rps_no_result'; a: number; b: number }
	| { event: 'gave_cards'; from: number; to: number; count: number }
	/** `removed`: the player's hand was empty, so they took the whole stack and it's gone. */
	| { event: 'swapped'; player: number; stack: number; closed: boolean; removed: boolean }
	| { event: 'joker_color'; stack: number; color: number; random: boolean }
	| { event: 'buuh'; player: number }
	| { event: 'missing_buuh'; player: number }
	| { event: 'reversed'; clockwise: boolean }
	| { event: 'reported'; reporter: number; target: number }
	| { event: 'report_guilty'; target: number; returned: number; penalty: number }
	| { event: 'report_escaped'; target: number }
	| { event: 'report_innocent'; target: number; reporters: number[] }
	| { event: 'pre_win'; player: number }
	| { event: 'pulled_back'; player: number }
	| { event: 'won'; player: number; place: number }
	| { event: 'kicked'; player: number }
	| { event: 'refilled'; from_closed: boolean }
	| { event: 'timeout'; player: number }
	| { event: 'game_over'; ranking: number[] };

export type Action =
	| { kind: 'draw' }
	| { kind: 'pass' }
	| { kind: 'take' }
	| { kind: 'play'; cards: number[]; stack: number | null; smuggle: number[] }
	| { kind: 'color'; color: number }
	| { kind: 'stack'; stack: number }
	| { kind: 'rps'; hand: Rps }
	| { kind: 'give'; cards: number[] }
	| { kind: 'report'; player: number };

export type ClientMsg =
	| { type: 'create'; name: string }
	| { type: 'check'; code: string }
	| { type: 'join'; code: string; name: string }
	| { type: 'reconnect'; token: string }
	| { type: 'leave' }
	| { type: 'kick'; player: number }
	| { type: 'add_bot' }
	| { type: 'start' }
	| { type: 'restart' }
	| { type: 'transfer_host'; player: number }
	| { type: 'settings'; turn_secs: number }
	| { type: 'buuh' }
	| { type: 'afk'; on: boolean }
	| { type: 'action'; epoch: number; action: Action };

export type LobbyPlayer = { id: number; name: string; bot: boolean };
export type SeatInfo = {
	id: number;
	name: string;
	connected: boolean;
	afk: boolean;
	/** Played by the server's bot, not by a person (never connected). */
	bot: boolean;
};
export type RankEntry = { place: number; seat: number; id: number; name: string };

export type LobbyMsg = {
	type: 'lobby';
	code: string;
	host: number;
	players: LobbyPlayer[];
	expires_in_ms: number;
	turn_secs: number;
};
export type GameMsg = {
	type: 'game';
	view: View;
	seats: SeatInfo[];
	events: GameEvent[];
	deadline_ms: number | null;
	paused: boolean;
	/** Player id of the host. */
	host: number;
	turn_ms: number;
	choice_ms: number;
};

export type ServerMsg =
	| { type: 'code_valid'; code: string }
	| { type: 'joined'; code: string; token: string; you: number }
	| LobbyMsg
	| GameMsg
	| { type: 'game_over'; ranking: RankEntry[] }
	| { type: 'host'; host: number }
	| { type: 'aborted'; reason: string }
	| { type: 'lobby_expired' }
	| { type: 'kicked'; reason: string }
	| { type: 'stale'; epoch: number }
	| { type: 'error'; message: string };
