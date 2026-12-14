# Cards

An online multiplayer card game the user invented with friends. `rules.md` holds the full rules and is the source of truth: read it before implementing game logic, and update it (plus the summary below, if affected) whenever a rule changes. Players read `rules.md` too: the client shows it in its rules panel (`client/src/lib/rulesdoc.ts` imports it raw). So keep it in plain player-facing language, and stick to the Markdown subset that parser understands: `#` headings, paragraphs, `-` lists with one nesting level (2-space indent), `**bold**`. Card sections are `### <value>: <name>` (`### Joker (X): ...` for the joker); tooltips link to them by that prefix

## Project layout

- `client/`: SvelteKit (Svelte 5 runes, `ssr = false`), Tailwind 4, TypeScript, pnpm. `pnpm dev`, `pnpm check`, `pnpm lint`, `pnpm format`
  - Import aliases: `#lib` (`src/lib/index.ts`), `#lib/*` (`src/lib/*.ts`, so import `#lib/net.svelte`, `#lib/types`), `#lib/assets/*`, `#c/*` (`src/lib/components/*`)
  - Connects to `ws(s)://<VITE_SERVER_HOST or the page's host>:<VITE_SERVER_PORT or 16767>`, or `VITE_SERVER_URL` if set (all build-time env vars; `wss://` when the page is served over HTTPS)
  - Built with `adapter-static` into `client/build` (prerendered shell + `404.html` fallback), served from the root of a custom domain (no base path)
  - Deployment: `.github/workflows/pages.yml` builds on pushes to `master` (client, rules.md or the workflow changed) and publishes to GitHub Pages, with `VITE_SERVER_HOST=cardssrv.leox.dev` and `VITE_SERVER_PORT=443`: the server is behind Cloudflare (which only proxies standard ports) and a reverse proxy that forwards to port 16767
  - `lib/types.ts` mirrors the server protocol; keep it in sync with `server/src/protocol.rs` and `game.rs`
  - `lib/rules.ts` mirrors the server's move validation. The server kicks players for invalid moves, so the UI only ever offers legal moves: target stacks glow (`glow` utility; never fade the card itself), stacks and hand cards that can't be used with the current selection are greyed out, and `canCombine` keeps selections to one card or a 6 run, plus any 10s to smuggle (an incompatible click starts a new selection). Keep it in sync with `game.rs`
  - `lib/net.svelte.ts`: the single `conn` (WebSocket, auto-reconnect with the token in localStorage, current lobby/game state, event log)
  - Animations: cards are keyed by id. `lib/anim.svelte.ts` pairs a card leaving one place (`send`) with it appearing elsewhere (`receive`) in the same update and moves it there as one solid card (no fading, uniform scale, so numbers stay readable). Without a partner, it flies from/to a place in `origins`/`targets`, with a 3D flip when it turns over. The hand scrolls sideways and therefore clips, so cards flying into or out of it are drawn as "ghosts" on an overlay above everything (`Ghosts.svelte`) while the real card stays hidden. `lib/choreo.ts` turns each update's events into these instructions (before the DOM updates) and into ghosts for moves without an element (opponents drawing etc.). Elements are found by `data-deck`, `data-stack`, `data-seat`, `data-hand`, `data-center`
  - Stacks are not one shared 3D scene (no `transform-3d` on the stack), otherwise z-index is ignored and cards at the same depth z-fight; each card wrapper is its own 3D scene for flips. Stack z-order: strips of cards below <= 10, a covered top card that stays until the new one lands 15, top card 20, flying card 60
  - Auto moves (`Table.svelte`): when no hand card fits anywhere, the client draws by itself, and passes if the drawn card doesn't fit either (once per epoch, after a short pause). Important events (`IMPORTANT` in `lib/events.ts`: pre-win, wins, reports, swaps, rock paper scissors results, ...) are also highlighted above the table for a few seconds (`conn.highlights`)
  - Player help: `lib/cardinfo.ts` (short card descriptions for tooltips), `lib/ui.svelte.ts` (`tip` action for hover tooltips, right-click opens the rules at the card's section; rules panel state; hints toggle), hints per phase are derived in `Table.svelte`
  - Icons: Lucide only (`@lucide/svelte`, named imports), no emojis or symbol characters in the UI. Tooltip lines use `ok()`/`no()`/`warning()` from `lib/ui.svelte.ts`, which render as icons
  - Mobile: the page is `h-dvh`; the table is a column (table area with seats + stacks, then your area), so they can't overlap. Below 640px opponents are compact tiles in a row (`Seat compact`) instead of the arc. On touch screens tooltips open with a long press (`tip` action), and the event log opens as a sheet (top bar button)
  - Invites: in a lobby the address bar shows `/?invite=CODE` (`replaceState` in `+page.svelte`); opening such a link goes straight to the name prompt (the code is checked first with the `check` message). `lib/share.ts` copies with a fallback for plain HTTP (phones in the LAN), the lobby shows a QR code (`QrCode.svelte`, `uqr`)
  - Components: `Table` (whole game screen), `RulesPanel`, `Tooltip`, `EventLog`, `Hand`, `Seat` (opponent), `Stack`, `Card` (3D front/back), `Ghosts`, `Timer`, `Home`, `Lobby`, `EndOverlay`
- `server/`: Rust (edition 2024), tokio + tokio-tungstenite. WebSocket server, `cargo run --release` listens on port 16767 on IPv6 and IPv4 (`localhost` often resolves to IPv6 first); an explicit address (`cargo run -- 0.0.0.0:16767` or `CARDS_ADDR`) binds only that
  - `src/game.rs`: the rules engine. Pure and deterministic (seeded RNG, no time, no IO): `apply(player, Action)` validates and executes, `timeout()` applies the default when a time limit runs out, `view(player)` is everything that player may see, `drain_events()` gives public events. Any rule change goes here plus a test in `src/game_tests.rs`
  - `src/bot.rs`: random valid move (also used by the simulation test)
  - `src/protocol.rs`: the JSON messages (tagged by `type`; game actions tagged by `kind`). The client must follow these
  - `src/net.rs`: connections, lobbies (6-char invite codes), one actor task per lobby/game, timers, bots, pause/abort, reconnect tokens. `Config` holds all durations
  - `cargo test`: engine rule tests, a 400-game bot simulation checking invariants, and end-to-end tests with real WebSocket clients (`tests/e2e.rs`)

## Card encoding

- A card is `{ color, value }` (`u8`s on the server)
- Colors 1–4: red, yellow, green, blue
- Values 1–13. The joker is value 100 with color 0, shown as "X". The color picked for a joker is the stack's `wish`
- The server also gives every card a random `id` (unique per game); clients refer to cards and stacks by id

## Rules at a glance (details in `rules.md`)

- 1 deck (52 cards + 2 jokers) per 2 players, 8 hand cards each, one "1" removed before dealing as the first open stack
- Stacks are open or closed (only jokers go on closed stacks, which stay closed), plus the drawing stack. At least 1 stack always stays open
- Turn: lay a card or draw one; after drawing, lay any card or pass
- Lay on the same color or value unless a card says otherwise
- Cards: Joker = pick the color for the next card. 1 opens a new stack. 2 closes a stack. 3 = next player takes random card(s) from you, chains on the same stack (+1 card per 3). 4 = warm (red/yellow) on a cold 4, cold (green/blue) on a warm 4. 5 = everyone draws, its player too (so it can't be the last card); chains like 3s (the next player stacks a 5 on the same stack or lets everyone draw), doubling the count (1, 2, 4, ...). Both chains are a `Debt` with `value` 3 or 5. 6 = may bring a run that lands on top of it in descending order (6-5-4..., the lowest card on top, no effects). 7 on a 6 of the same color wins (no color exception). 8 = exchange with a stack's top card; taking a 7 that won on a 6 pulls its player back (unless their hand is empty). 9 = rock paper scissors, the winner gives 2 cards. 10 = can only be smuggled under other cards, reports evaluated at the smuggler's next turn. 11 = press "buuh" first, or it comes back with a penalty card and the direction of play reverses (`Game::clockwise`, `seat_after`; with 2 players left: another turn). 12 = next player swaps hand with a stack. 13 = extra card on an unused stack, chains; the turn ends by itself when no card fits
- Winning (0 cards or 7 on 6) puts you in "pre-win" until your next turn, when smuggling reports are evaluated. 3s and 5s skip pre-win players unless their hand is empty (then they take or draw right away), 9s and 12s still hit them: getting cards from those (or being caught smuggling) pulls them back into the game. A 12 on an empty hand hands over the whole stack, which disappears. Play continues until 1 player is left
- Hidden info: hand sizes are fuzzy (exact below 5, otherwise 5 card backs + "5+", "10+", ...). The server knows everything and must not leak hidden info (hand contents, smuggled 10s, exact hand sizes and stack heights) to clients

## App behavior

- Turn time picked by the host in the lobby: 5, 15 (default), 30, 60, 90 or 120 s (`TURN_SECONDS` in `net.rs`; timeout = skip + draw a card). 10 seconds for rock paper scissors and other choices (timeout = random)
- A random-move bot (can smuggle, never reports) plays for disconnected players (until they reconnect) and AFK players (until they turn AFK off). 3 turn timeouts in a row = AFK; an AFK button turns it on or off manually
- If every player still in the game is disconnected, the game pauses, and ends if nobody returns within 2 minutes. All AFK = aborted right away. A mix of disconnected and AFK = paused like all disconnected
- Rock paper scissors ends without effect after 5 ties
- Turn counter (`View.round`): 1 at the start, +1 whenever the round's first player is at their turn again; if that player leaves the game, the next one takes over as the round's first player

## Server design decisions

- Clients are never trusted: every game action is validated. An invalid action (or a malformed message) during a game kicks the player into last place
- Actions carry the `epoch` of the view they're based on. An older epoch gets a `stale` reply and is ignored (no kick), so a move racing a timeout isn't punished. Reports skip this check
- Lobby: the creator is host and can kick (lobby only). The lobby closes and its code is revoked after 10 minutes without starting, and the code is revoked when the game starts. Leaving during a game counts as disconnecting
- A room goes Lobby -> Playing -> Ended (`Stage` in `net.rs`). Ended keeps the final state and results (players who reconnect get them again) until the host sends `restart` (or 10 minutes pass). `restart` (also allowed while playing, it ends the game) reopens the lobby with the same code; everyone still connected comes along with the same id and token, the rest are let go. Players who leave after a game are marked `left`, not removed, so seat indices stay valid
- Bot players: the host can `add_bot` in the lobby while it has fewer than `MAX_WITH_BOTS` (8) players. They are members with `bot: true` (no connection, no token, named "Bot N"), played by `bot.rs` like disconnected players, can be kicked in the lobby, come along on `restart`, never become host, and don't count when deciding whether to pause or abort (a lobby with only bots left closes)
- Host: `transfer_host` at any stage. When the host leaves or gets kicked (or disconnects after the game), the role passes to the next player in join order, preferring connected ones; clients learn about it from the `host` message and the `host` field of `lobby`/`game`
- No chat: "buuh" is the only signal (rate-limited)
- Stacks show only the top card fully; for up to 4 cards below, only colors are sent. Stack heights are sent fuzzy like hand sizes (`fuzzy` in `game.rs`), never exact. The drawing stack size (`draw_count`) and what would refill it (`refill`) are sent, so players know when it's exhausted

## Debugging

- The server logs every connection, lobby event, received action (with card names and epochs) and its result, timeout, bot move and pause to stderr, followed by the public events and a full state summary (`Game::summary`, includes hidden info) after each change
- The client logs to the browser console (`[cards]` prefix): every server message, a summary of each game update, every action sent, and for animations which card goes where and why (`lib/choreo.ts`, `lib/anim.svelte.ts`). Turn off with `localStorage.setItem('cards-debug', 'off')`
- Gotcha: in the hand (`animate:flip`), Svelte pins a leaving card with `position: absolute` plus an inline `transform`. A transition that sets `transform` on that node would drop it and start from the wrong place; hand cards use ghosts instead
- The client locks actions after sending one until the epoch changes (`sentEpoch`); `stale`, `error`, a reconnect or a 4 s watchdog unlock it again
- The server pings every connection every 30 s (`Config::keepalive`): Cloudflare closes WebSockets after 100 s without traffic, nginx after 60 s, and a dropped connection in the lobby removes the player
- Connecting (`net.svelte.ts`): retries after 250 ms, doubling up to 1 s; reconnects immediately when the tab becomes visible, the window gets focus or the network comes back (browsers throttle timers in background tabs, so a scheduled retry can be very late); an attempt that hangs is abandoned after 4 s

