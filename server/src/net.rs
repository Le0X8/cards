//! WebSocket server: connections, lobbies with invite codes, and running games.
//!
//! Every lobby/game is an actor task ([`Room`]) that owns its state. Connections
//! forward parsed messages to their room and receive messages through a channel.

use crate::bot;
use crate::game::{Action, Game, TimerKind, card_name};
use crate::protocol::{ClientMsg, LobbyPlayer, RankEntry, SeatInfo, ServerMsg};
use futures_util::{SinkExt, StreamExt};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;

#[derive(Clone, Debug)]
pub struct Config {
    pub turn_time: Duration,
    pub choice_time: Duration,
    /// How long a lobby stays open before its code is revoked.
    pub lobby_time: Duration,
    /// How long a game waits while every player is disconnected.
    pub pause_time: Duration,
    /// Delay before a bot acts, so humans can follow.
    pub bot_delay: Duration,
    pub max_players: usize,
    /// Turn timeouts in a row until a player is set AFK.
    pub afk_timeouts: u32,
    /// How often to ping each connection. Proxies close quiet WebSockets (Cloudflare after
    /// 100 s, nginx after 60 s by default), and nothing may be sent for minutes in a lobby.
    pub keepalive: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            turn_time: Duration::from_secs(15),
            choice_time: Duration::from_secs(10),
            lobby_time: Duration::from_secs(10 * 60),
            pause_time: Duration::from_secs(2 * 60),
            bot_delay: Duration::from_millis(1000),
            max_players: 10,
            afk_timeouts: 3,
            keepalive: Duration::from_secs(30),
        }
    }
}

/// Bots can only be added while a lobby has fewer players than this.
pub const MAX_WITH_BOTS: usize = 8;

/// The turn times the host can pick in the lobby.
pub const TURN_SECONDS: [u64; 6] = [5, 15, 30, 60, 90, 120];

const MAX_MESSAGE: usize = 16 * 1024;
const MAX_NAME: usize = 20;
const BUUH_COOLDOWN: Duration = Duration::from_millis(500);
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

type RoomTx = mpsc::UnboundedSender<RoomMsg>;

#[derive(Default)]
struct Registry {
    /// Invite codes of open lobbies.
    codes: HashMap<String, RoomTx>,
    /// Reconnect tokens of players in a lobby or game.
    tokens: HashMap<String, RoomTx>,
}

type Reg = Arc<Mutex<Registry>>;

/// Messages to a connection.
enum Out {
    Msg(Box<ServerMsg>),
    /// The connection no longer belongs to this room.
    Detach { code: String },
}

#[derive(Clone)]
struct Conn {
    id: u64,
    tx: mpsc::UnboundedSender<Out>,
}

impl Conn {
    fn send(&self, msg: ServerMsg) {
        let _ = self.tx.send(Out::Msg(Box::new(msg)));
    }
}

type JoinReply = oneshot::Sender<Result<(u32, String), String>>;

enum RoomMsg {
    Join { name: String, conn: Conn, reply: JoinReply },
    Reconnect { token: String, conn: Conn, reply: JoinReply },
    Client { pid: u32, msg: ClientMsg },
    Malformed { pid: u32 },
    Disconnected { pid: u32, conn_id: u64 },
}

/// Writes a timestamped debug line to stderr.
pub fn log(scope: &str, msg: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let s = now.as_secs();
    eprintln!(
        "{:02}:{:02}:{:02}.{:03} [{scope}] {msg}",
        (s / 3600) % 24,
        (s / 60) % 60,
        s % 60,
        now.subsec_millis()
    );
}

