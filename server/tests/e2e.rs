//! End-to-end tests: real WebSocket clients against a running server.

use futures_util::{SinkExt, StreamExt};
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use serde_json::{Value, json};
use server::game::{Card, can_lay_on};
use server::net::{Config, serve};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

fn fast_config() -> Config {
    Config {
        turn_time: Duration::from_millis(1500),
        choice_time: Duration::from_millis(1000),
        lobby_time: Duration::from_secs(60),
        pause_time: Duration::from_millis(400),
        bot_delay: Duration::from_millis(10),
        max_players: 10,
        afk_timeouts: 3,
        keepalive: Duration::from_secs(30),
    }
}

async fn start(config: Config) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve(listener, config));
    format!("ws://{addr}")
}

struct Client {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl Client {
    async fn connect(url: &str) -> Client {
        let (ws, _) = connect_async(url).await.unwrap();
        Client { ws }
    }

    async fn send(&mut self, v: Value) {
        self.ws.send(Message::text(v.to_string())).await.unwrap();
    }

    async fn recv(&mut self) -> Value {
        loop {
            let msg = timeout(Duration::from_secs(20), self.ws.next()).await.expect("no message within 20s");
            match msg {
                Some(Ok(Message::Text(t))) => return serde_json::from_str(&t).unwrap(),
                Some(Ok(_)) => continue,
                other => panic!("connection ended: {other:?}"),
            }
        }
    }

