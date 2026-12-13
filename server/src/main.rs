use server::net::{Config, serve_all};
use tokio::net::TcpListener;

const DEFAULT_PORT: u16 = 16767;

#[tokio::main]
async fn main() {
    let explicit = std::env::args().nth(1).or_else(|| std::env::var("CARDS_ADDR").ok());
    let mut listeners = Vec::new();
    match explicit {
        Some(addr) => {
            let listener = TcpListener::bind(&addr).await.unwrap_or_else(|e| panic!("can't listen on {addr}: {e}"));
            listeners.push(listener);
        }
        None => {
            // Both IPv6 and IPv4: "localhost" often resolves to the IPv6 address first, and
            // browsers would otherwise try that before falling back to IPv4. On most systems
            // the IPv6 socket accepts IPv4 too, so the second bind may fail; that's fine.
            for addr in [format!("[::]:{DEFAULT_PORT}"), format!("0.0.0.0:{DEFAULT_PORT}")] {
                match TcpListener::bind(&addr).await {
                    Ok(listener) => listeners.push(listener),
                    Err(e) if !listeners.is_empty() && e.kind() == std::io::ErrorKind::AddrInUse => {}
                    Err(e) => eprintln!("can't listen on {addr}: {e}"),
                }
            }
            if listeners.is_empty() {
                panic!("can't listen on port {DEFAULT_PORT}");
            }
        }
    }
    for listener in &listeners {
        println!("listening on ws://{}", listener.local_addr().expect("bound"));
    }
    serve_all(listeners, Config::default()).await;
}
