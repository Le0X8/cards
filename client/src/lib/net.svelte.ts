// The connection to the server and everything it told us.

import { choreograph } from './choreo';
import { cardLabel, info, warn } from './debug';
import { describe, IMPORTANT, involves } from './events';
import type { Action, ClientMsg, GameMsg, LobbyMsg, RankEntry, ServerMsg } from './types';

export type LogEntry = { id: number; text: string; kind: 'turn' | 'mine' | 'other' };

const TOKEN_KEY = 'cards-token';
/** How long an important event stays highlighted above the table. */
const HIGHLIGHT_MS = 4500;
const BUUH_SHOWN_MS = 1500;
/** If the server doesn't answer an action within this time, the buttons are unlocked again. */
const ACTION_TIMEOUT_MS = 4000;
/** Reconnecting: first retry after this, doubling up to the maximum. */
const RETRY_FIRST_MS = 250;
const RETRY_MAX_MS = 1000;
/** Give up on a connection attempt that hangs after this long, and try again. */
const CONNECT_TIMEOUT_MS = 4000;

export type Ended =
	| { kind: 'game_over'; ranking: RankEntry[] }
	| { kind: 'aborted'; reason: string }
	| { kind: 'kicked'; reason: string };

const DEFAULT_PORT = '16767';

/**
 * The game server address, set at build time:
 * - `VITE_SERVER_HOST`: its hostname (default: the host this page was loaded from,
 *   e.g. localhost during development, or the computer's address when opened on a phone)
 * - `VITE_SERVER_PORT`: its port (default 16767)
 * - `VITE_SERVER_URL`: the whole URL instead, e.g. `wss://example.com/cards`
 * The page's protocol decides between ws:// and wss://.
 */
function serverUrl(): string {
	const env = import.meta.env;
	const url = env.VITE_SERVER_URL as string | undefined;
	if (url) return url;
	const host = (env.VITE_SERVER_HOST as string | undefined) || location.hostname;
	const port = (env.VITE_SERVER_PORT as string | undefined) || DEFAULT_PORT;
	const protocol = location.protocol === 'https:' ? 'wss' : 'ws';
	return `${protocol}://${host}:${port}`;
}

class Connection {
	online = $state(false);
	you = $state<number | null>(null);
	code = $state<string | null>(null);
	lobby = $state<LobbyMsg | null>(null);
	/** Player id of the host (lobby and game). */
	host = $state<number | null>(null);
	game = $state<GameMsg | null>(null);
	ended = $state<Ended | null>(null);
	toast = $state<string | null>(null);
	/** `performance.now()` when the last game message arrived (for the timer). */
	receivedAt = $state(0);
	/** The epoch of the last action sent, to avoid sending twice for the same state. */
	sentEpoch = $state(-1);
	log = $state<LogEntry[]>([]);
	/** Important events currently highlighted above the table. */
	highlights = $state<LogEntry[]>([]);
	/** Seats that just said "buuh". */
	buuhs = $state<Record<number, boolean>>({});
	/** An invite link in the address bar is only used once (not again after leaving). */
	inviteUsed = false;

	#ws: WebSocket | null = null;
	#retries = 0;
	#started = false;
	#retryTimer: ReturnType<typeof setTimeout> | undefined;
	#connectTimer: ReturnType<typeof setTimeout> | undefined;
	#logId = 0;
	#watchdog: ReturnType<typeof setTimeout> | undefined;
	#checking: ((valid: boolean) => void) | null = null;

	start() {
		if (this.#started) return;
		this.#started = true;
		// Browsers slow down timers in background tabs (Chrome to once a minute), so a
		// retry scheduled there can fire long after the tab is back. Reconnect right
		// away when the page becomes usable again or the network comes back.
		const wake = (why: string) => () => this.#wake(why);
		document.addEventListener('visibilitychange', () => {
			if (document.visibilityState === 'visible') this.#wake('tab visible again');
		});
		window.addEventListener('focus', wake('window focused'));
		window.addEventListener('online', wake('network back'));
		window.addEventListener('pageshow', wake('page shown'));
		this.#open();
	}

	/** Connect now if there's no open or pending connection. */
	#wake(why: string) {
		const state = this.#ws?.readyState;
		if (state === WebSocket.OPEN || state === WebSocket.CONNECTING) return;
		info(`${why}, reconnecting now`);
		this.#retries = 0;
		this.#open();
	}