    /// Skips messages until one of type `ty` arrives.
    async fn expect(&mut self, ty: &str) -> Value {
        loop {
            let msg = self.recv().await;
            if msg["type"] == ty {
                return msg;
            }
            assert_ne!(msg["type"], "error", "unexpected error while waiting for {ty}: {msg}");
        }
    }
}

/// Creates a lobby with `n` players and starts the game. Returns clients and their tokens.
async fn lobby(url: &str, n: usize) -> (Vec<Client>, Vec<String>) {
    let mut clients = Vec::new();
    let mut tokens = Vec::new();
    let mut host = Client::connect(url).await;
    host.send(json!({"type": "create", "name": "P0"})).await;
    let joined = host.expect("joined").await;
    let code = joined["code"].as_str().unwrap().to_string();
    tokens.push(joined["token"].as_str().unwrap().to_string());
    clients.push(host);
    for i in 1..n {
        let mut c = Client::connect(url).await;
        c.send(json!({"type": "join", "code": code.to_lowercase(), "name": format!("P{i}")})).await;
        tokens.push(c.expect("joined").await["token"].as_str().unwrap().to_string());
        clients.push(c);
    }
    clients[0].expect("lobby").await;
    clients[0].send(json!({"type": "start"})).await;
    (clients, tokens)
}

#[derive(Clone, Copy, Default)]
struct Behaviour {
    /// Sends an invalid move on the first own turn.
    cheat: bool,
    /// Never acts.
    passive: bool,
    /// Closes the connection after this many game messages.
    drop_after: Option<usize>,
}

/// What a client saw until its game ended.
#[derive(Default)]
struct Outcome {
    end: Value,
    actions: usize,
    saw_afk: bool,
    saw_disconnected: bool,
    /// The connection, still open after the game ended.
    client: Option<Client>,
}

/// Plays like a human following the rules, based only on what the server shows.
async fn play(mut c: Client, seed: u64, b: Behaviour) -> Outcome {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut acted_epoch = u64::MAX;
    let mut out = Outcome::default();
    let mut game_msgs = 0;
    loop {
        let msg = c.recv().await;
        match msg["type"].as_str().unwrap() {
            "game" => {
                game_msgs += 1;
                if b.drop_after.is_some_and(|n| game_msgs >= n) {
                    out.end = json!({"type": "dropped"});
                    return out;
                }
                let seats = msg["seats"].as_array().unwrap();
                out.saw_afk |= seats.iter().any(|s| s["afk"] == true);
                out.saw_disconnected |= seats.iter().any(|s| s["connected"] == false);
                let view = &msg["view"];
                let you = view["you"].as_u64().unwrap();
                // Sometimes report a player who just laid a card.
                for e in msg["events"].as_array().unwrap() {
                    if e["event"] == "laid" && e["player"] != you && rng.random_bool(0.08) && !b.passive {
                        c.send(json!({"type": "action", "epoch": 0, "action": {"kind": "report", "player": e["player"]}})).await;
                    }
                }
                let epoch = view["epoch"].as_u64().unwrap();
                if b.passive || epoch == acted_epoch {
                    continue;
                }
                if let Some(actions) = decide(view, &mut rng, b.cheat) {
                    acted_epoch = epoch;
                    out.actions += 1;
                    for a in actions {
                        let a = if a.get("type").is_some() { a } else { json!({"type": "action", "epoch": epoch, "action": a}) };
                        c.send(a).await;
                    }
                }
            }
            "stale" => {}
            "game_over" | "kicked" | "aborted" => {
                out.end = msg;
                out.client = Some(c);
                return out;
            }
            "error" => println!("error: {msg}"),
            _ => {}
        }
    }
}

fn decide(view: &Value, rng: &mut StdRng, cheat: bool) -> Option<Vec<Value>> {
    let you = view["you"].as_u64().unwrap();
    let phase = &view["phase"];
    let hand: Vec<Card> = serde_json::from_value(view["hand"].clone()).unwrap();
    let mine = |key: &str| phase[key].as_u64() == Some(you);
    match phase["kind"].as_str().unwrap() {
        "turn" if mine("player") => {
            if cheat {
                return Some(vec![json!({"kind": "play", "cards": [9999], "stack": 0})]);
            }
            if !phase["debt"].is_null() {
                let stack = &phase["debt"]["stack"];
                return Some(vec![match hand.iter().find(|c| Some(c.value as u64) == phase["debt"]["value"].as_u64()) {
                    Some(three) if rng.random_bool(0.5) => json!({"kind": "play", "cards": [three.id], "stack": stack}),
                    _ => json!({"kind": "take"}),
                }]);
            }
            let chain = phase["chain"] == true;
            let used: Vec<u64> = serde_json::from_value(phase["used"].clone()).unwrap();
            let stacks = view["stacks"].as_array().unwrap();
            let open = stacks.iter().filter(|s| s["closed"] == false).count();
            let mut options = Vec::new();
            for card in hand.iter().filter(|c| c.value != 10) {
                if card.value == 1 {
                    options.push((card, Value::Null));
                }
                for s in stacks {
                    let id = s["id"].as_u64().unwrap();
                    if (s["closed"] == true && !card.is_joker()) || (chain && used.contains(&id)) {
                        continue;
                    }
                    let top: Card = serde_json::from_value(s["top"].clone()).unwrap();
                    let wish = s["wish"].as_u64().map(|w| w as u8);
                    if can_lay_on(card, &top, wish) && !(card.value == 2 && open <= 1) {
                        options.push((card, json!(id)));
                    }
                }
            }
            if !options.is_empty() && rng.random_bool(0.9) {
                let (card, stack) = options.choose(rng).unwrap();
                let tens: Vec<u16> = hand.iter().filter(|c| c.value == 10).map(|c| c.id).take(1).collect();
                let smuggle = if rng.random_bool(0.2) { tens } else { vec![] };
                let play = json!({"kind": "play", "cards": [card.id], "stack": stack, "smuggle": smuggle});
                return Some(if card.value == 11 { vec![json!({"type": "buuh"}), play] } else { vec![play] });
            }
            if phase["drawn"] == false && !chain {
                Some(vec![json!({"kind": "draw"})])
            } else {
                Some(vec![json!({"kind": "pass"})])
            }
        }
        "joker_color" if mine("player") => Some(vec![json!({"kind": "color", "color": rng.random_range(1..=4)})]),
        "choose_stack" if mine("player") => Some(vec![json!({"kind": "stack", "stack": phase["options"][0]})]),
        "rps" if (mine("a") && phase["a_locked"] == false) || (mine("b") && phase["b_locked"] == false) => {
            let hand = ["rock", "paper", "scissors"].choose(rng).unwrap();
            Some(vec![json!({"kind": "rps", "hand": hand})])
        }
        "give" if mine("winner") => Some(vec![json!({"kind": "give", "cards": [hand[0].id, hand[1].id]})]),
        _ => None,
    }
}

async fn play_all(clients: Vec<Client>, seed: u64, behaviours: &[Behaviour]) -> Vec<Outcome> {
    let tasks: Vec<_> = clients
        .into_iter()
        .enumerate()
        .map(|(i, c)| tokio::spawn(play(c, seed * 100 + i as u64, behaviours.get(i).copied().unwrap_or_default())))
        .collect();
    let mut outcomes = Vec::new();
    for t in tasks {
        outcomes.push(timeout(Duration::from_secs(120), t).await.expect("game took too long").unwrap());
    }
    outcomes
}

fn ranking_names(end: &Value) -> Vec<String> {
    end["ranking"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn full_games_with_2_to_6_players() {
    let url = start(fast_config()).await;
    let mut games = Vec::new();
    for n in 2..=6 {
        let url = url.clone();
        games.push(tokio::spawn(async move {
            let (clients, _) = lobby(&url, n).await;
            (n, play_all(clients, n as u64, &[]).await)
        }));
    }
    for g in games {
        let (n, outcomes) = g.await.unwrap();
        let first = &outcomes[0].end;
        assert_eq!(first["type"], "game_over", "{first}");
        let names = ranking_names(first);
        assert_eq!(names.len(), n);
        for o in &outcomes {
            assert_eq!(o.end, *first, "everyone sees the same result");
        }
        let actions: usize = outcomes.iter().map(|o| o.actions).sum();
        println!("{n} players: ranking {names:?} after {actions} client actions");
    }
}

#[tokio::test]
async fn invalid_move_kicks_into_last_place() {
    let url = start(fast_config()).await;
    let (mut clients, _) = lobby(&url, 3).await;
    // Find whose turn it is, make that client cheat.
    let mut first_views = Vec::new();
    for c in &mut clients {
        first_views.push(c.expect("game").await);
    }
    let current = first_views[0]["view"]["phase"]["player"].as_u64().unwrap() as usize;
    let mut behaviours = vec![Behaviour::default(); 3];
    behaviours[current].cheat = true;
    // The first game message was consumed above, so poke the server with a stale action to get a fresh one.
    for c in &mut clients {
        c.send(json!({"type": "buuh"})).await;
    }
    let outcomes = play_all(clients, 7, &behaviours).await;
    assert_eq!(outcomes[current].end["type"], "kicked");
    println!("kicked: {}", outcomes[current].end);
    let other = (current + 1) % 3;
    let names = ranking_names(&outcomes[other].end);
    assert_eq!(names.last().unwrap(), &format!("P{current}"), "the cheater is last: {names:?}");
}

#[tokio::test]
async fn disconnect_bot_takeover_and_reconnect() {
    // A slow bot keeps the game running long enough to reconnect mid-game.
    let url = start(Config { bot_delay: Duration::from_millis(250), ..fast_config() }).await;
    let (clients, tokens) = lobby(&url, 3).await;
    let mut behaviours = vec![Behaviour::default(); 3];
    behaviours[2].drop_after = Some(3);
    let token = tokens[2].clone();
    let url2 = url.clone();
    let rejoin = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let mut c = Client::connect(&url2).await;
        c.send(json!({"type": "reconnect", "token": token})).await;
        c.expect("joined").await;
        play(c, 99, Behaviour::default()).await
    });
    let outcomes = play_all(clients, 3, &behaviours).await;
    let rejoined = rejoin.await.unwrap();
    assert_eq!(outcomes[2].end["type"], "dropped");
    assert!(outcomes[0].saw_disconnected, "others saw the player disconnected");
    assert_eq!(rejoined.end["type"], "game_over", "{}", rejoined.end);
    assert_eq!(rejoined.end, outcomes[0].end);
    println!("ranking after reconnect: {:?}", ranking_names(&rejoined.end));
}

#[tokio::test]
async fn timeouts_make_a_player_afk_and_the_bot_takes_over() {
    let mut config = fast_config();
    config.turn_time = Duration::from_millis(150);
    config.choice_time = Duration::from_millis(150);
    let url = start(config).await;
    let (clients, _) = lobby(&url, 2).await;
    let behaviours = [Behaviour::default(), Behaviour { passive: true, ..Default::default() }];
    let outcomes = play_all(clients, 11, &behaviours).await;
    assert_eq!(outcomes[0].end["type"], "game_over");
    assert!(outcomes[0].saw_afk, "the passive player was set AFK");
}

#[tokio::test]
async fn everyone_afk_aborts() {
    let url = start(fast_config()).await;
    let (mut clients, _) = lobby(&url, 2).await;
    for c in &mut clients {
        c.expect("game").await;
        c.send(json!({"type": "afk", "on": true})).await;
    }
    let aborted = clients[0].expect("aborted").await;
    assert_eq!(aborted["reason"], "everyone is AFK");
}

#[tokio::test]
async fn everyone_disconnected_pauses_then_ends() {
    let url = start(fast_config()).await;
    let (mut clients, tokens) = lobby(&url, 2).await;
    for c in &mut clients {
        c.expect("game").await;
    }
    drop(clients);
    tokio::time::sleep(Duration::from_millis(100)).await;
    // Coming back during the pause works...
    let mut c = Client::connect(&url).await;
    c.send(json!({"type": "reconnect", "token": tokens[0]})).await;
    c.expect("joined").await;
    let game = c.expect("game").await;
    assert_eq!(game["seats"][1]["connected"], false);
    drop(c);
    // ...but after the pause time the game is gone.
    tokio::time::sleep(Duration::from_millis(800)).await;
    let mut c = Client::connect(&url).await;
    c.send(json!({"type": "reconnect", "token": tokens[0]})).await;
    let err = c.expect("error").await;
    assert_eq!(err["message"], "unknown token");
}

#[tokio::test]
async fn stale_actions_are_ignored_not_punished() {
    let url = start(fast_config()).await;
    let (mut clients, _) = lobby(&url, 2).await;
    let view = clients[0].expect("game").await;
    let epoch = view["view"]["epoch"].as_u64().unwrap();
    clients[0].send(json!({"type": "action", "epoch": epoch - 1, "action": {"kind": "draw"}})).await;
    let stale = clients[0].expect("stale").await;
    assert_eq!(stale["epoch"], epoch);
}

#[tokio::test]
async fn lobby_rules() {
    let mut config = fast_config();
    config.lobby_time = Duration::from_millis(800);
    let url = start(config).await;

    let mut stranger = Client::connect(&url).await;
    stranger.send(json!({"type": "join", "code": "NOPE42", "name": "X"})).await;
    assert_eq!(stranger.expect("error").await["message"], "unknown or expired invite code");
    stranger.send(json!({"type": "start"})).await;
    assert_eq!(stranger.expect("error").await["message"], "you are not in a lobby or game");

    let mut host = Client::connect(&url).await;
    host.send(json!({"type": "create", "name": "Host"})).await;
    let code = host.expect("joined").await["code"].as_str().unwrap().to_string();
    host.send(json!({"type": "start"})).await;
    assert_eq!(host.expect("error").await["message"], "at least 2 players are needed");

    let mut guest = Client::connect(&url).await;
    guest.send(json!({"type": "join", "code": code, "name": "  "})).await;
    assert!(guest.expect("error").await["message"].as_str().unwrap().contains("names"));
    guest.send(json!({"type": "join", "code": code, "name": "Guest"})).await;
    let guest_id = guest.expect("joined").await["you"].clone();
    guest.send(json!({"type": "start"})).await;
    assert_eq!(guest.expect("error").await["message"], "only the host can start the game");
    guest.send(json!({"type": "kick", "player": 0})).await;
    assert_eq!(guest.expect("error").await["message"], "only the host can kick players");

    host.send(json!({"type": "kick", "player": guest_id})).await;
    assert_eq!(guest.expect("kicked").await["reason"], "kicked by the host");
    // A kicked player can join again with the code.
    guest.send(json!({"type": "join", "code": code, "name": "Guest"})).await;
    guest.expect("joined").await;

    // After the lobby time, the lobby closes and the code is revoked.
    host.expect("lobby_expired").await;
    guest.expect("lobby_expired").await;
    stranger.send(json!({"type": "join", "code": code, "name": "Late"})).await;
    assert_eq!(stranger.expect("error").await["message"], "unknown or expired invite code");
}

#[tokio::test]
async fn host_picks_the_turn_time() {
    let url = start(fast_config()).await;
    let mut host = Client::connect(&url).await;
    host.send(json!({"type": "create", "name": "Host"})).await;
    let code = host.expect("joined").await["code"].as_str().unwrap().to_string();
    let mut guest = Client::connect(&url).await;
    guest.send(json!({"type": "join", "code": code, "name": "Guest"})).await;
    guest.expect("joined").await;

    guest.send(json!({"type": "settings", "turn_secs": 30})).await;
    assert_eq!(guest.expect("error").await["message"], "only the host can change the settings");
    host.send(json!({"type": "settings", "turn_secs": 42})).await;
    assert_eq!(host.expect("error").await["message"], "this turn time isn't available");
    host.send(json!({"type": "settings", "turn_secs": 120})).await;
    loop {
        let lobby = guest.expect("lobby").await;
        if lobby["turn_secs"] == 120 {
            break;
        }
    }
    host.send(json!({"type": "start"})).await;
    let game = guest.expect("game").await;
    assert_eq!(game["turn_ms"], 120_000);
    assert_eq!(game["choice_ms"], 1000);
    let left = game["deadline_ms"].as_u64().unwrap();
    assert!(left > 100_000, "the turn timer uses the picked time: {left}");
}

#[tokio::test]
async fn invite_codes_can_be_checked_before_joining() {
    let url = start(fast_config()).await;
    let mut host = Client::connect(&url).await;
    host.send(json!({"type": "create", "name": "Host"})).await;
    let code = host.expect("joined").await["code"].as_str().unwrap().to_string();
    let mut guest = Client::connect(&url).await;
    guest.send(json!({"type": "check", "code": code.to_lowercase()})).await;
    assert_eq!(guest.expect("code_valid").await["code"], code);
    guest.send(json!({"type": "check", "code": "ZZZZZZ"})).await;
    assert_eq!(guest.expect("error").await["message"], "unknown or expired invite code");
}

/// Skips messages until a `lobby` message arrives and returns it.
async fn next_lobby(c: &mut Client) -> Value {
    c.expect("lobby").await
}

#[tokio::test]
async fn restart_after_the_game_and_host_transfer() {
    let url = start(fast_config()).await;
    let mut host = Client::connect(&url).await;
    host.send(json!({"type": "create", "name": "Host"})).await;
    let joined = host.expect("joined").await;
    let code = joined["code"].as_str().unwrap().to_string();
    let mut ids = vec![joined["you"].clone()];
    let mut clients = vec![host];
    for name in ["Second", "Third"] {
        let mut c = Client::connect(&url).await;
        c.send(json!({"type": "join", "code": code, "name": name})).await;
        ids.push(c.expect("joined").await["you"].clone());
        clients.push(c);
    }
    clients[0].send(json!({"type": "start"})).await;
    let outcomes = play_all(clients, 21, &[]).await;
    assert!(outcomes.iter().all(|o| o.end["type"] == "game_over"));
    let mut clients: Vec<Client> = outcomes.into_iter().map(|o| o.client.unwrap()).collect();

    // The third player leaves after the game; a guest can't restart.
    clients[2].send(json!({"type": "leave"})).await;
    clients[1].send(json!({"type": "restart"})).await;
    assert_eq!(clients[1].expect("error").await["message"], "only the host can start a new game");

    // The host passes the role on; now only the new host can restart.
    clients[0].send(json!({"type": "transfer_host", "player": ids[1]})).await;
    assert_eq!(clients[1].expect("host").await["host"], ids[1]);
    clients[0].send(json!({"type": "restart"})).await;
    assert_eq!(clients[0].expect("error").await["message"], "only the host can start a new game");
    clients[1].send(json!({"type": "restart"})).await;

    // Both remaining players are back in the lobby under the same code.
    for c in clients.iter_mut().take(2) {
        assert_eq!(c.expect("joined").await["code"], code);
        let lobby = next_lobby(c).await;
        assert_eq!(lobby["host"], ids[1]);
        let names: Vec<&str> = lobby["players"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Host", "Second"]);
    }
    // Someone new can join with the same code.
    let mut late = Client::connect(&url).await;
    late.send(json!({"type": "join", "code": code, "name": "Late"})).await;
    late.expect("joined").await;

    // The host leaves the lobby: the earliest joined player left becomes the host.
    clients[1].send(json!({"type": "leave"})).await;
    loop {
        let lobby = next_lobby(&mut clients[0]).await;
        if lobby["players"].as_array().unwrap().len() == 2 {
            assert_eq!(lobby["host"], ids[0]);
            break;
        }
    }
    clients[0].send(json!({"type": "start"})).await;
    clients[0].expect("game").await;
    late.expect("game").await;
}

#[tokio::test]
async fn host_can_abort_a_running_game_back_to_the_lobby() {
    let url = start(fast_config()).await;
    let (mut clients, _) = lobby(&url, 2).await;
    for c in &mut clients {
        c.expect("game").await;
    }
    clients[1].send(json!({"type": "restart"})).await;
    assert_eq!(clients[1].expect("error").await["message"], "only the host can start a new game");
    clients[0].send(json!({"type": "restart"})).await;
    for c in &mut clients {
        let lobby = next_lobby(c).await;
        assert_eq!(lobby["players"].as_array().unwrap().len(), 2);
    }
}

#[tokio::test]
async fn idle_connections_get_pinged() {
    let url = start(Config { keepalive: Duration::from_millis(200), ..fast_config() }).await;
    let (mut ws, _) = connect_async(url.as_str()).await.unwrap();
    // Nothing is sent by the client; the server pings anyway.
    let msg = timeout(Duration::from_secs(2), ws.next()).await.expect("no ping within 2s");
    assert!(matches!(msg, Some(Ok(Message::Ping(_)))), "expected a ping, got {msg:?}");
}

#[tokio::test]
async fn host_adds_bots_up_to_8_players_and_plays_against_them() {
    let url = start(fast_config()).await;
    let mut host = Client::connect(&url).await;
    host.send(json!({"type": "create", "name": "Host"})).await;
    let code = host.expect("joined").await["code"].as_str().unwrap().to_string();
    host.expect("lobby").await;
    let mut guest = Client::connect(&url).await;
    guest.send(json!({"type": "join", "code": code, "name": "Guest"})).await;
    guest.expect("joined").await;
    host.expect("lobby").await;

    guest.send(json!({"type": "add_bot"})).await;
    assert_eq!(guest.expect("error").await["message"], "only the host can add bots");

    let mut lobby = Value::Null;
    for _ in 0..6 {
        host.send(json!({"type": "add_bot"})).await;
        lobby = host.expect("lobby").await;
    }
    let players = lobby["players"].as_array().unwrap();
    assert_eq!(players.len(), 8);
    assert_eq!(players[2]["name"], "Bot 1");
    assert_eq!(players.iter().filter(|p| p["bot"] == true).count(), 6);
    host.send(json!({"type": "add_bot"})).await;
    assert!(host.expect("error").await["message"].as_str().unwrap().contains("fewer than 8"));

    host.send(json!({"type": "transfer_host", "player": players[2]["id"]})).await;
    assert_eq!(host.expect("error").await["message"], "a bot can't be the host");

    // Kicking a bot frees its place and its name.
    host.send(json!({"type": "kick", "player": players[2]["id"]})).await;
    assert_eq!(host.expect("lobby").await["players"].as_array().unwrap().len(), 7);
    host.send(json!({"type": "add_bot"})).await;
    let lobby = host.expect("lobby").await;
    assert_eq!(lobby["players"].as_array().unwrap().last().unwrap()["name"], "Bot 1");

    // A game with the bots plays to the end.
    guest.send(json!({"type": "leave"})).await;
    host.expect("lobby").await;
    host.send(json!({"type": "start"})).await;
    let out = play(host, 7, Behaviour::default()).await;
    assert_eq!(out.end["type"], "game_over", "{}", out.end);
    assert_eq!(ranking_names(&out.end).len(), 7);
}