/// Describes an action with card names, e.g. "lay [red 5, red 6] on stack #2 smuggling [blue 10]".
fn describe_action(game: &Game, action: &Action) -> String {
    let names = |ids: &[u16]| {
        ids.iter()
            .map(|id| game.find_card(*id).map(|c| format!("{} #{id}", card_name(&c))).unwrap_or(format!("unknown #{id}")))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match action {
        Action::Play { cards, stack, smuggle } => {
            let target = stack.map_or("a new stack".to_string(), |s| format!("stack #{s}"));
            let smuggled = if smuggle.is_empty() { String::new() } else { format!(" smuggling [{}]", names(smuggle)) };
            format!("lay [{}] on {target}{smuggled}", names(cards))
        }
        Action::Give { cards } => format!("give [{}]", names(cards)),
        other => format!("{other:?}"),
    }
}

/// Accepts WebSocket connections on one listener.
pub async fn serve(listener: TcpListener, config: Config) {
    serve_all(vec![listener], config).await;
}

/// Accepts WebSocket connections on several listeners (e.g. IPv6 and IPv4) sharing the same rooms.
pub async fn serve_all(listeners: Vec<TcpListener>, config: Config) {
    let reg = Reg::default();
    let config = Arc::new(config);
    let conn_ids = Arc::new(AtomicU64::new(0));
    let mut tasks = Vec::new();
    for listener in listeners {
        let (reg, config, conn_ids) = (reg.clone(), config.clone(), conn_ids.clone());
        tasks.push(tokio::spawn(async move {
            loop {
                let (stream, addr) = match listener.accept().await {
                    Ok(accepted) => accepted,
                    Err(e) => {
                        // E.g. too many open files: don't spin, try again shortly.
                        log("accept", &format!("failed: {e}"));
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    }
                };
                let _ = stream.set_nodelay(true);
                let id = conn_ids.fetch_add(1, Ordering::Relaxed);
                log(&format!("conn {id}"), &format!("connected from {addr}"));
                tokio::spawn(handle_conn(stream, id, reg.clone(), config.clone()));
            }
        }));
    }
    for task in tasks {
        let _ = task.await;
    }
}

async fn handle_conn(stream: TcpStream, id: u64, reg: Reg, config: Arc<Config>) {
    let Ok(ws) = tokio_tungstenite::accept_async(stream).await else { return };
    let (mut sink, mut source) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Out>();
    let conn = Conn { id, tx };
    // The room this connection belongs to: (room, player id, code).
    let mut room: Option<(RoomTx, u32, String)> = None;
    let mut keepalive = tokio::time::interval_at(Instant::now() + config.keepalive, config.keepalive);

    loop {
        tokio::select! {
            _ = keepalive.tick() => {
                // Browsers answer pings on their own.
                if sink.send(Message::Ping(Default::default())).await.is_err() {
                    log(&format!("conn {id}"), "keepalive ping failed, closing");
                    break;
                }
            }
            incoming = source.next() => {
                let text = match incoming {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Binary(_))) => {
                        on_malformed(&room, &conn);
                        continue;
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        log(&format!("conn {id}"), "closed by the client");
                        break;
                    }
                    Some(Err(e)) => {
                        log(&format!("conn {id}"), &format!("connection error: {e}"));
                        break;
                    }
                    Some(Ok(_)) => continue,
                };
                let parsed = if text.len() > MAX_MESSAGE { None } else { serde_json::from_str::<ClientMsg>(&text).ok() };
                match parsed {
                    None => {
                        let shown: String = text.chars().take(200).collect();
                        log(&format!("conn {id}"), &format!("malformed message: {shown}"));
                        on_malformed(&room, &conn);
                    }
                    Some(msg) => {
                        if let Some(joined) = on_message(msg, &mut room, &conn, &reg, &config).await {
                            room = Some(joined);
                        }
                    }
                }
            }
            out = rx.recv() => match out {
                Some(Out::Msg(msg)) => {
                    let json = serde_json::to_string(&msg).expect("server messages serialize");
                    if sink.send(Message::text(json)).await.is_err() {
                        log(&format!("conn {id}"), "sending failed, closing");
                        break;
                    }
                }
                Some(Out::Detach { code }) => {
                    if room.as_ref().is_some_and(|(_, _, c)| *c == code) {
                        room = None;
                    }
                }
                None => break,
            },
        }
    }
    if let Some((rtx, pid, _)) = room {
        let _ = rtx.send(RoomMsg::Disconnected { pid, conn_id: id });
    }
}

fn on_malformed(room: &Option<(RoomTx, u32, String)>, conn: &Conn) {
    match room {
        Some((rtx, pid, _)) => {
            let _ = rtx.send(RoomMsg::Malformed { pid: *pid });
        }
        None => conn.send(ServerMsg::Error { message: "malformed message".into() }),
    }
}

/// Handles one message. Returns the new room if the connection just joined one.
async fn on_message(
    msg: ClientMsg,
    room: &mut Option<(RoomTx, u32, String)>,
    conn: &Conn,
    reg: &Reg,
    config: &Arc<Config>,
) -> Option<(RoomTx, u32, String)> {
    let error = |message: &str| conn.send(ServerMsg::Error { message: message.into() });
    match msg {
        ClientMsg::Create { .. } | ClientMsg::Join { .. } | ClientMsg::Reconnect { .. } if room.is_some() => {
            error("you are already in a lobby or game");
            None
        }
        ClientMsg::Create { name } => {
            let rtx = spawn_room(reg, config.clone());
            request_join(rtx, |reply| RoomMsg::Join { name, conn: conn.clone(), reply }, conn).await
        }
        ClientMsg::Check { code } => {
            let code = code.trim().to_uppercase();
            let open = reg.lock().unwrap().codes.contains_key(&code);
            log(&format!("conn {}", conn.id), &format!("checks code {code}: {}", if open { "open" } else { "unknown" }));
            if open {
                conn.send(ServerMsg::CodeValid { code });
            } else {
                error("unknown or expired invite code");
            }
            None
        }
        ClientMsg::Join { code, name } => {
            let rtx = reg.lock().unwrap().codes.get(&code.trim().to_uppercase()).cloned();
            match rtx {
                Some(rtx) => request_join(rtx, |reply| RoomMsg::Join { name, conn: conn.clone(), reply }, conn).await,
                None => {
                    error("unknown or expired invite code");
                    None
                }
            }
        }
        ClientMsg::Reconnect { token } => {
            let rtx = reg.lock().unwrap().tokens.get(&token).cloned();
            match rtx {
                Some(rtx) => request_join(rtx, |reply| RoomMsg::Reconnect { token, conn: conn.clone(), reply }, conn).await,
                None => {
                    error("unknown token");
                    None
                }
            }
        }
        msg => {
            match room {
                Some((rtx, pid, _)) => {
                    let _ = rtx.send(RoomMsg::Client { pid: *pid, msg });
                }
                None => error("you are not in a lobby or game"),
            }
            None
        }
    }
}

