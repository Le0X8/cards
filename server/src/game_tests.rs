use super::*;
use crate::bot;

fn c(id: CardId, color: u8, value: u8) -> Card {
    Card { id, color, value }
}

fn joker(id: CardId) -> Card {
    Card { id, color: 0, value: JOKER }
}

/// A game with fixed hands and stacks (stack ids 0, 1, ...). Player 0 starts.
fn setup(hands: Vec<Vec<Card>>, stacks: Vec<Vec<Card>>) -> Game {
    let mut g = Game::new(hands.len(), 7);
    for (i, h) in hands.into_iter().enumerate() {
        g.players[i].hand = h;
    }
    g.stacks = stacks
        .into_iter()
        .enumerate()
        .map(|(i, cards)| Stack { id: i as StackId, cards, closed: false, wish: None })
        .collect();
    g.next_stack = 50;
    g.draw_pile = (1000..1040).map(|id| c(id, GREEN, 12)).collect();
    g.pending_debt = None;
    g.start_turn(0);
    g.drain_events();
    g
}

fn play(g: &mut Game, p: usize, cards: &[CardId], stack: Option<StackId>) -> Result<(), Invalid> {
    g.apply(p, Action::Play { cards: cards.to_vec(), stack, smuggle: vec![] })
}

fn turn_player(g: &Game) -> Option<usize> {
    match g.phase {
        Phase::Turn(_) => Some(g.current),
        _ => None,
    }
}

#[test]
fn matching_rules() {
    let red5 = c(1, RED, 5);
    assert!(can_lay_on(&c(2, RED, 9), &red5, None));
    assert!(can_lay_on(&c(2, BLUE, 5), &red5, None));
    assert!(!can_lay_on(&c(2, BLUE, 9), &red5, None));
    // 4: warm (red, yellow) on a cold 4, cold (green, blue) on a warm 4, value doesn't help
    let green4 = c(3, GREEN, 4);
    assert!(can_lay_on(&c(4, YELLOW, 9), &green4, None));
    assert!(can_lay_on(&c(4, RED, 4), &green4, None));
    assert!(!can_lay_on(&c(4, BLUE, 4), &green4, None));
    assert!(!can_lay_on(&c(4, GREEN, 9), &green4, None));
    let red4 = c(3, RED, 4);
    assert!(can_lay_on(&c(4, BLUE, 9), &red4, None));
    assert!(can_lay_on(&c(4, GREEN, 4), &red4, None));
    assert!(!can_lay_on(&c(4, YELLOW, 4), &red4, None));
    assert!(!can_lay_on(&c(4, RED, 9), &red4, None));
    // joker goes anywhere, the wished color must follow
    assert!(can_lay_on(&joker(5), &green4, None));
    assert!(can_lay_on(&joker(5), &joker(6), Some(RED)));
    assert!(can_lay_on(&c(4, RED, 3), &joker(6), Some(RED)));
    assert!(!can_lay_on(&c(4, BLUE, 3), &joker(6), Some(RED)));
    // a 7 on a 6 follows the color rule like any card
    assert!(can_lay_on(&c(4, RED, 7), &c(5, RED, 6), None));
    assert!(!can_lay_on(&c(4, BLUE, 7), &c(5, RED, 6), None));
    // 1 and 10 never
    assert!(!can_lay_on(&c(4, RED, 1), &red5, None));
    assert!(!can_lay_on(&c(4, RED, 10), &red5, None));
}

#[test]
fn setup_follows_the_rules() {
    for (players, total) in [(2, 54), (3, 108), (4, 108), (5, 162)] {
        let g = Game::new(players, 42);
        assert_eq!(g.total_cards(), total);
        assert!(g.players.iter().all(|p| p.hand.len() == HAND_SIZE));
        assert_eq!(g.stacks.len(), 1);
        assert_eq!(g.stacks[0].top().value, 1);
        let jokers = g.draw_pile.iter().chain(g.players.iter().flat_map(|p| &p.hand)).filter(|c| c.is_joker()).count();
        assert_eq!(jokers, players.div_ceil(2) * 2);
    }
}

#[test]
fn draw_and_pass() {
    let mut g = setup(vec![vec![c(1, RED, 9)], vec![c(2, BLUE, 9)]], vec![vec![c(3, GREEN, 1)]]);
    assert!(g.apply(1, Action::Draw).is_err(), "not your turn");
    assert!(g.apply(0, Action::Pass).is_err(), "pass needs a draw first");
    g.apply(0, Action::Draw).unwrap();
    assert_eq!(g.players[0].hand.len(), 2);
    assert!(g.apply(0, Action::Draw).is_err(), "only one draw");
    g.apply(0, Action::Pass).unwrap();
    assert_eq!(turn_player(&g), Some(1));
}