	#open() {
		clearTimeout(this.#retryTimer);
		clearTimeout(this.#connectTimer);
		const ws = new WebSocket(serverUrl());
		this.#ws = ws;
		const started = performance.now();
		info('connecting to', ws.url);
		// A connection attempt can hang (e.g. packets silently dropped); don't wait for
		// the browser's own timeout, which can take half a minute.
		this.#connectTimer = setTimeout(() => {
			if (ws.readyState === WebSocket.CONNECTING) {
				warn(`no connection after ${CONNECT_TIMEOUT_MS}ms, trying again`);
				ws.close();
			}
		}, CONNECT_TIMEOUT_MS);
		ws.onopen = () => {
			clearTimeout(this.#connectTimer);
			this.online = true;
			this.#retries = 0;
			// Anything sent before is lost with the old connection.
			this.#unlock('connection (re)opened');
			const token = localStorage.getItem(TOKEN_KEY);
			info(
				`connected in ${Math.round(performance.now() - started)}ms`,
				token ? '(reconnecting with saved token)' : ''
			);
			if (token) this.send({ type: 'reconnect', token });
		};
		ws.onmessage = (ev) => this.#handle(JSON.parse(String(ev.data)) as ServerMsg);
		ws.onclose = (ev) => {
			clearTimeout(this.#connectTimer);
			// A replaced connection (after a timeout or wake-up) doesn't schedule anything.
			if (this.#ws !== ws) return;
			this.online = false;
			this.#ws = null;
			const delay = Math.min(RETRY_MAX_MS, RETRY_FIRST_MS * 2 ** this.#retries++);
			warn(`connection closed (code ${ev.code}), retrying in ${delay}ms`);
			this.#retryTimer = setTimeout(() => this.#open(), delay);
		};
	}

	send(msg: ClientMsg): boolean {
		if (this.#ws?.readyState !== WebSocket.OPEN) {
			warn('not connected, dropped', msg);
			return false;
		}
		if (msg.type !== 'action') info('send', msg);
		this.#ws.send(JSON.stringify(msg));
		return true;
	}

	#unlock(reason: string) {
		clearTimeout(this.#watchdog);
		if (this.sentEpoch !== -1) info(`unlocking actions: ${reason}`);
		this.sentEpoch = -1;
	}

	action(action: Action) {
		const game = this.game;
		if (!game) return;
		const epoch = game.view.epoch;
		if (action.kind !== 'report') {
			if (this.sentEpoch === epoch) {
				warn('already sent an action for this state, waiting for the server', action);
				return;
			}
			this.sentEpoch = epoch;
		}
		info(`send action at epoch ${epoch}:`, describeAction(action, game));
		if (!this.send({ type: 'action', epoch, action })) {
			this.#unlock('not connected');
			this.toast = 'Not connected, try again in a moment';
			return;
		}
		if (action.kind !== 'report') {
			clearTimeout(this.#watchdog);
			this.#watchdog = setTimeout(() => {
				if (this.sentEpoch === epoch && this.game?.view.epoch === epoch) {
					warn(`no answer to the action at epoch ${epoch} after ${ACTION_TIMEOUT_MS}ms`);
					this.#unlock('server did not answer');
				}
			}, ACTION_TIMEOUT_MS);
		}
	}

	/** Asks the server whether an invite code belongs to an open lobby. */
	check(code: string): Promise<boolean> {
		this.#checking?.(false);
		return new Promise((resolve) => {
			this.#checking = resolve;
			if (!this.send({ type: 'check', code })) {
				this.#checking = null;
				resolve(false);
			}
		});
	}

	/** Leave the lobby (or the game, which counts as a disconnect). */
	leave() {
		this.send({ type: 'leave' });
		this.home();
	}

	/** Back to the start screen. */
	home() {
		localStorage.removeItem(TOKEN_KEY);
		this.you = null;
		this.code = null;
		this.lobby = null;
		this.host = null;
		this.game = null;
		this.ended = null;
		this.log = [];
		this.highlights = [];
		this.sentEpoch = -1;
	}

	#handle(msg: ServerMsg) {
		if (msg.type === 'game') this.#logGame(msg);
		else info('received', msg);
		switch (msg.type) {
			case 'code_valid':
				this.#checking?.(true);
				this.#checking = null;
				break;
			case 'joined':
				this.inviteUsed = true;
				this.you = msg.you;
				this.code = msg.code;
				this.ended = null;
				localStorage.setItem(TOKEN_KEY, msg.token);
				break;
			case 'lobby':
				if (this.game) {
					// The host started a new round: back to the lobby.
					this.game = null;
					this.ended = null;
					this.log = [];
					this.highlights = [];
					this.sentEpoch = -1;
					this.toast = null;
				}
				this.lobby = msg;
				this.host = msg.host;
				break;
			case 'host':
				this.host = msg.host;
				break;
			case 'game':
				if (msg.view.epoch !== this.game?.view.epoch) this.#unlock('new game state');
				choreograph(this.game, msg);
				this.#record(msg);
				this.game = msg;
				this.host = msg.host;
				this.lobby = null;
				this.receivedAt = performance.now();
				break;
			case 'game_over':
				// The token stays: the host may start a new round in the same lobby.
				this.ended = { kind: 'game_over', ranking: msg.ranking };
				break;
			case 'aborted':
				this.ended = { kind: 'aborted', reason: msg.reason };
				localStorage.removeItem(TOKEN_KEY);
				break;
			case 'kicked':
				if (this.game) {
					this.ended = { kind: 'kicked', reason: msg.reason };
					localStorage.removeItem(TOKEN_KEY);
				} else {
					this.home();
					this.toast = `You were kicked: ${msg.reason}`;
				}
				break;
			case 'lobby_expired':
				this.home();
				this.toast = 'The lobby expired';
				break;
			case 'stale':
				this.#unlock('the server had a newer state (stale action)');
				break;
			case 'error':
				this.#checking?.(false);
				this.#checking = null;
				this.#unlock('server reported an error');
				if (msg.message === 'unknown token') this.home();
				else this.toast = msg.message;
				break;
		}
	}

	#logGame(msg: GameMsg) {
		const v = msg.view;
		const p = v.phase;
		const who = (i: number) => (i === v.you ? 'you' : (msg.seats[i]?.name ?? `seat ${i}`));
		const phase =
			p.kind === 'turn'
				? `${p.player === v.you ? 'your' : `${who(p.player)}'s`} turn (drawn ${p.drawn}, played ${p.played}, chain ${p.chain}, debt ${p.debt ? `${p.debt.count} from ${who(p.debt.from)}` : 'none'})`
				: p.kind;
		info(
			`game update, epoch ${v.epoch}: ${phase} | drawing stack ${v.draw_count} (refill: ${v.refill}) | ` +
				`stacks ${v.stacks.map((s) => `#${s.id} ${cardLabel(s.top)}${s.closed ? ' closed' : ''}`).join(', ')} | ` +
				`your hand (${v.hand.length}) ${v.hand.map((c) => cardLabel(c)).join(', ')}` +
				(msg.paused ? ' | PAUSED' : '') +
				(msg.deadline_ms !== null ? ` | ${Math.round(msg.deadline_ms / 1000)}s left` : '')
		);
		for (const e of msg.events) info('  event', e);
	}