async fn request_join(
    rtx: RoomTx,
    make: impl FnOnce(JoinReply) -> RoomMsg,
    conn: &Conn,
) -> Option<(RoomTx, u32, String)> {
    let (reply, answer) = oneshot::channel();
    if rtx.send(make(reply)).is_err() {
        conn.send(ServerMsg::Error { message: "this lobby is closed".into() });
        return None;
    }
    match answer.await {
        Ok(Ok((pid, code))) => Some((rtx, pid, code)),
        Ok(Err(message)) => {
            conn.send(ServerMsg::Error { message });
            None
        }
        Err(_) => {
            conn.send(ServerMsg::Error { message: "this lobby is closed".into() });
            None
        }
    }
}

fn random_string(rng: &mut impl Rng, alphabet: &[u8], len: usize) -> String {
    (0..len).map(|_| alphabet[rng.random_range(0..alphabet.len())] as char).collect()
}

fn spawn_room(reg: &Reg, config: Arc<Config>) -> RoomTx {
    let (tx, rx) = mpsc::unbounded_channel();
    let mut rng = StdRng::from_os_rng();
    let code = {
        let mut r = reg.lock().unwrap();
        let code = loop {
            let code = random_string(&mut rng, CODE_ALPHABET, 6);
            if !r.codes.contains_key(&code) {
                break code;
            }
        };
        r.codes.insert(code.clone(), tx.clone());
        code
    };
    let room = Room {
        code,
        reg: reg.clone(),
        lobby_expires: Instant::now() + config.lobby_time,
        turn_time: config.turn_time,
        config,
        rng,
        self_tx: tx.clone(),
        members: Vec::new(),
        host: 0,
        next_pid: 0,
        game: None,
        stage: Stage::Lobby,
        ranking: Vec::new(),
        ended_expires: Instant::now(),
        closed: false,
    };
    tokio::spawn(room.run(rx));
    tx
}

struct Member {
    pid: u32,
    name: String,
    token: String,
    conn: Option<Conn>,
    afk: bool,
    timeouts: u32,
    last_buuh: Option<Instant>,
    /// Removed from the game (invalid move). Kept so seats stay in place.
    kicked: bool,
    /// Left after the game ended. Kept so seats stay in place for the final view.
    left: bool,
    /// Added by the host: always played by the bot, never connected, has no token.
    bot: bool,
}

impl Member {
    fn send(&self, msg: ServerMsg) {
        if let Some(conn) = &self.conn {
            conn.send(msg);
        }
    }
}

struct GameCtx {
    game: Game,
    deadline: Option<Instant>,
    seen_timer: u64,
    paused_since: Option<Instant>,
    bot_at: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Lobby,
    Playing,
    /// The game is over; the results stay until the host restarts (or the room expires).
    Ended,
}

struct Room {
    code: String,
    reg: Reg,
    config: Arc<Config>,
    rng: StdRng,
    self_tx: RoomTx,
    /// In a running game, the index is the seat.
    members: Vec<Member>,
    host: u32,
    next_pid: u32,
    lobby_expires: Instant,
    /// Picked by the host in the lobby.
    turn_time: Duration,
    /// The running game, or the finished one while `stage` is `Ended`.
    game: Option<GameCtx>,
    stage: Stage,
    /// Results of the finished game (for players who reconnect).
    ranking: Vec<RankEntry>,
    /// When an ended room closes if the host doesn't restart.
    ended_expires: Instant,
    closed: bool,
}