#[test]
fn playing_a_card_and_wrong_cards() {
    let mut g = setup(vec![vec![c(1, GREEN, 7), c(2, BLUE, 8), c(9, RED, 10)], vec![c(5, BLUE, 9)]], vec![vec![c(3, GREEN, 1)]]);
    assert!(play(&mut g, 0, &[2], Some(0)).is_err(), "blue 8 doesn't fit on green 1");
    assert!(play(&mut g, 0, &[77], Some(0)).is_err(), "card not in hand");
    assert!(play(&mut g, 0, &[9], Some(0)).is_err(), "10 can't be laid normally");
    assert!(play(&mut g, 0, &[1], None).is_err(), "only a 1 opens a stack");
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.stacks[0].top().id, 1);
    assert_eq!(turn_player(&g), Some(1));
}

#[test]
fn one_opens_a_stack_and_two_closes_but_not_the_last() {
    let mut g = setup(
        vec![vec![c(1, RED, 2), c(2, RED, 1), c(3, RED, 9)], vec![c(4, RED, 2), c(5, BLUE, 9)]],
        vec![vec![c(6, RED, 5)]],
    );
    assert!(play(&mut g, 0, &[1], Some(0)).is_err(), "last open stack");
    play(&mut g, 0, &[2], None).unwrap();
    assert_eq!(g.stacks.len(), 2);
    play(&mut g, 1, &[4], Some(0)).unwrap();
    assert!(g.stacks[0].closed);
    assert!(play(&mut g, 0, &[1], Some(50)).is_err(), "the new stack is the last open one now");
    assert!(play(&mut g, 0, &[3], Some(0)).is_err(), "closed stack");
}

#[test]
fn eight_exchanges_the_top_card() {
    let mut g = setup(vec![vec![c(1, GREEN, 8), c(2, BLUE, 8), c(7, RED, 9)], vec![c(5, BLUE, 9)]], vec![vec![c(3, GREEN, 1)]]);
    assert!(play(&mut g, 0, &[2], Some(0)).is_err());
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.stacks[0].cards, vec![c(1, GREEN, 8)], "the 8 is at the bottom now");
    assert!(g.players[0].hand.contains(&c(3, GREEN, 1)), "the 1 came back");
    assert_eq!(g.players[0].hand.len(), 3);
}