	#record(msg: GameMsg) {
		const me = msg.view.you;
		const name = (p: number) => (p === me ? 'You' : (msg.seats[p]?.name ?? `Player ${p + 1}`));
		const lines: LogEntry[] = [];
		for (const e of msg.events) {
			const text = describe(e, name);
			if (text === null) continue;
			const kind = e.event === 'turn_started' ? 'turn' : involves(e, me) ? 'mine' : 'other';
			const entry = { id: this.#logId++, text, kind } as const;
			lines.push(entry);
			if (IMPORTANT.has(e.event)) {
				this.highlights = [...this.highlights, entry].slice(-3);
				setTimeout(() => {
					this.highlights = this.highlights.filter((h) => h.id !== entry.id);
				}, HIGHLIGHT_MS);
			}
		}
		if (lines.length) this.log = [...this.log, ...lines].slice(-120);
		for (const e of msg.events) {
			if (e.event !== 'buuh') continue;
			this.buuhs[e.player] = true;
			setTimeout(() => delete this.buuhs[e.player], BUUH_SHOWN_MS);
		}
	}
}

export const conn = new Connection();

/** Describes an action with card names, for the console. */
function describeAction(action: Action, game: GameMsg): string {
	const find = (id: number) =>
		cardLabel(
			game.view.hand.find((c) => c.id === id),
			id
		);
	switch (action.kind) {
		case 'play':
			return `lay [${action.cards.map(find).join(', ')}] on ${action.stack === null ? 'a new stack' : `stack #${action.stack}`}${action.smuggle.length ? ` smuggling [${action.smuggle.map(find).join(', ')}]` : ''}`;
		case 'give':
			return `give [${action.cards.map(find).join(', ')}]`;
		default:
			return JSON.stringify(action);
	}
}