impl Room {
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<RoomMsg>) {
        while !self.closed {
            let wake = self.next_wake();
            tokio::select! {
                msg = rx.recv() => match msg {
                    Some(msg) => self.handle(msg),
                    None => break,
                },
                _ = tokio::time::sleep_until(wake) => self.on_wake(),
            }
        }
        self.close();
    }

    fn next_wake(&self) -> Instant {
        let far = Instant::now() + Duration::from_secs(3600);
        match (self.stage, &self.game) {
            (Stage::Lobby, _) | (Stage::Playing, None) => self.lobby_expires,
            (Stage::Ended, _) => self.ended_expires,
            (Stage::Playing, Some(ctx)) => match ctx.paused_since {
                Some(since) => since + self.config.pause_time,
                None => [ctx.deadline, ctx.bot_at].into_iter().flatten().min().unwrap_or(far),
            },
        }
    }

    fn log(&self, msg: &str) {
        log(&self.code, msg);
    }

    /// "Name (seat 2, id 5)" for logs.
    fn who(&self, i: usize) -> String {
        let m = &self.members[i];
        format!("{} (seat {i}, id {})", m.name, m.pid)
    }

    fn game_mut(&mut self) -> &mut Game {
        &mut self.game.as_mut().expect("game is running").game
    }

    fn member(&self, pid: u32) -> Option<usize> {
        self.members.iter().position(|m| m.pid == pid && !m.kicked && !m.left)
    }

    fn playing(&self) -> bool {
        self.stage == Stage::Playing
    }

    fn is_host(&self, i: usize) -> bool {
        self.members[i].pid == self.host
    }

    /// Hands the host status to the next player in join order (except `except`),
    /// preferring someone who is connected.
    fn pass_host(&mut self, except: Option<usize>) {
        let eligible = |m: &(usize, &Member)| Some(m.0) != except && !m.1.kicked && !m.1.left && !m.1.bot;
        let next = self
            .members
            .iter()
            .enumerate()
            .filter(eligible)
            .find(|(_, m)| m.conn.is_some())
            .or_else(|| self.members.iter().enumerate().find(eligible))
            .map(|(i, _)| i);
        if let Some(i) = next {
            self.set_host(i);
        }
    }

    fn set_host(&mut self, i: usize) {
        if self.members[i].pid == self.host {
            return;
        }
        self.host = self.members[i].pid;
        self.log(&format!("{} is the host now", self.who(i)));
        let host = self.host;
        for m in &self.members {
            m.send(ServerMsg::Host { host });
        }
    }

    fn handle(&mut self, msg: RoomMsg) {
        match msg {
            RoomMsg::Join { name, conn, reply } => {
                let conn_id = conn.id;
                let result = self.join(name.clone(), conn);
                match &result {
                    Ok((pid, _)) => self.log(&format!("{name:?} joined as id {pid} (conn {conn_id})")),
                    Err(e) => self.log(&format!("{name:?} couldn't join (conn {conn_id}): {e}")),
                }
                let _ = reply.send(result);
            }
            RoomMsg::Reconnect { token, conn, reply } => {
                let conn_id = conn.id;
                let result = self.reconnect(token, conn);
                match &result {
                    Ok((pid, _)) => {
                        let i = self.members.iter().position(|m| m.pid == *pid).unwrap_or(0);
                        self.log(&format!("{} reconnected (conn {conn_id})", self.who(i)));
                    }
                    Err(e) => self.log(&format!("reconnect failed (conn {conn_id}): {e}")),
                }
                let _ = reply.send(result);
            }
            RoomMsg::Client { pid, msg } => {
                if let Some(i) = self.member(pid) {
                    self.on_client(i, msg);
                }
            }
            RoomMsg::Malformed { pid } => {
                if let Some(i) = self.member(pid) {
                    self.log(&format!("malformed message from {}", self.who(i)));
                    if self.playing() {
                        self.kick_from_game(i, "malformed message");
                    } else {
                        self.members[i].send(ServerMsg::Error { message: "malformed message".into() });
                    }
                }
            }
            RoomMsg::Disconnected { pid, conn_id } => {
                let Some(i) = self.member(pid) else { return };
                if self.members[i].conn.as_ref().is_none_or(|c| c.id != conn_id) {
                    return; // an old connection that was already replaced
                }
                self.members[i].conn = None;
                match self.stage {
                    Stage::Playing => {
                        self.log(&format!("{} disconnected, a bot takes over", self.who(i)));
                        self.after_change();
                    }
                    Stage::Lobby => self.remove_from_lobby(i),
                    Stage::Ended => {
                        self.log(&format!("{} disconnected", self.who(i)));
                        if self.is_host(i) {
                            // Someone who's still here should be able to restart.
                            self.pass_host(Some(i));
                        }
                        if self.members.iter().all(|m| m.conn.is_none()) {
                            self.log("everyone left after the game, closing");
                            self.closed = true;
                        }
                    }
                }
            }
        }
    }

    fn join(&mut self, name: String, conn: Conn) -> Result<(u32, String), String> {
        if self.stage != Stage::Lobby {
            return Err("the game has already started".into());
        }
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err(format!("names need 1 to {MAX_NAME} characters"));
        }
        if self.members.len() >= self.config.max_players {
            return Err("this lobby is full".into());
        }
        let pid = self.next_pid;
        self.next_pid += 1;
        if self.members.is_empty() {
            self.host = pid;
        }
        let token = random_string(&mut self.rng, b"0123456789abcdef", 32);
        self.reg.lock().unwrap().tokens.insert(token.clone(), self.self_tx.clone());
        conn.send(ServerMsg::Joined { code: self.code.clone(), token: token.clone(), you: pid });
        self.members.push(Member {
            pid,
            name,
            token,
            conn: Some(conn),
            afk: false,
            timeouts: 0,
            last_buuh: None,
            kicked: false,
            left: false,
            bot: false,
        });
        self.broadcast_lobby();
        Ok((pid, self.code.clone()))
    }

    /// Adds a bot player to the lobby, named "Bot 1", "Bot 2", ... (the lowest free number).
    fn add_bot(&mut self) {
        let name = (1..)
            .map(|n| format!("Bot {n}"))
            .find(|name| !self.members.iter().any(|m| &m.name == name))
            .unwrap();
        let pid = self.next_pid;
        self.next_pid += 1;
        self.log(&format!("host added {name} (id {pid})"));
        self.members.push(Member {
            pid,
            name,
            token: String::new(),
            conn: None,
            afk: false,
            timeouts: 0,
            last_buuh: None,
            kicked: false,
            left: false,
            bot: true,
        });
        self.broadcast_lobby();
    }

    /// The first member played by a person (for a new host).
    fn first_human(&self) -> Option<usize> {
        self.members.iter().position(|m| !m.bot)
    }

    fn reconnect(&mut self, token: String, conn: Conn) -> Result<(u32, String), String> {
        let Some(i) = self.members.iter().position(|m| m.token == token && !m.kicked && !m.left && !m.bot) else {
            return Err("unknown token".into());
        };
        let m = &mut self.members[i];
        if let Some(old) = m.conn.replace(conn.clone()) {
            old.send(ServerMsg::Error { message: "you connected from somewhere else".into() });
            let _ = old.tx.send(Out::Detach { code: self.code.clone() });
        }
        conn.send(ServerMsg::Joined { code: self.code.clone(), token, you: m.pid });
        let pid = m.pid;
        match self.stage {
            Stage::Playing => self.after_change(),
            Stage::Lobby => self.broadcast_lobby(),
            Stage::Ended => self.send_results(i),
        }
        Ok((pid, self.code.clone()))
    }

    fn on_client(&mut self, i: usize, msg: ClientMsg) {
        let error = |room: &Room, message: &str| room.members[i].send(ServerMsg::Error { message: message.into() });
        // Host controls that work at any stage.
        match msg {
            ClientMsg::TransferHost { player } => {
                if !self.is_host(i) {
                    return error(self, "only the host can pass on the host role");
                }
                match self.member(player) {
                    Some(t) if self.members[t].bot => error(self, "a bot can't be the host"),
                    Some(t) if t != i => {
                        self.set_host(t);
                        if self.stage == Stage::Lobby {
                            self.broadcast_lobby();
                        }
                    }
                    _ => error(self, "unknown player"),
                }
                return;
            }
            ClientMsg::Restart => {
                if !self.is_host(i) {
                    return error(self, "only the host can start a new game");
                }
                if self.stage == Stage::Lobby {
                    return error(self, "the lobby is already open");
                }
                self.log(&format!("{} restarts ({:?})", self.who(i), self.stage));
                self.restart();
                return;
            }
            _ => {}
        }
        if self.stage == Stage::Ended {
            match msg {
                ClientMsg::Leave => {
                    self.log(&format!("{} left after the game", self.who(i)));
                    self.detach(i);
                    let m = &mut self.members[i];
                    m.left = true;
                    self.reg.lock().unwrap().tokens.remove(&m.token);
                    if self.is_host(i) {
                        self.pass_host(Some(i));
                    }
                    if self.members.iter().all(|m| m.conn.is_none()) {
                        self.closed = true;
                    }
                }
                _ => error(self, "the game is over, wait for the host to start a new one"),
            }
            return;
        }
        if self.stage == Stage::Lobby {
            match msg {
                ClientMsg::Leave => {
                    self.log(&format!("{} left the lobby", self.who(i)));
                    self.detach(i);
                    self.remove_from_lobby(i);
                }
                ClientMsg::Kick { player } => {
                    if self.members[i].pid != self.host {
                        return error(self, "only the host can kick players");
                    }
                    match self.member(player) {
                        Some(t) if t != i => {
                            self.log(&format!("host kicked {} from the lobby", self.who(t)));
                            self.members[t].send(ServerMsg::Kicked { reason: "kicked by the host".into() });
                            self.detach(t);
                            self.remove_from_lobby(t);
                        }
                        _ => error(self, "unknown player"),
                    }
                }
                ClientMsg::AddBot => {
                    if !self.is_host(i) {
                        error(self, "only the host can add bots")
                    } else if self.members.len() >= MAX_WITH_BOTS {
                        error(self, &format!("bots can only be added while there are fewer than {MAX_WITH_BOTS} players"))
                    } else {
                        self.add_bot();
                    }
                }
                ClientMsg::Settings { turn_secs } => {
                    if self.members[i].pid != self.host {
                        error(self, "only the host can change the settings")
                    } else if !TURN_SECONDS.contains(&turn_secs) {
                        error(self, "this turn time isn't available")
                    } else {
                        self.turn_time = Duration::from_secs(turn_secs);
                        self.log(&format!("turn time set to {turn_secs}s"));
                        self.broadcast_lobby();
                    }
                }
                ClientMsg::Start => {
                    if self.members[i].pid != self.host {
                        error(self, "only the host can start the game")
                    } else if self.members.len() < 2 {
                        error(self, "at least 2 players are needed")
                    } else {
                        self.start_game();
                    }
                }
                _ => error(self, "the game hasn't started yet"),
            }
            return;
        }

        match msg {
            ClientMsg::Leave => {
                // Counts as a disconnect: a bot plays until the player reconnects.
                self.log(&format!("{} left the game (counts as a disconnect)", self.who(i)));
                self.detach(i);
                if self.is_host(i) {
                    self.pass_host(Some(i));
                }
                self.after_change();
            }
            ClientMsg::Buuh => {
                let now = Instant::now();
                let m = &mut self.members[i];
                if m.last_buuh.is_some_and(|t| now < t + BUUH_COOLDOWN) {
                    return;
                }
                m.last_buuh = Some(now);
                self.log(&format!("{} says buuh", self.who(i)));
                self.game_mut().buuh(i);
                self.after_change();
            }
            ClientMsg::Afk { on } => {
                let m = &mut self.members[i];
                m.afk = on;
                m.timeouts = 0;
                self.log(&format!("{} turned AFK {}", self.who(i), if on { "on" } else { "off" }));
                self.after_change();
            }
            ClientMsg::Action { epoch, action } => {
                let described = describe_action(&self.game.as_ref().unwrap().game, &action);
                let current = self.game_mut().epoch;
                self.log(&format!("{} sends {described} (client epoch {epoch}, server epoch {current})", self.who(i)));
                if !self.game_mut().status(i).in_game() {
                    self.log("  refused: not in the game anymore");
                    return error(self, "you are not in the game anymore");
                }
                let is_report = matches!(action, Action::Report { .. });
                if self.members[i].afk && !is_report {
                    self.log("  refused: player is AFK");
                    return error(self, "turn AFK off first");
                }
                // Reports may come in at any time, so they don't need a matching epoch.
                if !is_report && epoch < current {
                    self.log("  ignored: stale epoch");
                    self.members[i].send(ServerMsg::Stale { epoch: current });
                    return;
                }
                if !is_report && epoch > current {
                    return self.kick_from_game(i, "invalid move: unknown epoch");
                }
                match self.game_mut().apply(i, action) {
                    Ok(()) => {
                        self.log("  ok");
                        self.members[i].timeouts = 0;
                        self.after_change();
                    }
                    Err(e) => self.kick_from_game(i, &format!("invalid move: {e}")),
                }
            }
            ClientMsg::Kick { .. } | ClientMsg::Start | ClientMsg::Settings { .. } | ClientMsg::AddBot => {
                error(self, "the game is already running")
            }
            ClientMsg::Create { .. }
            | ClientMsg::Join { .. }
            | ClientMsg::Reconnect { .. }
            | ClientMsg::Check { .. }
            | ClientMsg::TransferHost { .. }
            | ClientMsg::Restart => {}
        }
    }

    fn detach(&mut self, i: usize) {
        if let Some(conn) = self.members[i].conn.take() {
            let _ = conn.tx.send(Out::Detach { code: self.code.clone() });
        }
    }

    fn remove_from_lobby(&mut self, i: usize) {
        let m = self.members.remove(i);
        if !m.bot {
            self.reg.lock().unwrap().tokens.remove(&m.token);
        }
        // Bots alone don't keep a lobby open.
        let Some(first) = self.first_human() else {
            self.closed = true;
            return;
        };
        if m.pid == self.host {
            self.host = self.members[first].pid;
        }
        self.broadcast_lobby();
    }

    fn broadcast_lobby(&self) {
        let expires_in_ms = self.lobby_expires.saturating_duration_since(Instant::now()).as_millis() as u64;
        let players: Vec<LobbyPlayer> =
            self.members.iter().map(|m| LobbyPlayer { id: m.pid, name: m.name.clone(), bot: m.bot }).collect();
        for m in &self.members {
            m.send(ServerMsg::Lobby {
                code: self.code.clone(),
                host: self.host,
                players: players.clone(),
                expires_in_ms,
                turn_secs: self.turn_time.as_secs(),
            });
        }
    }

    fn start_game(&mut self) {
        self.reg.lock().unwrap().codes.remove(&self.code);
        self.stage = Stage::Playing;
        let game = Game::new(self.members.len(), self.rng.random());
        let names: Vec<String> = (0..self.members.len()).map(|i| self.who(i)).collect();
        self.log(&format!("game started: {}, turn time {}s", names.join(", "), self.turn_time.as_secs()));
        self.game = Some(GameCtx { seen_timer: game.timer_epoch.wrapping_sub(1), game, deadline: None, paused_since: None, bot_at: None });
        self.after_change();
    }

    fn kick_from_game(&mut self, i: usize, reason: &str) {
        self.log(&format!("kicking {}: {reason}", self.who(i)));
        let Some(ctx) = &mut self.game else { return };
        ctx.game.kick(i);
        let m = &mut self.members[i];
        m.kicked = true;
        m.send(ServerMsg::Kicked { reason: reason.into() });
        self.reg.lock().unwrap().tokens.remove(&m.token);
        self.detach(i);
        if self.is_host(i) {
            self.pass_host(Some(i));
        }
        self.after_change();
    }

    fn bot_controlled(&self, seat: usize) -> bool {
        let m = &self.members[seat];
        !m.kicked && (m.conn.is_none() || m.afk)
    }

    fn on_wake(&mut self) {
        let now = Instant::now();
        if self.stage == Stage::Ended {
            if now >= self.ended_expires {
                self.log("nobody started a new game, closing");
                for m in &self.members {
                    m.send(ServerMsg::LobbyExpired);
                }
                self.closed = true;
            }
            return;
        }
        let Some(ctx) = &mut self.game else {
            if now >= self.lobby_expires {
                self.log("lobby expired");
                for m in &self.members {
                    m.send(ServerMsg::LobbyExpired);
                }
                self.closed = true;
            }
            return;
        };
        if let Some(since) = ctx.paused_since {
            if now >= since + self.config.pause_time {
                self.abort("nobody came back");
            }
            return;
        }
        if ctx.bot_at.is_some_and(|t| now >= t) {
            ctx.bot_at = None;
            self.run_bots();
        }
        let ctx = self.game.as_mut().unwrap();
        if ctx.deadline.is_some_and(|t| now >= t) {
            ctx.deadline = None;
            let before = ctx.game.summary();
            log(&self.code, &format!("time ran out ({before})"));
            if let Some(p) = ctx.game.timeout() {
                let m = &mut self.members[p];
                m.timeouts += 1;
                let (count, limit) = (m.timeouts, self.config.afk_timeouts);
                if count >= limit {
                    m.afk = true;
                }
                self.log(&format!("{} timed out ({count} in a row){}", self.who(p), if count >= limit { ", now AFK" } else { "" }));
            }
        }
        self.after_change();
    }

    fn run_bots(&mut self) {
        let awaiting = self.game.as_ref().unwrap().game.awaiting();
        for seat in awaiting {
            if !self.bot_controlled(seat) {
                continue;
            }
            let ctx = self.game.as_mut().unwrap();
            let Some(mv) = bot::choose(&ctx.game, seat, &mut self.rng) else { continue };
            let described = describe_action(&ctx.game, &mv.action);
            log(&self.code, &format!("bot for {} ({}) {described}{}", self.members[seat].name, seat, if mv.buuh { " after saying buuh" } else { "" }));
            let ctx = self.game.as_mut().unwrap();
            if mv.buuh {
                ctx.game.buuh(seat);
            }
            if let Err(e) = ctx.game.apply(seat, mv.action.clone()) {
                // A bug in the bot must not punish the player; the timer will handle it.
                log(&self.code, &format!("BUG: the bot made an invalid move {:?}: {e}", mv.action));
            }
        }
    }

    /// Call after every change to a running game: timers, bots, pausing, broadcasting.
    fn after_change(&mut self) {
        let now = Instant::now();
        let config = self.config.clone();
        let bots_needed = {
            let ctx = self.game.as_ref().unwrap();
            ctx.game.awaiting().into_iter().any(|s| self.bot_controlled(s))
        };
        // People still in the game (bot players never pause or abort it).
        let in_game: Vec<usize> = {
            let game = &self.game.as_ref().unwrap().game;
            (0..self.members.len())
                .filter(|&s| game.status(s).in_game() && !self.members[s].kicked && !self.members[s].bot)
                .collect()
        };
        let everyone_away = in_game.iter().all(|&s| self.bot_controlled(s));
        let anyone_disconnected = in_game.iter().any(|&s| self.members[s].conn.is_none());

        let ctx = self.game.as_mut().unwrap();
        let events = ctx.game.drain_events();
        let over = ctx.game.is_over();
        let duration = match ctx.game.timer_kind() {
            TimerKind::Turn => Some(self.turn_time),
            TimerKind::Choice => Some(config.choice_time),
            TimerKind::None => None,
        };
        if ctx.game.timer_epoch != ctx.seen_timer {
            ctx.seen_timer = ctx.game.timer_epoch;
            ctx.deadline = duration.map(|d| now + d);
        }

        if !events.is_empty() {
            for e in &events {
                log(&self.code, &format!("  event {}", serde_json::to_string(e).unwrap_or_default()));
            }
            log(&self.code, &format!("  state {}", ctx.game.summary()));
        }
        if !over && !in_game.is_empty() && everyone_away {
            if !anyone_disconnected {
                self.broadcast_game(events);
                return self.abort("everyone is AFK");
            }
            if ctx.paused_since.is_none() {
                log(&self.code, "everyone still in the game is away, pausing");
            }
            ctx.paused_since.get_or_insert(now);
            ctx.bot_at = None;
        } else if ctx.paused_since.take().is_some() {
            log(&self.code, "someone is back, resuming");
            ctx.deadline = duration.map(|d| now + d);
        }
        if ctx.paused_since.is_none() && bots_needed && ctx.bot_at.is_none() {
            ctx.bot_at = Some(now + config.bot_delay);
        }

        self.broadcast_game(events);
        if over {
            self.finish();
        }
    }

    fn broadcast_game(&self, events: Vec<crate::game::Event>) {
        let ctx = self.game.as_ref().unwrap();
        let seats: Vec<SeatInfo> = self
            .members
            .iter()
            .map(|m| SeatInfo { id: m.pid, name: m.name.clone(), connected: m.conn.is_some(), afk: m.afk, bot: m.bot })
            .collect();
        let deadline_ms = match ctx.paused_since {
            Some(_) => None,
            None => ctx.deadline.map(|d| d.saturating_duration_since(Instant::now()).as_millis() as u64),
        };
        for (seat, m) in self.members.iter().enumerate() {
            if m.kicked || m.left {
                continue;
            }
            m.send(ServerMsg::Game {
                view: ctx.game.view(seat),
                seats: seats.clone(),
                events: events.clone(),
                deadline_ms,
                paused: ctx.paused_since.is_some(),
                host: self.host,
                turn_ms: self.turn_time.as_millis() as u64,
                choice_ms: self.config.choice_time.as_millis() as u64,
            });
        }
    }

    fn finish(&mut self) {
        let ctx = self.game.as_ref().unwrap();
        let ranking: Vec<RankEntry> = ctx
            .game
            .ranking
            .clone()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(place, seat)| RankEntry {
                place: place + 1,
                seat,
                id: self.members[seat].pid,
                name: self.members[seat].name.clone(),
            })
            .collect();
        let order: Vec<String> = ranking.iter().map(|r| format!("{}. {}", r.place, r.name)).collect();
        self.log(&format!("game over: {}", order.join(", ")));
        for m in &self.members {
            m.send(ServerMsg::GameOver { ranking: ranking.clone() });
        }
        // The room stays: the host can start a new game with the same code.
        self.stage = Stage::Ended;
        self.ranking = ranking;
        self.ended_expires = Instant::now() + self.config.lobby_time;
        let host = self.members.iter().position(|m| m.pid == self.host);
        if host.is_none_or(|h| self.members[h].conn.is_none() || self.members[h].kicked) {
            self.pass_host(host);
        }
    }

    /// The final state and results, for someone who reconnects after the game.
    fn send_results(&self, i: usize) {
        let Some(ctx) = &self.game else { return };
        let seats: Vec<SeatInfo> = self
            .members
            .iter()
            .map(|m| SeatInfo { id: m.pid, name: m.name.clone(), connected: m.conn.is_some(), afk: m.afk, bot: m.bot })
            .collect();
        let m = &self.members[i];
        m.send(ServerMsg::Game {
            view: ctx.game.view(i),
            seats,
            events: Vec::new(),
            deadline_ms: None,
            paused: false,
            host: self.host,
            turn_ms: self.turn_time.as_millis() as u64,
            choice_ms: self.config.choice_time.as_millis() as u64,
        });
        m.send(ServerMsg::GameOver { ranking: self.ranking.clone() });
    }

    /// Back to the lobby with the same code. Everyone still connected comes along, as if
    /// they had rejoined; the others are let go.
    fn restart(&mut self) {
        let old = std::mem::take(&mut self.members);
        let mut gone = Vec::new();
        for mut m in old {
            // Bot players come along, disconnected people are let go.
            if m.kicked || m.left || (m.conn.is_none() && !m.bot) {
                gone.push(m);
                continue;
            }
            m.afk = false;
            m.timeouts = 0;
            m.last_buuh = None;
            self.members.push(m);
        }
        {
            let mut reg = self.reg.lock().unwrap();
            for m in &gone {
                reg.tokens.remove(&m.token);
            }
        }
        for m in &gone {
            if let Some(conn) = &m.conn {
                let _ = conn.tx.send(Out::Detach { code: self.code.clone() });
            }
        }
        self.game = None;
        self.ranking.clear();
        let Some(first) = self.first_human() else {
            self.closed = true;
            return;
        };
        if !self.members.iter().any(|m| m.pid == self.host) {
            self.host = self.members[first].pid;
        }
        // Reopen the lobby under the same code (a new one in the unlikely case it was taken).
        {
            let mut reg = self.reg.lock().unwrap();
            if reg.codes.get(&self.code).is_some_and(|tx| !tx.same_channel(&self.self_tx)) {
                let code = loop {
                    let code = random_string(&mut self.rng, CODE_ALPHABET, 6);
                    if !reg.codes.contains_key(&code) {
                        break code;
                    }
                };
                self.code = code;
            }
            reg.codes.insert(self.code.clone(), self.self_tx.clone());
        }
        for m in &self.members {
            m.send(ServerMsg::Joined { code: self.code.clone(), token: m.token.clone(), you: m.pid });
        }
        self.stage = Stage::Lobby;
        self.lobby_expires = Instant::now() + self.config.lobby_time;
        let names: Vec<String> = self.members.iter().map(|m| m.name.clone()).collect();
        self.log(&format!("lobby reopened with {}", names.join(", ")));
        self.broadcast_lobby();
    }

    fn abort(&mut self, reason: &str) {
        self.log(&format!("game aborted: {reason}"));
        for m in &self.members {
            m.send(ServerMsg::Aborted { reason: reason.into() });
        }
        self.closed = true;
    }

    /// Revokes the code and all tokens and lets go of all connections.
    fn close(&mut self) {
        let mut reg = self.reg.lock().unwrap();
        reg.codes.remove(&self.code);
        for m in &self.members {
            reg.tokens.remove(&m.token);
        }
        drop(reg);
        for i in 0..self.members.len() {
            self.detach(i);
        }
    }
}