#[test]
fn threes_chain_and_take() {
    let mut g = setup(
        vec![
            vec![c(1, RED, 3), c(10, RED, 9), c(11, RED, 9)],
            vec![c(2, BLUE, 3), c(20, BLUE, 9), c(21, BLUE, 9)],
            vec![c(30, GREEN, 9)],
        ],
        vec![vec![c(3, RED, 5)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    let Phase::Turn(t) = &g.phase else { panic!() };
    assert_eq!(t.debt.unwrap().count, 1);
    assert!(g.apply(1, Action::Draw).is_err(), "must take or stack first");
    play(&mut g, 1, &[2], Some(0)).unwrap();
    assert_eq!(g.current, 2);
    let Phase::Turn(t) = &g.phase else { panic!() };
    assert_eq!(t.debt.unwrap().count, 2);
    assert_eq!(t.debt.unwrap().from, 1);
    g.apply(2, Action::Take).unwrap();
    assert_eq!(g.players[2].hand.len(), 3);
    assert_eq!(g.players[1].hand.len(), 0);
    assert_eq!(g.players[1].status, Status::PreWin, "lost all cards to the 3s");
    // the taker still plays their turn
    g.apply(2, Action::Draw).unwrap();
    g.apply(2, Action::Pass).unwrap();
    // player 0's turn, then player 1 wins (nobody reported)
    g.apply(0, Action::Draw).unwrap();
    g.apply(0, Action::Pass).unwrap();
    assert_eq!(g.players[1].status, Status::Won);
    assert_eq!(g.current, 2);
}

#[test]
fn stacked_threes_add_up() {
    let mut g = setup(
        vec![
            vec![c(1, RED, 3), c(10, RED, 9)],
            vec![c(2, BLUE, 3), c(20, BLUE, 9)],
            vec![c(3, GREEN, 3), c(30, GREEN, 9), c(31, GREEN, 9), c(32, GREEN, 9), c(33, GREEN, 9), c(34, GREEN, 9)],
            vec![c(40, YELLOW, 9)],
        ],
        vec![vec![c(4, RED, 5)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    play(&mut g, 1, &[2], Some(0)).unwrap();
    play(&mut g, 2, &[3], Some(0)).unwrap();
    let Phase::Turn(t) = &g.phase else { panic!() };
    assert_eq!(t.debt.unwrap().count, 3, "1, 2, 3");
    g.apply(3, Action::Take).unwrap();
    assert_eq!(g.players[3].hand.len(), 4);
    assert_eq!(g.players[2].hand.len(), 2);
}

#[test]
fn three_pulls_back_an_empty_handed_prewin_player() {
    let mut g = setup(
        vec![vec![c(1, RED, 7)], vec![c(2, BLUE, 9)], vec![c(3, RED, 3), c(30, GREEN, 9)]],
        vec![vec![c(4, RED, 5)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.players[0].status, Status::PreWin);
    g.apply(1, Action::Draw).unwrap();
    g.apply(1, Action::Pass).unwrap();
    play(&mut g, 2, &[3], Some(0)).unwrap();
    assert_eq!(g.players[0].hand, vec![c(30, GREEN, 9)], "took the card right away");
    assert_eq!(g.players[0].status, Status::Active);
    assert_eq!(g.current, 0, "plays on instead of winning");
    let Phase::Turn(t) = &g.phase else { panic!() };
    assert!(t.debt.is_none());

    // a pre-win player who still has cards (7 on 6) is skipped by 3s
    let mut g = setup(
        vec![vec![c(1, RED, 7), c(10, BLUE, 9)], vec![c(2, BLUE, 9)], vec![c(3, RED, 3), c(30, GREEN, 9)]],
        vec![vec![c(4, RED, 6)], vec![c(5, RED, 1)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    g.apply(1, Action::Draw).unwrap();
    g.apply(1, Action::Pass).unwrap();
    play(&mut g, 2, &[3], Some(1)).unwrap();
    assert_eq!(g.players[2].hand.len(), 1, "nobody took a card");
    assert_eq!(g.players[0].status, Status::Won);
}

#[test]
fn last_card_three_has_no_effect() {
    let mut g = setup(vec![vec![c(1, RED, 3)], vec![c(2, BLUE, 9)], vec![c(3, BLUE, 9)]], vec![vec![c(4, RED, 5)]]);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    let Phase::Turn(t) = &g.phase else { panic!() };
    assert!(t.debt.is_none());
    assert_eq!(g.players[0].status, Status::PreWin);
}

#[test]
fn five_makes_everyone_draw_so_it_cant_be_the_last_card() {
    let mut g = setup(vec![vec![c(1, RED, 5)], vec![c(2, BLUE, 9)], vec![c(3, BLUE, 9)]], vec![vec![c(4, RED, 9)]]);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.players[0].status, Status::PreWin, "for now");
    assert!(g.apply(1, Action::Draw).is_err(), "let everyone draw or stack a 5 first");
    g.apply(1, Action::Take).unwrap();
    assert_eq!(g.players.iter().map(|p| p.hand.len()).collect::<Vec<_>>(), vec![1, 2, 2]);
    assert_eq!(g.players[0].status, Status::Active, "pulled back by the 5");
    let drew: Vec<usize> = g
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Drew { player, reason: DrawReason::Five, .. } => Some(player),
            _ => None,
        })
        .collect();
    assert_eq!(drew, vec![1, 2, 0], "clockwise from the next player, the 5's player last");
}

#[test]
fn stacked_fives_double() {
    let mut g = setup(
        vec![
            vec![c(1, RED, 5), c(10, RED, 9)],
            vec![c(2, BLUE, 5), c(20, BLUE, 9)],
            vec![c(3, GREEN, 5), c(30, GREEN, 9)],
            vec![c(40, YELLOW, 9)],
        ],
        vec![vec![c(4, RED, 9)], vec![c(5, BLUE, 1)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert!(play(&mut g, 1, &[2], Some(1)).is_err(), "only on the same stack");
    assert!(play(&mut g, 1, &[20], Some(1)).is_err(), "only a 5");
    play(&mut g, 1, &[2], Some(0)).unwrap();
    play(&mut g, 2, &[3], Some(0)).unwrap();
    let Phase::Turn(t) = &g.phase else { panic!() };
    assert_eq!((t.debt.unwrap().value, t.debt.unwrap().count), (5, 4), "1, 2, 4");
    g.apply(3, Action::Take).unwrap();
    assert_eq!(g.players.iter().map(|p| p.hand.len()).collect::<Vec<_>>(), vec![5, 5, 5, 5]);
    g.apply(3, Action::Draw).unwrap();
}

#[test]
fn jokers_go_on_closed_stacks_which_stay_closed() {
    let mut g = setup(
        vec![vec![c(1, 0, 100), c(2, RED, 9)], vec![c(3, BLUE, 9)]],
        vec![vec![c(4, RED, 9)], vec![c(5, BLUE, 2)]],
    );
    g.stacks[1].closed = true;
    assert!(play(&mut g, 0, &[2], Some(1)).is_err(), "nothing else goes on a closed stack");
    play(&mut g, 0, &[1], Some(1)).unwrap();
    g.apply(0, Action::Color { color: GREEN }).unwrap();
    assert!(g.stacks[1].closed);
    assert_eq!(g.stacks[1].wish, Some(GREEN));
    assert_eq!(g.current, 1);
}

#[test]
fn seven_on_six_wins_and_prewin_is_safe_from_fives() {
    let mut g = setup(
        vec![vec![c(1, BLUE, 7), c(9, RED, 7), c(2, BLUE, 9)], vec![c(3, RED, 5), c(4, RED, 9)], vec![c(5, GREEN, 9)]],
        vec![vec![c(6, RED, 6)]],
    );
    assert!(play(&mut g, 0, &[1], Some(0)).is_err(), "a blue 7 doesn't fit on a red 6");
    play(&mut g, 0, &[9], Some(0)).unwrap();
    assert_eq!(g.players[0].status, Status::PreWin);
    // a 5 doesn't reach the pre-win player
    g.stacks[0].cards.push(c(7, RED, 9));
    play(&mut g, 1, &[3], Some(0)).unwrap();
    g.apply(2, Action::Take).unwrap();
    assert_eq!(g.players[0].hand.len(), 2);
    assert_eq!(g.players[1].hand.len(), 2, "the player who laid the 5 draws too");
    assert_eq!(g.players[2].hand.len(), 2);
    // pre-win players can't report (ignored)
    g.apply(0, Action::Report { player: 2 }).unwrap();
    assert!(g.players[2].reported_by.is_empty());
    g.apply(2, Action::Draw).unwrap();
    g.apply(2, Action::Pass).unwrap();
    assert_eq!(g.players[0].status, Status::Won);
    assert_eq!(g.current, 1);
    // leftover cards went to the bottom of the drawing stack
    let bottom: Vec<CardId> = g.draw_pile[..2].iter().map(|c| c.id).collect();
    assert!(bottom.contains(&1) && bottom.contains(&2), "{bottom:?}");
}

#[test]
fn eight_on_a_seven_on_six_pulls_its_player_back() {
    let mut g = setup(
        vec![vec![c(1, RED, 7), c(2, BLUE, 9)], vec![c(3, RED, 8), c(4, RED, 9)], vec![c(5, GREEN, 9)]],
        vec![vec![c(6, RED, 6)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.players[0].status, Status::PreWin);
    play(&mut g, 1, &[3], Some(0)).unwrap();
    assert!(g.players[1].hand.contains(&c(1, RED, 7)), "the 8 took the 7");
    assert_eq!(g.players[0].status, Status::Active, "the 7 on 6 is gone");
    let events = g.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::PulledBack { player: 0 })));
    g.apply(2, Action::Draw).unwrap();
    g.apply(2, Action::Pass).unwrap();
    assert_eq!(g.current, 0, "player 0 plays on instead of winning");

    // a 7 on 6 that was the last card still wins: an empty hand is pre-win anyway
    let mut g = setup(
        vec![vec![c(1, RED, 7)], vec![c(3, RED, 8), c(4, RED, 9)], vec![c(5, GREEN, 9)]],
        vec![vec![c(6, RED, 6)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    play(&mut g, 1, &[3], Some(0)).unwrap();
    assert_eq!(g.players[0].status, Status::PreWin);
}

#[test]
fn smuggling_reports() {
    // guilty: the 10 goes back, one penalty card per reporter
    let mut g = setup(
        vec![vec![c(1, RED, 7), c(2, RED, 10), c(3, RED, 9)], vec![c(4, BLUE, 9)], vec![c(5, BLUE, 9)]],
        vec![vec![c(6, RED, 5)], vec![c(7, GREEN, 1)]],
    );
    g.apply(0, Action::Play { cards: vec![1], stack: Some(0), smuggle: vec![2] }).unwrap();
    assert_eq!(g.players[0].hand.len(), 1);
    assert_eq!(g.view(1).stacks[0].below[0], RED, "only the color below the top is visible");
    g.apply(1, Action::Report { player: 0 }).unwrap();
    g.apply(2, Action::Report { player: 0 }).unwrap();
    g.apply(1, Action::Draw).unwrap();
    g.apply(1, Action::Pass).unwrap();
    g.apply(2, Action::Draw).unwrap();
    g.apply(2, Action::Pass).unwrap();
    assert!(g.players[0].hand.iter().any(|c| c.id == 2), "10 returned");
    assert_eq!(g.players[0].hand.len(), 4, "1 card + the 10 + 2 penalty cards");
    assert!(g.stacks[0].cards.iter().all(|c| c.id != 2));

    // innocent: every reporter draws 2
    let mut g = setup(vec![vec![c(1, RED, 7), c(3, RED, 9)], vec![c(4, BLUE, 9)]], vec![vec![c(6, RED, 5)]]);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    g.apply(1, Action::Report { player: 0 }).unwrap();
    g.apply(1, Action::Draw).unwrap();
    g.apply(1, Action::Pass).unwrap();
    assert_eq!(g.players[1].hand.len(), 4);
    assert_eq!(g.players[0].hand.len(), 1);
}

#[test]
fn smuggled_ten_that_left_its_stack_escapes() {
    let mut g = setup(
        vec![vec![c(1, RED, 2), c(2, RED, 10), c(3, RED, 9)], vec![c(4, BLUE, 9)]],
        vec![vec![c(6, RED, 5)], vec![c(7, GREEN, 1)]],
    );
    // smuggle under a 2, which closes the stack; then the drawing stack runs dry
    g.apply(0, Action::Play { cards: vec![1], stack: Some(0), smuggle: vec![2] }).unwrap();
    g.apply(1, Action::Report { player: 0 }).unwrap();
    g.draw_pile.clear();
    g.apply(1, Action::Draw).unwrap(); // refills from the closed stack, the 10 leaves it
    g.apply(1, Action::Pass).unwrap();
    assert_eq!(g.players[0].hand.len(), 1, "escaped: no 10 back, no penalty");
    assert_eq!(g.players[1].hand.len(), 2, "reporter wasn't punished either");
}

#[test]
fn eleven_needs_buuh_or_the_direction_reverses() {
    let mut g = setup(
        vec![vec![c(1, RED, 11), c(2, RED, 9)], vec![c(4, BLUE, 9)], vec![c(5, RED, 11), c(3, GREEN, 9)]],
        vec![vec![c(6, RED, 5)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.players[0].hand.len(), 3, "11 back plus a penalty card");
    assert_eq!(g.stacks[0].top().id, 6);
    assert!(!g.clockwise);
    assert!(g.drain_events().iter().any(|e| matches!(e, Event::Reversed { clockwise: false })));
    assert_eq!(turn_player(&g), Some(2), "counter-clockwise now");
    g.buuh(2);
    play(&mut g, 2, &[5], Some(0)).unwrap();
    assert_eq!(g.stacks[0].top().id, 5);
    assert_eq!(turn_player(&g), Some(1));
    // forgetting again turns it back
    let mut g2 = g.clone();
    g2.apply(1, Action::Draw).unwrap();
    g2.apply(1, Action::Pass).unwrap();
    assert_eq!(turn_player(&g2), Some(0));
}

#[test]
fn eleven_without_buuh_gives_another_turn_with_two_players() {
    let mut g = setup(vec![vec![c(1, RED, 11), c(2, RED, 9)], vec![c(4, BLUE, 9)]], vec![vec![c(6, RED, 5)]]);
    let round = g.round;
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.players[0].hand.len(), 3);
    assert_eq!(turn_player(&g), Some(0), "another turn");
    assert_eq!(g.round, round, "not a new round");
    g.buuh(0);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(turn_player(&g), Some(1));
}

#[test]
fn twelve_swaps_hand_with_another_stack() {
    let mut g = setup(
        vec![vec![c(1, RED, 12), c(2, RED, 9)], vec![c(3, RED, 2), c(4, RED, 2)]],
        vec![vec![c(6, RED, 5)], vec![c(7, GREEN, 1), c(8, GREEN, 9)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    let Phase::ChooseStack { options, .. } = &g.phase else { panic!("expected a stack choice") };
    assert_eq!(options, &vec![1], "not the stack the 12 was laid on");
    assert!(g.apply(0, Action::Stack { stack: 0 }).is_err());
    g.apply(0, Action::Stack { stack: 1 }).unwrap();
    let hand: Vec<CardId> = g.players[1].hand.iter().map(|c| c.id).collect();
    assert_eq!(hand, vec![7, 8]);
    assert_eq!(g.stacks[1].top().value, 2);
    assert!(g.stacks[1].closed, "a 2 on top closes it, another stack is open");
}

#[test]
fn thirteen_allows_another_card_on_another_stack() {
    let mut g = setup(
        vec![vec![c(1, RED, 13), c(2, GREEN, 7), c(3, GREEN, 4), c(9, BLUE, 9)], vec![c(4, BLUE, 9)]],
        vec![vec![c(6, RED, 5)], vec![c(7, GREEN, 1)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(turn_player(&g), Some(0));
    assert!(g.apply(0, Action::Draw).is_err());
    assert!(play(&mut g, 0, &[9], Some(0)).is_err(), "same stack again");
    play(&mut g, 0, &[2], Some(1)).unwrap();
    assert_eq!(turn_player(&g), Some(1));
}

#[test]
fn thirteen_ends_the_turn_when_nothing_else_fits() {
    // only stack 0 exists and it's used now; the 9 and the 10 can't go anywhere else
    let mut g = setup(
        vec![vec![c(1, RED, 13), c(2, BLUE, 9), c(3, GREEN, 10)], vec![c(4, BLUE, 9)]],
        vec![vec![c(6, RED, 5)]],
    );
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(turn_player(&g), Some(1), "no further move possible, turn over");
    assert_eq!(g.players[0].hand.len(), 2);

    // a 1 can always open a new stack, so the chain goes on
    let mut g = setup(vec![vec![c(1, RED, 13), c(2, BLUE, 1), c(3, BLUE, 9)], vec![c(4, BLUE, 9)]], vec![vec![c(6, RED, 5)]]);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(turn_player(&g), Some(0));
    play(&mut g, 0, &[2], None).unwrap();
    assert_eq!(turn_player(&g), Some(1));
}

#[test]
fn twelve_hits_prewin_players_and_pulls_them_back() {
    // empty hand: they take the whole stack, which is gone then
    let mut g = setup(
        vec![vec![c(1, RED, 12), c(2, RED, 9)], vec![], vec![c(3, BLUE, 9)]],
        vec![vec![c(6, RED, 5)], vec![c(7, GREEN, 1), c(8, GREEN, 9)]],
    );
    g.players[1].status = Status::PreWin;
    play(&mut g, 0, &[1], Some(0)).unwrap();
    let Phase::ChooseStack { target, .. } = &g.phase else { panic!("expected a stack choice") };
    assert_eq!(*target, 1, "the pre-win player is hit");
    g.apply(0, Action::Stack { stack: 1 }).unwrap();
    let hand: Vec<CardId> = g.players[1].hand.iter().map(|c| c.id).collect();
    assert_eq!(hand, vec![7, 8]);
    assert_eq!(g.stacks.len(), 1, "the swapped stack is gone");
    assert!(!g.stacks[0].closed);
    assert_eq!(g.players[1].status, Status::Active, "pulled back");
    assert!(g.drain_events().iter().any(|e| matches!(e, Event::PulledBack { player: 1 })));
    assert_eq!(turn_player(&g), Some(1), "plays on with the new cards");

    // still holding cards (won with a 7 on a 6): a normal swap, also pulled back
    let mut g = setup(
        vec![vec![c(1, RED, 12), c(2, RED, 9)], vec![c(3, BLUE, 4)], vec![c(4, BLUE, 9)]],
        vec![vec![c(6, RED, 5)], vec![c(7, GREEN, 1), c(8, GREEN, 9)]],
    );
    g.players[1].status = Status::PreWin;
    play(&mut g, 0, &[1], Some(0)).unwrap();
    g.apply(0, Action::Stack { stack: 1 }).unwrap();
    assert_eq!(g.players[1].hand.len(), 2);
    assert_eq!(g.stacks[1].top().id, 3);
    assert_eq!(g.players[1].status, Status::Active);
    assert_eq!(turn_player(&g), Some(1));
}

#[test]
fn rock_paper_scissors_hits_prewin_players() {
    let hands = || vec![vec![c(1, RED, 9), c(2, RED, 8), c(5, RED, 7), c(7, RED, 6)], vec![], vec![c(3, BLUE, 9)]];
    // the pre-win player loses: the 2 cards pull them back
    let mut g = setup(hands(), vec![vec![c(6, RED, 5)]]);
    g.players[1].status = Status::PreWin;
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert!(matches!(g.phase, Phase::Rps { a: 0, b: 1, .. }));
    g.apply(0, Action::Rps { hand: Rps::Paper }).unwrap();
    g.apply(1, Action::Rps { hand: Rps::Rock }).unwrap();
    g.apply(0, Action::Give { cards: vec![2, 5] }).unwrap();
    assert_eq!(g.players[1].hand.len(), 2);
    assert_eq!(g.players[1].status, Status::Active);
    assert_eq!(turn_player(&g), Some(1));

    // the pre-win player wins: no cards to give, they win at their turn
    let mut g = setup(hands(), vec![vec![c(6, RED, 5)]]);
    g.players[1].status = Status::PreWin;
    play(&mut g, 0, &[1], Some(0)).unwrap();
    g.apply(0, Action::Rps { hand: Rps::Rock }).unwrap();
    g.apply(1, Action::Rps { hand: Rps::Paper }).unwrap();
    assert_eq!(g.players[0].hand.len(), 3);
    assert_eq!(g.players[1].status, Status::Won);
    assert_eq!(turn_player(&g), Some(2));
}

#[test]
fn six_runs() {
    let mut g = setup(
        vec![vec![c(1, BLUE, 4), c(2, RED, 5), c(3, RED, 6), c(4, GREEN, 3), c(5, RED, 9)], vec![c(9, BLUE, 9)]],
        vec![vec![c(6, RED, 8)]],
    );
    assert!(play(&mut g, 0, &[4, 2, 3], Some(0)).is_err(), "gap");
    assert!(play(&mut g, 0, &[2, 1, 3], Some(0)).is_err(), "wrong order");
    play(&mut g, 0, &[4, 1, 2, 3], Some(0)).unwrap();
    let ids: Vec<CardId> = g.stacks[0].cards.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![6, 3, 2, 1, 4], "descending on top of the 6, the 3 on top");
    let Phase::Turn(t) = &g.phase else { panic!() };
    assert!(t.debt.is_none(), "the 3 on top of a run has no effect");
    assert_eq!(turn_player(&g), Some(1));
}

#[test]
fn joker_color_choice() {
    let mut g = setup(vec![vec![joker(1), c(2, RED, 9)], vec![c(3, BLUE, 9), c(4, RED, 9)]], vec![vec![c(6, GREEN, 4)]]);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert!(matches!(g.phase, Phase::JokerColor { .. }));
    assert!(g.apply(0, Action::Color { color: 9 }).is_err());
    g.apply(0, Action::Color { color: BLUE }).unwrap();
    assert!(play(&mut g, 1, &[4], Some(0)).is_err());
    play(&mut g, 1, &[3], Some(0)).unwrap();
}

#[test]
fn rock_paper_scissors() {
    // five ties: nothing happens
    let mut g = setup(vec![vec![c(1, RED, 9), c(2, RED, 8), c(5, RED, 7), c(7, RED, 6)], vec![c(3, BLUE, 9)]], vec![vec![c(6, RED, 5)]]);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    for _ in 0..MAX_RPS_TIES {
        g.apply(0, Action::Rps { hand: Rps::Rock }).unwrap();
        g.apply(1, Action::Rps { hand: Rps::Rock }).unwrap();
    }
    assert_eq!(turn_player(&g), Some(1));
    assert_eq!(g.players[1].hand.len(), 1);

    // the winner gives 2 cards of their choice
    let mut g = setup(vec![vec![c(1, RED, 9), c(2, RED, 8), c(5, RED, 7), c(7, RED, 6)], vec![c(3, BLUE, 9)]], vec![vec![c(6, RED, 5)]]);
    play(&mut g, 0, &[1], Some(0)).unwrap();
    g.apply(0, Action::Rps { hand: Rps::Paper }).unwrap();
    g.apply(1, Action::Rps { hand: Rps::Rock }).unwrap();
    assert!(g.apply(0, Action::Give { cards: vec![2] }).is_err());
    g.apply(0, Action::Give { cards: vec![2, 5] }).unwrap();
    assert_eq!(g.players[1].hand.len(), 3);
    assert_eq!(g.players[0].hand.len(), 1);
}

#[test]
fn hand_sizes_are_fuzzy_for_others() {
    let mut g = Game::new(3, 3);
    g.players[1].hand.truncate(7);
    let v = g.view(0);
    assert_eq!((v.players[0].cards, v.players[0].more), (8, false));
    assert_eq!((v.players[1].cards, v.players[1].more), (5, true));
    g.players[1].hand.truncate(3);
    assert_eq!(g.view(0).players[1].cards, 3);
}

#[test]
fn stack_heights_are_fuzzy() {
    let pile = |n: u16| (0..n).map(|k| c(100 + k, RED, 9)).collect::<Vec<_>>();
    let mut g = setup(vec![vec![c(1, RED, 9)], vec![c(2, BLUE, 9)]], vec![pile(4), pile(9)]);
    g.stacks[1].cards.iter_mut().zip(200..).for_each(|(card, id)| card.id = id);
    let v = g.view(0);
    assert_eq!((v.stacks[0].cards, v.stacks[0].more), (4, false));
    assert_eq!((v.stacks[1].cards, v.stacks[1].more), (5, true));
}

#[test]
fn kicked_players_finish_last() {
    let mut g = Game::new(3, 5);
    let p = g.current;
    g.kick(p);
    assert_ne!(g.current, p);
    let q = g.current;
    g.kick(q);
    let ranking = g.ranking.clone().expect("game over with one player left");
    assert_eq!(ranking[1..], [p, q][..].iter().rev().copied().collect::<Vec<_>>()[..]);
}

/// Plays many complete games with bots, random timeouts, reports and kicks,
/// checking invariants after every step.
#[test]
fn simulate_many_games() {
    let mut rng = StdRng::seed_from_u64(2026);
    let mut total_steps = 0;
    let mut stats: std::collections::BTreeMap<&str, usize> = Default::default();
    for game_no in 0..400 {
        let players = 2 + game_no % 7;
        let mut g = Game::new(players, game_no as u64);
        let cards = g.total_cards();
        let mut steps = 0;
        while !g.is_over() {
            steps += 1;
            assert!(steps < 20_000, "game {game_no} doesn't end");
            let roll: f64 = rng.random();
            if roll < 0.05 {
                g.timeout();
            } else if roll < 0.08 {
                let r = rng.random_range(0..players);
                let t = rng.random_range(0..players);
                let _ = g.apply(r, Action::Report { player: t });
            } else if roll < 0.0805 {
                let p = rng.random_range(0..players);
                g.kick(p);
            } else {
                for p in g.awaiting() {
                    let mv = bot::choose(&g, p, &mut rng).expect("bot finds a move");
                    if mv.buuh {
                        g.buuh(p);
                    }
                    g.apply(p, mv.action.clone()).unwrap_or_else(|e| panic!("bot move {:?} invalid: {e}", mv.action));
                }
            }
            assert_eq!(g.total_cards(), cards, "cards must never appear or vanish");
            assert!(g.stacks.iter().any(|s| !s.closed), "at least one open stack");
            assert!(g.stacks.iter().all(|s| !s.cards.is_empty()));
            for p in 0..players {
                let v = g.view(p);
                assert_eq!(v.hand.len(), g.players[p].hand.len());
            }
            for e in g.drain_events() {
                let name = match e {
                    Event::Won { .. } => "wins",
                    Event::PreWin { .. } => "pre-wins",
                    Event::PulledBack { .. } => "pulled back",
                    Event::ReportGuilty { .. } => "caught smuggling",
                    Event::ReportEscaped { .. } => "smuggler escaped",
                    Event::ReportInnocent { .. } => "false reports",
                    Event::RpsNoResult { .. } => "rps 5 ties",
                    Event::Swapped { removed: true, .. } => "12 takes a whole stack",
                    Event::Swapped { .. } => "12 swaps",
                    Event::Refilled { .. } => "refills",
                    Event::MissingBuuh { .. } => "missing buuh",
                    Event::ThreeChain { count, .. } if count > 1 => "stacked 3s",
                    Event::Exchanged { .. } => "8 exchanges",
                    _ => continue,
                };
                *stats.entry(name).or_default() += 1;
            }
        }
        let ranking = g.ranking.clone().unwrap();
        let mut sorted = ranking.clone();
        sorted.sort();
        assert_eq!(sorted, (0..players).collect::<Vec<_>>(), "everyone is ranked once");
        total_steps += steps;
    }
    println!("400 games, {total_steps} steps, {stats:#?}");
}

#[test]
fn drawing_from_an_exhausted_drawing_stack() {
    let mut g = setup(vec![vec![c(1, RED, 9)], vec![c(2, BLUE, 9)]], vec![vec![c(3, GREEN, 1)], vec![c(4, RED, 5)]]);
    g.draw_pile.clear();
    let v = g.view(0);
    assert_eq!(v.draw_count, 0);
    assert_eq!(v.refill, Refill::Nothing, "every stack has only one card and none is closed");
    g.apply(0, Action::Draw).unwrap();
    assert_eq!(g.players[0].hand.len(), 1, "nothing to draw");
    assert!(g.drain_events().iter().any(|e| matches!(e, Event::Drew { count: 0, .. })));
    g.apply(0, Action::Pass).unwrap();
    assert_eq!(g.current, 1);

    // With a bigger stack, that stack gets thinned out instead.
    g.stacks[1].cards.splice(0..0, [c(5, RED, 7), c(6, RED, 8)]);
    assert_eq!(g.view(1).refill, Refill::Stack);
    g.apply(1, Action::Draw).unwrap();
    assert_eq!(g.players[1].hand.len(), 2);
    assert_eq!(g.stacks[1].cards.len(), 1);
    assert_eq!(g.view(1).draw_count, 1);
}

#[test]
fn turn_counter_counts_rounds_and_moves_on_when_the_first_player_wins() {
    // Player 0 starts. Their last card is a 7, which they lay on a 6.
    let mut g = setup(
        vec![vec![c(1, RED, 7)], vec![c(2, BLUE, 9), c(3, BLUE, 8)], vec![c(4, GREEN, 9), c(5, GREEN, 8)]],
        vec![vec![c(6, RED, 6)]],
    );
    g.round = 0;
    g.round_starter = 0;
    g.start_turn(0);
    assert_eq!(g.view(0).round, 1);
    let draw_pass = |g: &mut Game, p: usize| {
        g.apply(p, Action::Draw).unwrap();
        g.apply(p, Action::Pass).unwrap();
    };
    draw_pass(&mut g, 0);
    draw_pass(&mut g, 1);
    draw_pass(&mut g, 2);
    assert_eq!(g.view(1).round, 2, "player 0 is at their turn again");
    // Player 0 drew a card in round 1, so give the 7 back as their only card and win with it.
    g.players[0].hand = vec![c(1, RED, 7)];
    play(&mut g, 0, &[1], Some(0)).unwrap();
    assert_eq!(g.players[0].status, Status::PreWin);
    draw_pass(&mut g, 1);
    draw_pass(&mut g, 2);
    // Player 0 wins at the start of their turn, so player 1 starts round 3.
    assert_eq!(g.players[0].status, Status::Won);
    assert_eq!(g.current, 1);
    assert_eq!(g.view(1).round, 3);
    draw_pass(&mut g, 1);
    draw_pass(&mut g, 2);
    assert_eq!(g.view(1).round, 4, "player 1 now starts every round");
}
