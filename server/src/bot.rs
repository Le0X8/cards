//! The bot that plays for disconnected and AFK players: a random valid move, no strategy.

use crate::game::{Action, COLORS, Card, Game, Phase, Rps};
use rand::Rng;
use rand::seq::{IndexedRandom, IteratorRandom};

/// How often the bot adds smuggled 10s to a play (when it has any).
const SMUGGLE_CHANCE: f64 = 0.25;

pub struct BotMove {
    /// Press "buuh" before the action (when laying an 11).
    pub buuh: bool,
    pub action: Action,
}

/// Picks a random valid action for player `p`, if the game is waiting for them.
pub fn choose(game: &Game, p: usize, rng: &mut impl Rng) -> Option<BotMove> {
    if !game.awaiting().contains(&p) {
        return None;
    }
    let hand = game.hand(p);
    let action = match &game.phase {
        Phase::Turn(_) => return choose_turn(game, p, rng),
        Phase::JokerColor { .. } => Action::Color { color: *COLORS.choose(rng)? },
        Phase::ChooseStack { options, .. } => Action::Stack { stack: *options.choose(rng)? },
        Phase::Rps { .. } => Action::Rps { hand: *Rps::ALL.choose(rng)? },
        Phase::Give { .. } => Action::Give { cards: hand.iter().map(|c| c.id).choose_multiple(rng, 2) },
        Phase::Over => return None,
    };
    Some(BotMove { buuh: false, action })
}

fn choose_turn(game: &Game, p: usize, rng: &mut impl Rng) -> Option<BotMove> {
    let hand = game.hand(p);
    let mut candidates = vec![Action::Draw, Action::Pass, Action::Take];
    let mut targets: Vec<Option<u32>> = game.stacks.iter().map(|s| Some(s.id)).collect();
    targets.push(None);
    for card in hand.iter().filter(|c| c.value != 10) {
        for &stack in &targets {
            candidates.push(Action::Play { cards: vec![card.id], stack, smuggle: vec![] });
        }
        if card.value == 6 {
            for run in runs(hand, card) {
                for &stack in &targets {
                    candidates.push(Action::Play { cards: run.clone(), stack, smuggle: vec![] });
                }
            }
        }
    }
    // An 11 is only tried with "buuh" pressed, so check it that way.
    let mut armed = game.clone();
    armed.buuh(p);
    candidates.retain(|a| armed.check(p, a).is_ok());
    let mut action = candidates.choose(rng)?.clone();

    let mut buuh = false;
    if let Action::Play { cards, smuggle, .. } = &mut action {
        let tens: Vec<&Card> = hand.iter().filter(|c| c.value == 10).collect();
        if !tens.is_empty() && rng.random_bool(SMUGGLE_CHANCE) {
            let n = rng.random_range(1..=tens.len());
            *smuggle = tens.choose_multiple(rng, n).map(|c| c.id).collect();
        }
        buuh = hand.iter().any(|c| c.id == *cards.last().unwrap() && c.value == 11);
    }
    Some(BotMove { buuh, action })
}

/// All runs ending with `six` (5-6, 4-5-6, ...), using the first matching card of each value.
fn runs(hand: &[Card], six: &Card) -> Vec<Vec<u16>> {
    let mut result = Vec::new();
    let mut run = vec![six.id];
    for value in (1..=5).rev() {
        let Some(card) = hand.iter().find(|c| c.value == value) else { break };
        run.insert(0, card.id);
        result.push(run.clone());
    }
    result
}
