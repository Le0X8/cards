//! The game engine: a deterministic state machine implementing `rules.md`.
//!
//! The engine knows nothing about time or networking. The caller feeds it
//! player actions via [`Game::apply`], tells it when the current time limit ran
//! out via [`Game::timeout`], and reads per-player views and public events.
//! Every action is validated; an `Err(Invalid)` means the move breaks the rules.

use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

pub const RED: u8 = 1;
pub const YELLOW: u8 = 2;
pub const GREEN: u8 = 3;
pub const BLUE: u8 = 4;
pub const COLORS: [u8; 4] = [RED, YELLOW, GREEN, BLUE];

/// Red and yellow are warm, green and blue are cold.
pub fn is_warm(color: u8) -> bool {
    color == RED || color == YELLOW
}
/// Value of a joker card. Jokers have color 0.
pub const JOKER: u8 = 100;
pub const HAND_SIZE: usize = 8;
/// After this many ties in a row, rock paper scissors ends without a result.
pub const MAX_RPS_TIES: u8 = 5;

pub type CardId = u16;
pub type StackId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: CardId,
    pub color: u8,
    pub value: u8,
}

impl Card {
    pub fn is_joker(&self) -> bool {
        self.value == JOKER
    }
}

/// Whether `card` may be laid normally on `top` (`wish` is the color picked for a joker on top).
/// Card-specific extras (last open stack for 2s, runs, ...) are checked elsewhere.
pub fn can_lay_on(card: &Card, top: &Card, wish: Option<u8>) -> bool {
    if card.value == 1 || card.value == 10 {
        return false;
    }
    if card.is_joker() {
        return true;
    }
    if top.is_joker() {
        return wish == Some(card.color);
    }
    if top.value == 4 {
        // Warm on a cold 4, cold on a warm 4, whatever the value.
        return is_warm(card.color) != is_warm(top.color);
    }
    card.color == top.color || card.value == top.value
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rps {
    Rock,
    Paper,
    Scissors,
}

impl Rps {
    pub const ALL: [Rps; 3] = [Rps::Rock, Rps::Paper, Rps::Scissors];

    fn beats(self, other: Rps) -> bool {
        matches!(
            (self, other),
            (Rps::Rock, Rps::Scissors) | (Rps::Paper, Rps::Rock) | (Rps::Scissors, Rps::Paper)
        )
    }
}

/// Everything a player can do in a game (besides pressing "buuh", see [`Game::buuh`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Draw a card instead of laying one.
    Draw,
    /// End the turn after drawing, or stop a 13 chain.
    Pass,
    /// Take the cards owed because of a 3 (instead of stacking another 3).
    Take,
    /// Lay `cards` on `stack` (`None` opens a new stack with a 1).
    /// More than one card is only allowed for a 6 run, ordered from the lowest card up to
    /// the 6 (the 6 last). They land on the stack the other way round: the 6 first, the
    /// lowest card on top.
    /// `smuggle` lists 10s that go below the laid cards.
    Play {
        cards: Vec<CardId>,
        stack: Option<StackId>,
        #[serde(default)]
        smuggle: Vec<CardId>,
    },
    /// Pick the color for the joker just laid.
    Color { color: u8 },
    /// Pick the stack the next player has to swap with (card 12).
    Stack { stack: StackId },
    /// Lock in a rock paper scissors choice.
    Rps { hand: Rps },
    /// Pick the 2 cards to give away after winning rock paper scissors.
    Give { cards: Vec<CardId> },
    /// Report a player for smuggling.
    Report { player: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid(pub String);

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn bad<T>(msg: &str) -> Result<T, Invalid> {
    Err(Invalid(msg.to_string()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Active,
    PreWin,
    Won,
    Kicked,
}

impl Status {
    /// Still part of the game (pre-win players count, they may be pulled back).
    pub fn in_game(self) -> bool {
        matches!(self, Status::Active | Status::PreWin)
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub hand: Vec<Card>,
    pub status: Status,
    /// 10s smuggled since this player's last turn started: (card, stack it went into).
    smuggles: Vec<(CardId, StackId)>,
    /// The 7 this player laid on a 6 to reach pre-win (an 8 taking it pulls them back).
    seven_on_six: Option<CardId>,
    /// Players who reported this player since their last turn started.
    reported_by: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Stack {
    pub id: StackId,
    /// Bottom to top.
    pub cards: Vec<Card>,
    pub closed: bool,
    /// Color picked for a joker on top.
    pub wish: Option<u8>,
}

impl Stack {
    pub fn top(&self) -> &Card {
        self.cards.last().expect("stacks are never empty")
    }
}

/// An open chain of 3s (cards the target has to take from `from`) or 5s (cards everyone has to draw).
/// The target either takes / lets everyone draw, or stacks the same value on the same stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Debt {
    /// 3 or 5.
    pub value: u8,
    pub count: u32,
    pub from: usize,
    pub stack: StackId,
    #[serde(skip)]
    target: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Turn {
    pub drawn: bool,
    pub debt: Option<Debt>,
    /// A 13 was just laid, another card may follow.
    pub chain: bool,
    pub played: bool,
    /// Stacks used during this move.
    pub used: Vec<StackId>,
    pub buuh: bool,
}

#[derive(Clone, Debug)]
pub enum Phase {
    Turn(Turn),
    JokerColor {
        stack: StackId,
    },
    ChooseStack {
        target: usize,
        options: Vec<StackId>,
    },
    Rps {
        a: usize,
        b: usize,
        ties: u8,
        hand_a: Option<Rps>,
        hand_b: Option<Rps>,
    },
    Give {
        winner: usize,
        loser: usize,
    },
    Over,
}

/// Where new cards come from once the drawing stack is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refill {
    /// The closed stacks get shuffled.
    ClosedStacks,
    /// A random stack with more than 1 card gives up all but its top card.
    Stack,
    /// Nothing: drawing gives no card.
    Nothing,
}

/// A readable name like "red 7" or "joker", for logs.
pub fn card_name(card: &Card) -> String {
    if card.is_joker() {
        return "joker".into();
    }
    let color = match card.color {
        RED => "red",
        YELLOW => "yellow",
        GREEN => "green",
        BLUE => "blue",
        _ => "?",
    };
    format!("{color} {}", card.value)
}

/// Which time limit applies to the current phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerKind {
    Turn,
    Choice,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawReason {
    Turn,
    Timeout,
    Penalty,
    Five,
}

/// Public events. They never contain hidden information.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    TurnStarted { player: usize },
    Drew { player: usize, count: usize, reason: DrawReason },
    Laid { player: usize, stack: StackId, cards: Vec<Card>, new_stack: bool },
    Exchanged { player: usize, stack: StackId, laid: Card, took: Card },
    StackClosed { stack: StackId },
    ThreeChain { from: usize, target: usize, count: u32 },
    /// A 5 was laid: unless `target` stacks another 5, everyone draws `count` cards.
    FiveChain { from: usize, target: usize, count: u32 },
    TookCards { player: usize, from: usize, count: usize },
    RpsStarted { a: usize, b: usize },
    RpsRound { a: usize, b: usize, hand_a: Rps, hand_b: Rps, winner: Option<usize> },
    RpsNoResult { a: usize, b: usize },
    GaveCards { from: usize, to: usize, count: usize },
    /// `removed`: the player's hand was empty, so they took the whole stack and it's gone.
    Swapped { player: usize, stack: StackId, closed: bool, removed: bool },
    JokerColor { stack: StackId, color: u8, random: bool },
    Buuh { player: usize },
    MissingBuuh { player: usize },
    /// The direction of play changed (after a forgotten "buuh").
    Reversed { clockwise: bool },
    Reported { reporter: usize, target: usize },
    ReportGuilty { target: usize, returned: usize, penalty: usize },
    ReportEscaped { target: usize },
    ReportInnocent { target: usize, reporters: Vec<usize> },
    PreWin { player: usize },
    PulledBack { player: usize },
    Won { player: usize, place: usize },
    Kicked { player: usize },
    Refilled { from_closed: bool },
    Timeout { player: usize },
    GameOver { ranking: Vec<usize> },
}

/// A validated play, ready to execute.
struct Plan {
    cards: Vec<Card>,
    smuggle: Vec<Card>,
    /// Index into `stacks`, `None` for a new stack.
    target: Option<usize>,
    prev_top: Option<Card>,
    responding: bool,
}

#[derive(Clone, Debug)]
pub struct Game {
    rng: StdRng,
    pub players: Vec<Player>,
    pub stacks: Vec<Stack>,
    /// Top is the last element.
    pub draw_pile: Vec<Card>,
    next_stack: StackId,
    pub current: usize,
    pub phase: Phase,
    /// Changes whenever the awaited input changes. Clients send it with actions to detect stale ones.
    pub epoch: u64,
    /// Changes whenever the time limit restarts.
    pub timer_epoch: u64,
    pending_debt: Option<Debt>,
    /// Turn counter: goes up whenever the round's first player is at their turn again.
    pub round: u32,
    /// Play goes clockwise (up the seat indices) unless a forgotten "buuh" reversed it.
    pub clockwise: bool,
    /// Whose turn starts a new round (moves on when that player leaves the game).
    round_starter: usize,
    won_order: Vec<usize>,
    kicked_order: Vec<usize>,
    events: Vec<Event>,
    pub ranking: Option<Vec<usize>>,
}

impl Game {
    pub fn new(players: usize, seed: u64) -> Game {
        assert!(players >= 2, "at least 2 players");
        let mut rng = StdRng::seed_from_u64(seed);
        let decks = players.div_ceil(2);
        let mut kinds = Vec::new();
        for _ in 0..decks {
            for color in COLORS {
                for value in 1..=13 {
                    kinds.push((color, value));
                }
            }
            kinds.push((0, JOKER));
            kinds.push((0, JOKER));
        }
        // Ids are shuffled separately so they reveal nothing about the card.
        let mut ids: Vec<CardId> = (0..kinds.len() as CardId).collect();
        ids.shuffle(&mut rng);
        let mut cards: Vec<Card> = kinds
            .into_iter()
            .zip(ids)
            .map(|((color, value), id)| Card { id, color, value })
            .collect();
        cards.shuffle(&mut rng);

        let first = cards.remove(cards.iter().position(|c| c.value == 1).unwrap());
        let players_vec = (0..players)
            .map(|_| Player {
                hand: cards.split_off(cards.len() - HAND_SIZE),
                status: Status::Active,
                smuggles: Vec::new(),
                seven_on_six: None,
                reported_by: Vec::new(),
            })
            .collect();
        let current = rng.random_range(0..players);
        let mut game = Game {
            rng,
            players: players_vec,
            stacks: vec![Stack { id: 0, cards: vec![first], closed: false, wish: None }],
            draw_pile: cards,
            next_stack: 1,
            current,
            phase: Phase::Over,
            epoch: 0,
            timer_epoch: 0,
            pending_debt: None,
            round: 0,
            clockwise: true,
            round_starter: current,
            won_order: Vec::new(),
            kicked_order: Vec::new(),
            events: Vec::new(),
            ranking: None,
        };
        game.start_turn(current);
        game
    }

    // ---------------------------------------------------------------- queries

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over)
    }

    pub fn hand(&self, p: usize) -> &[Card] {
        &self.players[p].hand
    }

    pub fn status(&self, p: usize) -> Status {
        self.players[p].status
    }

    pub fn total_cards(&self) -> usize {
        self.players.iter().map(|p| p.hand.len()).sum::<usize>()
            + self.stacks.iter().map(|s| s.cards.len()).sum::<usize>()
            + self.draw_pile.len()
    }

    /// Players whose input the game is waiting for.
    pub fn awaiting(&self) -> Vec<usize> {
        match &self.phase {
            Phase::Turn(_) | Phase::JokerColor { .. } | Phase::ChooseStack { .. } => vec![self.current],
            Phase::Rps { a, b, hand_a, hand_b, .. } => {
                let mut v = Vec::new();
                if hand_a.is_none() {
                    v.push(*a);
                }
                if hand_b.is_none() {
                    v.push(*b);
                }
                v
            }
            Phase::Give { winner, .. } => vec![*winner],
            Phase::Over => vec![],
        }
    }

    pub fn timer_kind(&self) -> TimerKind {
        match self.phase {
            Phase::Turn(_) => TimerKind::Turn,
            Phase::Over => TimerKind::None,
            _ => TimerKind::Choice,
        }
    }

    /// What would refill the drawing stack right now.
    pub fn refill_kind(&self) -> Refill {
        if self.stacks.iter().any(|s| s.closed) {
            Refill::ClosedStacks
        } else if self.stacks.iter().any(|s| s.cards.len() > 1) {
            Refill::Stack
        } else {
            Refill::Nothing
        }
    }

    /// Finds a card wherever it is (for logs).
    pub fn find_card(&self, id: CardId) -> Option<Card> {
        self.players
            .iter()
            .flat_map(|p| &p.hand)
            .chain(self.stacks.iter().flat_map(|s| &s.cards))
            .chain(&self.draw_pile)
            .find(|c| c.id == id)
            .copied()
    }

    /// A one-line overview of the whole state, including hidden information (for server logs).
    pub fn summary(&self) -> String {
        let phase = match &self.phase {
            Phase::Turn(t) => format!(
                "turn of seat {} (drawn {}, played {}, chain {}, debt {:?}, buuh {})",
                self.current, t.drawn, t.played, t.chain, t.debt.map(|d| (d.count, d.from)), t.buuh
            ),
            other => format!("{other:?}"),
        };
        let hands: Vec<String> = self
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| format!("seat {i} {:?} {} cards", p.status, p.hand.len()))
            .collect();
        let stacks: Vec<String> = self
            .stacks
            .iter()
            .map(|s| {
                format!(
                    "#{} {}{} ({} cards{})",
                    s.id,
                    card_name(s.top()),
                    if s.closed { " closed" } else { "" },
                    s.cards.len(),
                    s.wish.map(|w| format!(", wish {w}")).unwrap_or_default()
                )
            })
            .collect();
        format!(
            "epoch {} | {phase} | {} | drawing stack {} (refill: {:?}) | stacks: {}",
            self.epoch,
            hands.join(", "),
            self.draw_pile.len(),
            self.refill_kind(),
            stacks.join(", ")
        )
    }

    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn stack_index(&self, id: StackId) -> Option<usize> {
        self.stacks.iter().position(|s| s.id == id)
    }

    fn open_count(&self) -> usize {
        self.stacks.iter().filter(|s| !s.closed).count()
    }

    /// The next player clockwise who is still in the game.
    /// The seat `k` places after `p` in the current direction of play.
    fn seat_after(&self, p: usize, k: usize) -> usize {
        let n = self.players.len();
        if self.clockwise { (p + k) % n } else { (p + n - k % n) % n }
    }

    fn next_in_game(&self, p: usize) -> Option<usize> {
        let n = self.players.len();
        (1..n).map(|k| self.seat_after(p, k)).find(|&i| self.players[i].status.in_game())
    }

    /// The next player, if they can answer a 3 (pre-win players can't; an empty-handed one takes right away).
    fn next_target(&self, p: usize) -> Option<usize> {
        self.next_in_game(p).filter(|&t| self.players[t].status == Status::Active)
    }

    /// Checks an action without changing the game.
    pub fn check(&self, p: usize, action: &Action) -> Result<(), Invalid> {
        self.clone().apply(p, action.clone())
    }

    // ---------------------------------------------------------------- actions

    pub fn apply(&mut self, p: usize, action: Action) -> Result<(), Invalid> {
        if p >= self.players.len() {
            return bad("unknown player");
        }
        if self.is_over() {
            return bad("the game is over");
        }
        if !self.players[p].status.in_game() {
            return bad("you are not in the game anymore");
        }
        match action {
            Action::Report { player } => self.report(p, player),
            Action::Draw => self.act_draw(p),
            Action::Pass => self.act_pass(p),
            Action::Take => self.act_take(p),
            Action::Play { cards, stack, smuggle } => {
                let plan = self.check_play(p, &cards, stack, &smuggle)?;
                self.execute_play(p, plan);
                Ok(())
            }
            Action::Color { color } => self.act_color(p, color),
            Action::Stack { stack } => self.act_stack(p, stack),
            Action::Rps { hand } => self.act_rps(p, hand),
            Action::Give { cards } => self.act_give(p, cards),
        }
    }

    /// The "buuh" signal. Arms the current player's next 11.
    pub fn buuh(&mut self, p: usize) {
        if p >= self.players.len() || !self.players[p].status.in_game() || self.is_over() {
            return;
        }
        self.events.push(Event::Buuh { player: p });
        if self.current == p
            && let Phase::Turn(t) = &mut self.phase {
                t.buuh = true;
            }
    }

    /// The time limit of the current phase ran out. Returns the player whose turn timed out, if any.
    pub fn timeout(&mut self) -> Option<usize> {
        match self.phase.clone() {
            Phase::Turn(t) => {
                let p = self.current;
                self.events.push(Event::Timeout { player: p });
                if let Some(debt) = t.debt {
                    self.take_debt(p, debt);
                }
                if !(t.drawn || t.chain) {
                    self.draw_cards(p, 1, DrawReason::Timeout);
                }
                self.end_move();
                Some(p)
            }
            Phase::JokerColor { stack } => {
                let color = *COLORS.choose(&mut self.rng).unwrap();
                self.set_wish(stack, color, true);
                self.end_move();
                None
            }
            Phase::ChooseStack { target, options } => {
                let stack = *options.choose(&mut self.rng).unwrap();
                self.swap(target, stack);
                self.end_move();
                None
            }
            Phase::Rps { a, b, ties, hand_a, hand_b } => {
                let hand_a = hand_a.unwrap_or_else(|| *Rps::ALL.choose(&mut self.rng).unwrap());
                let hand_b = hand_b.unwrap_or_else(|| *Rps::ALL.choose(&mut self.rng).unwrap());
                self.phase = Phase::Rps { a, b, ties, hand_a: Some(hand_a), hand_b: Some(hand_b) };
                self.resolve_rps();
                None
            }
            Phase::Give { winner, loser } => {
                let hand = &mut self.players[winner].hand;
                hand.shuffle(&mut self.rng);
                let given: Vec<Card> = hand.drain(..2).collect();
                self.give(winner, loser, given);
                self.end_move();
                None
            }
            Phase::Over => None,
        }
    }

    /// Removes a player from the game; they finish in last place.
    pub fn kick(&mut self, p: usize) {
        if p >= self.players.len() || !self.players[p].status.in_game() || self.is_over() {
            return;
        }
        let was_current = self.current == p;
        self.players[p].status = Status::Kicked;
        self.kicked_order.push(p);
        let hand = std::mem::take(&mut self.players[p].hand);
        self.put_at_bottom(hand);
        self.players[p].smuggles.clear();
        self.players[p].reported_by.clear();
        for pl in &mut self.players {
            pl.reported_by.retain(|&r| r != p);
        }
        match self.pending_debt {
            // A chain of 5s passes on to the next player.
            Some(d) if d.value == 5 && d.target == p => self.pass_five(d, p),
            Some(d) if d.value == 3 && (d.from == p || d.target == p) => self.pending_debt = None,
            _ => {}
        }
        self.events.push(Event::Kicked { player: p });

        let involved = match self.phase.clone() {
            Phase::Over => return,
            Phase::Turn(t) => {
                if let Some(d) = t.debt.filter(|d| d.value == 5 && was_current) {
                    self.pass_five(d, p);
                }
                if t.debt.is_some_and(|d| d.value == 3 && d.from == p)
                    && let Phase::Turn(t) = &mut self.phase {
                        t.debt = None;
                    }
                false
            }
            Phase::JokerColor { stack } => {
                if was_current {
                    let color = *COLORS.choose(&mut self.rng).unwrap();
                    self.set_wish(stack, color, true);
                }
                false
            }
            Phase::ChooseStack { target, .. } => target == p,
            Phase::Rps { a, b, .. } => a == p || b == p,
            Phase::Give { winner, loser } => winner == p || loser == p,
        };
        if was_current || involved {
            self.end_move();
        } else {
            self.epoch += 1;
            self.check_over();
        }
    }

    fn turn_of(&mut self, p: usize) -> Result<&mut Turn, Invalid> {
        if self.current != p {
            return bad("it's not your turn");
        }
        match &mut self.phase {
            Phase::Turn(t) => Ok(t),
            _ => bad("this can't be done right now"),
        }
    }

    fn act_draw(&mut self, p: usize) -> Result<(), Invalid> {
        let t = self.turn_of(p)?;
        if t.debt.is_some() {
            return bad("take the cards or stack a 3, or let everyone draw or stack a 5, first");
        }
        if t.drawn || t.chain || t.played {
            return bad("you can't draw now");
        }
        t.drawn = true;
        self.draw_cards(p, 1, DrawReason::Turn);
        self.bump(true);
        Ok(())
    }

    fn act_pass(&mut self, p: usize) -> Result<(), Invalid> {
        let t = self.turn_of(p)?;
        if t.debt.is_some() {
            return bad("take the cards or stack a 3, or let everyone draw or stack a 5, first");
        }
        if !(t.drawn || t.chain) {
            return bad("lay or draw a card first");
        }
        self.end_move();
        Ok(())
    }

    fn act_take(&mut self, p: usize) -> Result<(), Invalid> {
        let t = self.turn_of(p)?;
        let Some(debt) = t.debt.take() else {
            return bad("there is nothing to take");
        };
        self.take_debt(p, debt);
        self.bump(false);
        Ok(())
    }

    fn check_play(&self, p: usize, ids: &[CardId], stack: Option<StackId>, smuggle: &[CardId]) -> Result<Plan, Invalid> {
        if self.current != p {
            return bad("it's not your turn");
        }
        let Phase::Turn(t) = &self.phase else {
            return bad("you can't lay a card right now");
        };
        if ids.is_empty() {
            return bad("no cards given");
        }
        let mut all: Vec<CardId> = ids.iter().chain(smuggle).copied().collect();
        all.sort_unstable();
        all.dedup();
        if all.len() != ids.len() + smuggle.len() {
            return bad("a card was given twice");
        }
        let hand = &self.players[p].hand;
        let find = |id: &CardId| hand.iter().find(|c| c.id == *id).copied().ok_or(Invalid("card not in your hand".into()));
        let cards = ids.iter().map(find).collect::<Result<Vec<_>, _>>()?;
        let smuggle = smuggle.iter().map(find).collect::<Result<Vec<_>, _>>()?;
        if smuggle.iter().any(|c| c.value != 10) {
            return bad("only 10s can be smuggled");
        }
        if cards.iter().any(|c| c.value == 10) {
            return bad("10s can only be smuggled");
        }
        let target = match stack {
            None => None,
            Some(id) => Some(self.stack_index(id).ok_or(Invalid("unknown stack".into()))?),
        };
        if let Some(i) = target {
            // A joker may go on a closed stack (which stays closed), nothing else.
            if self.stacks[i].closed && !(cards.len() == 1 && cards[0].is_joker()) {
                return bad("this stack is closed");
            }
            if t.chain && t.used.contains(&self.stacks[i].id) {
                return bad("this stack was already used during this move");
            }
        }
        let responding = match &t.debt {
            Some(debt) => {
                if cards.len() != 1 || cards[0].value != debt.value || stack != Some(debt.stack) {
                    return bad("take the cards / let everyone draw, or stack the same value on the same stack");
                }
                true
            }
            None => false,
        };
        let top = *cards.last().unwrap();
        if cards.len() > 1 {
            if top.value != 6 {
                return bad("only a 6 can be laid together with other cards");
            }
            let len = cards.len();
            if len > 6 || cards.iter().enumerate().any(|(k, c)| c.value as usize != 7 - len + k) {
                return bad("a run has to be consecutive and end with the 6");
            }
            let Some(i) = target else {
                return bad("a run has to go on an existing stack");
            };
            let s = &self.stacks[i];
            if !can_lay_on(&top, s.top(), s.wish) {
                return bad("the 6 doesn't fit on this stack");
            }
        } else {
            match target {
                None if top.value != 1 => return bad("only a 1 can open a new stack"),
                None => {}
                Some(i) => {
                    let s = &self.stacks[i];
                    if !can_lay_on(&top, s.top(), s.wish) {
                        return bad("this card doesn't fit on this stack");
                    }
                    if top.value == 2 && self.open_count() <= 1 {
                        return bad("the last open stack can't be closed");
                    }
                }
            }
        }
        let prev_top = target.map(|i| *self.stacks[i].top());
        Ok(Plan { cards, smuggle, target, prev_top, responding })
    }

    fn execute_play(&mut self, p: usize, plan: Plan) {
        let Plan { cards, smuggle, target, prev_top, responding } = plan;
        let ids: Vec<CardId> = cards.iter().chain(&smuggle).map(|c| c.id).collect();
        self.players[p].hand.retain(|c| !ids.contains(&c.id));
        let run = cards.len() > 1;
        // A run lands in descending order: the 6 first, the lowest card on top.
        let mut cards = cards;
        cards.reverse();
        let top = *cards.last().unwrap();

        let (buuh_ok, debt) = {
            let Phase::Turn(turn) = &mut self.phase else { unreachable!() };
            let buuh_ok = top.value != 11 || std::mem::take(&mut turn.buuh);
            (buuh_ok, if responding { turn.debt.take() } else { None })
        };
        if !buuh_ok {
            // Forgot to press "buuh": the card comes back, one penalty card, and the direction of play
            // reverses. With only 2 players left that means the same player has another turn.
            self.players[p].hand.extend(cards.iter().chain(&smuggle));
            self.events.push(Event::MissingBuuh { player: p });
            self.draw_cards(p, 1, DrawReason::Penalty);
            let in_game = self.players.iter().filter(|pl| pl.status.in_game()).count();
            if in_game > 2 {
                self.clockwise = !self.clockwise;
                self.events.push(Event::Reversed { clockwise: self.clockwise });
                self.end_move();
            } else {
                self.check_wins();
                let round = self.round;
                self.start_turn(p);
                self.round = round;
            }
            return;
        }

        let stack_id = match target {
            None => {
                let id = self.next_stack;
                self.next_stack += 1;
                let mut stack_cards = smuggle.clone();
                stack_cards.extend(&cards);
                self.stacks.push(Stack { id, cards: stack_cards, closed: false, wish: None });
                self.events.push(Event::Laid { player: p, stack: id, cards: cards.clone(), new_stack: true });
                id
            }
            Some(i) => {
                let s = &mut self.stacks[i];
                s.wish = None;
                let id = s.id;
                if top.value == 8 {
                    let took = s.cards.pop().unwrap();
                    s.cards.extend(&smuggle);
                    s.cards.push(top);
                    self.players[p].hand.push(took);
                    self.events.push(Event::Exchanged { player: p, stack: id, laid: top, took });
                    // Taking a 7 that won on a 6 undoes that win (unless its player has no cards left).
                    if let Some(w) = (0..self.players.len()).find(|&i| self.players[i].seven_on_six == Some(took.id)) {
                        self.players[w].seven_on_six = None;
                        if !self.players[w].hand.is_empty() {
                            self.pull_back(w);
                        }
                    }
                } else {
                    s.cards.extend(&smuggle);
                    s.cards.extend(&cards);
                    self.events.push(Event::Laid { player: p, stack: id, cards: cards.clone(), new_stack: false });
                }
                id
            }
        };
        for c in &smuggle {
            self.players[p].smuggles.push((c.id, stack_id));
        }
        let Phase::Turn(turn) = &mut self.phase else { unreachable!() };
        turn.used.push(stack_id);
        turn.played = true;
        turn.chain = false;
        let used = turn.used.clone();
        let hand_empty = self.players[p].hand.is_empty();

        // Effects of the laid card. A run has none, not even its new top card.
        match if run { 0 } else { top.value } {
            2 => {
                let i = self.stack_index(stack_id).unwrap();
                self.stacks[i].closed = true;
                self.events.push(Event::StackClosed { stack: stack_id });
            }
            3 if !hand_empty => {
                // Each 3 in a chain adds one card: 1, 2, 3, ...
                let count = debt.map_or(1, |d| d.count + 1);
                if let Some(target) = self.next_target(p) {
                    self.pending_debt = Some(Debt { value: 3, count, from: p, stack: stack_id, target });
                    self.events.push(Event::ThreeChain { from: p, target, count });
                } else if let Some(target) = self.next_in_game(p).filter(|&t| self.players[t].hand.is_empty()) {
                    // A pre-win player with an empty hand can't stack a 3: they take the cards right away.
                    self.events.push(Event::ThreeChain { from: p, target, count });
                    self.take_debt(target, Debt { value: 3, count, from: p, stack: stack_id, target });
                }
            }
            5 => {
                // Each 5 in a chain doubles the count: 1, 2, 4, 8, ...
                let count = debt.map_or(1, |d| d.count.saturating_mul(2));
                self.pass_five(Debt { value: 5, count, from: p, stack: stack_id, target: p }, p);
            }
            7 if prev_top.is_some_and(|c| c.value == 6) => {
                self.players[p].seven_on_six = Some(top.id);
                self.set_prewin(p);
            }
            // A 9 or 12 also hits a pre-win player; the cards they get pull them back.
            9 => {
                if let Some(b) = self.next_in_game(p) {
                    self.phase = Phase::Rps { a: p, b, ties: 0, hand_a: None, hand_b: None };
                    self.events.push(Event::RpsStarted { a: p, b });
                    self.bump(true);
                    return;
                }
            }
            12 => {
                if let Some(target) = self.next_in_game(p) {
                    let options: Vec<StackId> = self.stacks.iter().map(|s| s.id).filter(|id| !used.contains(id)).collect();
                    if !options.is_empty() {
                        self.phase = Phase::ChooseStack { target, options };
                        self.bump(true);
                        return;
                    }
                }
            }
            13 if !hand_empty => {
                let Phase::Turn(turn) = &mut self.phase else { unreachable!() };
                turn.chain = true;
                if self.can_play_any(p) {
                    self.bump(true);
                    return;
                }
                // No card fits on a stack that's still free: the turn ends by itself.
            }
            JOKER => {
                if hand_empty {
                    let color = *COLORS.choose(&mut self.rng).unwrap();
                    self.set_wish(stack_id, color, true);
                } else {
                    self.phase = Phase::JokerColor { stack: stack_id };
                    self.bump(true);
                    return;
                }
            }
            _ => {}
        }
        self.end_move();
    }

    fn act_color(&mut self, p: usize, color: u8) -> Result<(), Invalid> {
        let Phase::JokerColor { stack } = self.phase else {
            return bad("there is no color to pick");
        };
        if self.current != p {
            return bad("it's not your choice");
        }
        if !COLORS.contains(&color) {
            return bad("unknown color");
        }
        self.set_wish(stack, color, false);
        self.end_move();
        Ok(())
    }

    fn act_stack(&mut self, p: usize, stack: StackId) -> Result<(), Invalid> {
        let Phase::ChooseStack { target, options } = &self.phase else {
            return bad("there is no stack to pick");
        };
        if self.current != p {
            return bad("it's not your choice");
        }
        if !options.contains(&stack) {
            return bad("this stack can't be picked");
        }
        let target = *target;
        self.swap(target, stack);
        self.end_move();
        Ok(())
    }

    fn act_rps(&mut self, p: usize, hand: Rps) -> Result<(), Invalid> {
        let Phase::Rps { a, b, hand_a, hand_b, .. } = &mut self.phase else {
            return bad("there is no rock paper scissors going on");
        };
        let slot = if p == *a {
            &mut *hand_a
        } else if p == *b {
            &mut *hand_b
        } else {
            return bad("you're not playing rock paper scissors");
        };
        if slot.is_some() {
            return Ok(()); // already locked in, a repeated click is harmless
        }
        *slot = Some(hand);
        if hand_a.is_some() && hand_b.is_some() {
            self.resolve_rps();
        }
        Ok(())
    }

    fn act_give(&mut self, p: usize, ids: Vec<CardId>) -> Result<(), Invalid> {
        let Phase::Give { winner, loser } = self.phase else {
            return bad("there are no cards to give");
        };
        if p != winner {
            return bad("it's not your choice");
        }
        if ids.len() != 2 || ids[0] == ids[1] {
            return bad("pick exactly 2 different cards");
        }
        let hand = &self.players[p].hand;
        if !ids.iter().all(|id| hand.iter().any(|c| c.id == *id)) {
            return bad("card not in your hand");
        }
        let given: Vec<Card> = hand.iter().filter(|c| ids.contains(&c.id)).copied().collect();
        self.players[p].hand.retain(|c| !ids.contains(&c.id));
        self.give(winner, loser, given);
        self.end_move();
        Ok(())
    }

    fn report(&mut self, reporter: usize, target: usize) -> Result<(), Invalid> {
        if target >= self.players.len() || target == reporter {
            return bad("invalid report");
        }
        // The cases below can happen through timing (the state changed while the
        // report was on its way), so they are ignored instead of punished.
        if self.players[reporter].status != Status::Active
            || !self.players[target].status.in_game()
            || self.players[target].reported_by.contains(&reporter)
        {
            return Ok(());
        }
        self.players[target].reported_by.push(reporter);
        self.events.push(Event::Reported { reporter, target });
        Ok(())
    }

    // ---------------------------------------------------------------- internals

    fn bump(&mut self, timer: bool) {
        self.epoch += 1;
        if timer {
            self.timer_epoch += 1;
        }
    }

    fn set_wish(&mut self, stack: StackId, color: u8, random: bool) {
        if let Some(i) = self.stack_index(stack) {
            self.stacks[i].wish = Some(color);
            self.events.push(Event::JokerColor { stack, color, random });
        }
    }

    /// Whether `p` could lay any card right now (a run is possible only if its 6 alone is).
    fn can_play_any(&self, p: usize) -> bool {
        let targets: Vec<Option<StackId>> = self.stacks.iter().map(|s| Some(s.id)).chain([None]).collect();
        self.players[p]
            .hand
            .iter()
            .any(|card| targets.iter().any(|&stack| self.check_play(p, &[card.id], stack, &[]).is_ok()))
    }

    /// A pre-win player got cards (from a 3, a 9, a 12 or a smuggling report) or lost their 7 on a 6 to an 8,
    /// and is back in the game.
    fn pull_back(&mut self, p: usize) {
        if self.players[p].status == Status::PreWin {
            self.players[p].status = Status::Active;
            self.events.push(Event::PulledBack { player: p });
        }
    }

    fn set_prewin(&mut self, p: usize) {
        if self.players[p].status == Status::Active {
            self.players[p].status = Status::PreWin;
            self.events.push(Event::PreWin { player: p });
        }
    }

    fn check_wins(&mut self) {
        for p in 0..self.players.len() {
            if self.players[p].status == Status::Active && self.players[p].hand.is_empty() {
                self.set_prewin(p);
            }
        }
    }

    /// Hands a chain of 5s to the next player after `after` who can stack a 5. If that is a pre-win
    /// player with an empty hand (they can't), everyone draws right away.
    fn pass_five(&mut self, debt: Debt, after: usize) {
        self.pending_debt = None;
        match self.next_hit_by_five(after) {
            Some(target) if self.players[target].status == Status::Active => {
                self.pending_debt = Some(Debt { target, ..debt });
                self.events.push(Event::FiveChain { from: debt.from, target, count: debt.count });
            }
            _ => self.everyone_draws(debt),
        }
    }

    /// The next player in the game a 5 affects: active, or in pre-win with an empty hand.
    fn next_hit_by_five(&self, p: usize) -> Option<usize> {
        let n = self.players.len();
        (1..n).map(|k| self.seat_after(p, k)).find(|&i| self.hit_by_five(i))
    }

    fn hit_by_five(&self, i: usize) -> bool {
        let pl = &self.players[i];
        pl.status == Status::Active || (pl.status == Status::PreWin && pl.hand.is_empty())
    }

    /// A chain of 5s ends: everyone draws, the player who laid the last 5 last. Pre-win players with
    /// an empty hand draw too (so a 5 can't be the last card) and are back in the game.
    fn everyone_draws(&mut self, debt: Debt) {
        let n = self.players.len();
        for k in 1..=n {
            let i = self.seat_after(debt.from, k);
            if self.hit_by_five(i) && self.draw_cards(i, debt.count as usize, DrawReason::Five) > 0 {
                self.pull_back(i);
            }
        }
    }

    fn take_debt(&mut self, p: usize, debt: Debt) {
        if debt.value == 5 {
            self.everyone_draws(debt);
            return;
        }
        let from = debt.from;
        if self.players[from].status != Status::Active {
            return;
        }
        let n = (debt.count as usize).min(self.players[from].hand.len());
        for _ in 0..n {
            let len = self.players[from].hand.len();
            let card = self.players[from].hand.swap_remove(self.rng.random_range(0..len));
            self.players[p].hand.push(card);
        }
        self.events.push(Event::TookCards { player: p, from, count: n });
        if n > 0 {
            self.pull_back(p);
        }
        self.check_wins();
    }

    fn give(&mut self, from: usize, to: usize, cards: Vec<Card>) {
        self.events.push(Event::GaveCards { from, to, count: cards.len() });
        if !cards.is_empty() {
            self.players[to].hand.extend(cards);
            self.pull_back(to);
        }
    }

    fn resolve_rps(&mut self) {
        let Phase::Rps { a, b, ties, hand_a: Some(hand_a), hand_b: Some(hand_b) } = self.phase else {
            return;
        };
        if hand_a == hand_b {
            self.events.push(Event::RpsRound { a, b, hand_a, hand_b, winner: None });
            if ties + 1 >= MAX_RPS_TIES {
                self.events.push(Event::RpsNoResult { a, b });
                self.end_move();
            } else {
                self.phase = Phase::Rps { a, b, ties: ties + 1, hand_a: None, hand_b: None };
                self.bump(true);
            }
            return;
        }
        let (winner, loser) = if hand_a.beats(hand_b) { (a, b) } else { (b, a) };
        self.events.push(Event::RpsRound { a, b, hand_a, hand_b, winner: Some(winner) });
        if self.players[winner].hand.len() <= 2 {
            let cards = std::mem::take(&mut self.players[winner].hand);
            self.give(winner, loser, cards);
            self.end_move();
        } else {
            self.phase = Phase::Give { winner, loser };
            self.bump(true);
        }
    }

    /// Card 12: `t` swaps their hand with the stack.
    fn swap(&mut self, t: usize, stack: StackId) {
        let Some(i) = self.stack_index(stack) else { return };
        let mut hand = std::mem::take(&mut self.players[t].hand);
        if hand.is_empty() {
            // A pre-win player with an empty hand: they take the stack, which is gone then.
            // The stack the 12 was laid on is never an option, so an open stack is left.
            self.players[t].hand = self.stacks.remove(i).cards;
            self.events.push(Event::Swapped { player: t, stack, closed: false, removed: true });
            self.pull_back(t);
            return;
        }
        hand.shuffle(&mut self.rng);
        let was_open = !self.stacks[i].closed;
        let others_open = self.stacks.iter().enumerate().filter(|(j, s)| *j != i && !s.closed).count();
        let old = std::mem::replace(&mut self.stacks[i].cards, hand);
        self.players[t].hand = old;
        let top = *self.stacks[i].top();
        let closed = top.value == 2 && !(was_open && others_open == 0);
        self.stacks[i].closed = closed;
        self.stacks[i].wish = None;
        self.events.push(Event::Swapped { player: t, stack, closed, removed: false });
        if top.is_joker() {
            let color = *COLORS.choose(&mut self.rng).unwrap();
            self.set_wish(stack, color, true);
        }
        self.pull_back(t);
    }

    fn draw_cards(&mut self, p: usize, n: usize, reason: DrawReason) -> usize {
        let mut got = 0;
        for _ in 0..n {
            if self.draw_pile.is_empty() {
                self.refill();
            }
            match self.draw_pile.pop() {
                Some(card) => {
                    self.players[p].hand.push(card);
                    got += 1;
                }
                None => break,
            }
        }
        self.events.push(Event::Drew { player: p, count: got, reason });
        got
    }

    fn refill(&mut self) {
        let mut cards = Vec::new();
        if self.stacks.iter().any(|s| s.closed) {
            self.stacks.retain_mut(|s| {
                if s.closed {
                    cards.append(&mut s.cards);
                }
                !s.closed
            });
            self.events.push(Event::Refilled { from_closed: true });
        } else {
            let candidates: Vec<usize> = (0..self.stacks.len()).filter(|&i| self.stacks[i].cards.len() > 1).collect();
            let Some(&i) = candidates.choose(&mut self.rng) else { return };
            let s = &mut self.stacks[i];
            let top = s.cards.pop().unwrap();
            cards = std::mem::replace(&mut s.cards, vec![top]);
            self.events.push(Event::Refilled { from_closed: false });
        }
        cards.shuffle(&mut self.rng);
        self.draw_pile = cards;
    }

    /// Puts cards at the bottom of the drawing stack in random order.
    fn put_at_bottom(&mut self, mut cards: Vec<Card>) {
        cards.shuffle(&mut self.rng);
        self.draw_pile.splice(0..0, cards);
    }

    /// Evaluates the smuggling reports against `p` (at the start of their turn).
    fn evaluate(&mut self, p: usize) {
        let reporters = std::mem::take(&mut self.players[p].reported_by);
        let smuggles = std::mem::take(&mut self.players[p].smuggles);
        if reporters.is_empty() {
            return;
        }
        if smuggles.is_empty() {
            for &r in &reporters {
                if self.players[r].status == Status::Active {
                    self.draw_cards(r, 2, DrawReason::Penalty);
                }
            }
            self.events.push(Event::ReportInnocent { target: p, reporters });
            return;
        }
        let mut returned = Vec::new();
        for (card, stack) in smuggles {
            if let Some(i) = self.stack_index(stack) {
                let s = &mut self.stacks[i];
                if let Some(pos) = s.cards.iter().position(|c| c.id == card)
                    && pos + 1 < s.cards.len() {
                        returned.push(s.cards.remove(pos));
                    }
            }
        }
        if returned.is_empty() {
            self.events.push(Event::ReportEscaped { target: p });
            return;
        }
        self.events.push(Event::ReportGuilty { target: p, returned: returned.len(), penalty: reporters.len() });
        self.players[p].hand.extend(returned);
        self.draw_cards(p, reporters.len(), DrawReason::Penalty);
        self.pull_back(p);
    }

    fn win(&mut self, p: usize) {
        self.players[p].status = Status::Won;
        self.won_order.push(p);
        let rest = std::mem::take(&mut self.players[p].hand);
        self.put_at_bottom(rest);
        self.events.push(Event::Won { player: p, place: self.won_order.len() });
    }

    fn end_move(&mut self) {
        self.check_wins();
        self.advance();
    }

    fn check_over(&mut self) -> bool {
        if self.is_over() {
            return true;
        }
        let remaining: Vec<usize> = (0..self.players.len()).filter(|&i| self.players[i].status.in_game()).collect();
        if remaining.len() > 1 {
            return false;
        }
        let mut ranking = self.won_order.clone();
        ranking.extend(remaining);
        ranking.extend(self.kicked_order.iter().rev());
        self.ranking = Some(ranking.clone());
        self.phase = Phase::Over;
        self.events.push(Event::GameOver { ranking });
        self.bump(true);
        true
    }

    fn advance(&mut self) {
        let mut p = self.current;
        loop {
            if self.check_over() {
                return;
            }
            let Some(next) = self.next_in_game(p) else { return };
            p = next;
            self.current = p;
            self.evaluate(p);
            if self.players[p].status == Status::PreWin {
                self.win(p);
                continue;
            }
            self.start_turn(p);
            return;
        }
    }

    fn start_turn(&mut self, p: usize) {
        self.current = p;
        // If the round's first player has left the game, the next one takes over.
        if !self.players[self.round_starter].status.in_game()
            && let Some(next) = self.next_in_game(self.round_starter)
        {
            self.round_starter = next;
        }
        if p == self.round_starter {
            self.round += 1;
        }
        let debt = self
            .pending_debt
            .take()
            .filter(|d| d.target == p && (d.value == 5 || self.players[d.from].status == Status::Active));
        self.phase = Phase::Turn(Turn { debt, ..Turn::default() });
        self.events.push(Event::TurnStarted { player: p });
        self.bump(true);
    }

    // ---------------------------------------------------------------- views

    /// Everything player `me` is allowed to see.
    pub fn view(&self, me: usize) -> View {
        let players = self
            .players
            .iter()
            .enumerate()
            .map(|(i, pl)| {
                let n = pl.hand.len();
                let (cards, more) = if i == me { (n, false) } else { fuzzy(n) };
                PlayerView { cards, more, status: pl.status, reported_by_you: pl.reported_by.contains(&me) }
            })
            .collect();
        let stacks = self
            .stacks
            .iter()
            .map(|s| {
                let (cards, more) = fuzzy(s.cards.len());
                StackView {
                    id: s.id,
                    top: *s.top(),
                    cards,
                    more,
                    below: s.cards.iter().rev().skip(1).take(4).map(|c| c.color).collect(),
                    closed: s.closed,
                    wish: s.wish,
                }
            })
            .collect();
        let phase = match &self.phase {
            Phase::Turn(t) => PhaseView::Turn {
                player: self.current,
                drawn: t.drawn,
                chain: t.chain,
                played: t.played,
                debt: t.debt,
                used: t.used.clone(),
                buuh: t.buuh,
            },
            Phase::JokerColor { stack } => PhaseView::JokerColor { player: self.current, stack: *stack },
            Phase::ChooseStack { target, options } => {
                PhaseView::ChooseStack { player: self.current, target: *target, options: options.clone() }
            }
            Phase::Rps { a, b, ties, hand_a, hand_b } => PhaseView::Rps {
                a: *a,
                b: *b,
                ties: *ties,
                a_locked: hand_a.is_some(),
                b_locked: hand_b.is_some(),
                your_hand: if me == *a {
                    *hand_a
                } else if me == *b {
                    *hand_b
                } else {
                    None
                },
            },
            Phase::Give { winner, loser } => PhaseView::Give { winner: *winner, loser: *loser },
            Phase::Over => PhaseView::Over,
        };
        View {
            you: me,
            hand: self.players[me].hand.clone(),
            players,
            stacks,
            phase,
            epoch: self.epoch,
            ranking: self.ranking.clone(),
            draw_count: self.draw_pile.len(),
            round: self.round,
            clockwise: self.clockwise,
            refill: self.refill_kind(),
        }
    }
}

/// A count as players see it: exact below 5, otherwise rounded down to a multiple of 5 ("5+", "10+", ...).
fn fuzzy(n: usize) -> (usize, bool) {
    if n < 5 { (n, false) } else { (n / 5 * 5, true) }
}

#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub you: usize,
    pub hand: Vec<Card>,
    pub players: Vec<PlayerView>,
    pub stacks: Vec<StackView>,
    pub phase: PhaseView,
    pub epoch: u64,
    pub ranking: Option<Vec<usize>>,
    /// Cards left in the drawing stack.
    pub draw_count: usize,
    /// What happens when it's empty.
    pub refill: Refill,
    /// The turn counter: 1 at the start, +1 whenever the first player is at their turn again.
    pub round: u32,
    /// Direction of play: clockwise means up the seat indices.
    pub clockwise: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlayerView {
    /// Exact for yourself and below 5, otherwise rounded down to a multiple of 5.
    pub cards: usize,
    /// True if `cards` is rounded ("5+", "10+", ...).
    pub more: bool,
    pub status: Status,
    pub reported_by_you: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct StackView {
    pub id: StackId,
    pub top: Card,
    /// Height of the stack, fuzzy like other players' hands (see [`PlayerView::cards`]).
    pub cards: usize,
    /// True if `cards` is rounded ("5+", "10+", ...).
    pub more: bool,
    /// Colors of up to 4 cards below the top, nearest first. Values stay hidden.
    pub below: Vec<u8>,
    pub closed: bool,
    pub wish: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PhaseView {
    Turn { player: usize, drawn: bool, chain: bool, played: bool, debt: Option<Debt>, used: Vec<StackId>, buuh: bool },
    JokerColor { player: usize, stack: StackId },
    ChooseStack { player: usize, target: usize, options: Vec<StackId> },
    Rps { a: usize, b: usize, ties: u8, a_locked: bool, b_locked: bool, your_hand: Option<Rps> },
    Give { winner: usize, loser: usize },
    Over,
}

#[cfg(test)]
#[path = "game_tests.rs"]
mod tests;
