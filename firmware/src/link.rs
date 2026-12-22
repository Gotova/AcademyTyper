//! The app over Wi-Fi: the board answers the app's search on the network and takes up to
//! [`LINKS`] app links at once over TCP (a laptop and a desktop PC of the same person, say), with
//! the packets in encrypted records (`desk_link::sealed`).
//!
//! Only a paired board (one that has the secret from an app over USB) answers searches or takes
//! links. Packets from a link go to the main task like USB packets, with the link's number; its
//! answers come back through that link's [`OUT`].

use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, Ordering};
use desk_link::sealed::{NONCE_LEN, Session, Side};
use desk_link::{FromBoard, Packet, Reader, Sender, ToBoard, discovery};
use embassy_futures::select::{Either, select};
use embassy_net::Stack;
use embassy_net::tcp::TcpSocket;
use embassy_net::udp::{PacketMetadata, UdpSocket};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Timer, with_timeout};
use log::{info, warn};

/// The secret and board id, set by the main task (None: not paired).
pub static PAIRING: Mutex<CriticalSectionRawMutex, RefCell<Option<Pairing>>> = Mutex::new(RefCell::new(None));
/// The Wi-Fi link's secret and the board's id.
pub type Pairing = ([u8; 32], u64);
/// How many apps can be linked over Wi-Fi at once (until 2026-12-22 only one: a second PC that
/// started later never got through, so its words never reached the board).
pub const LINKS: usize = 3;
/// Packets that arrived over Wi-Fi, for the main task, with the number of their link.
pub static IN: Channel<CriticalSectionRawMutex, (u8, Packet<ToBoard>), 8> = Channel::new();
/// What the main task sends to each link's app.
pub static OUT: [Channel<CriticalSectionRawMutex, FromBoard, 8>; LINKS] = [const { Channel::new() }; LINKS];
/// Which links have an app now.
pub static LINKED: [AtomicBool; LINKS] = [const { AtomicBool::new(false) }; LINKS];

/// Without anything from the app for this long the link counts as gone (apps ping every 10 s).
const QUIET: Duration = Duration::from_secs(45);

fn pairing() -> Option<Pairing> {
    PAIRING.lock(|p| *p.borrow())
}

/// Answers the app's searches.
#[embassy_executor::task]
pub async fn discovery_task(stack: Stack<'static>) {
    let mut rx_meta = [PacketMetadata::EMPTY; 4];
    let mut tx_meta = [PacketMetadata::EMPTY; 4];
    let mut rx_buf = [0u8; 256];
    let mut tx_buf = [0u8; 256];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx_buf, &mut tx_meta, &mut tx_buf);
    if let Err(e) = socket.bind(discovery::PORT) {
        warn!("search port: {e:?}");
        return;
    }
    let mut buf = [0u8; 64];
    loop {
        let Ok((n, from)) = socket.recv_from(&mut buf).await else { continue };
        if &buf[..n] != discovery::ASK {
            continue;
        }
        match pairing() {
            Some((_, id)) => {
                let sent = socket.send_to(&discovery::answer(id), from.endpoint).await;
                info!("search from {}: answered ({sent:?})", from.endpoint);
            }
            None => info!("search from {}: not paired, no answer", from.endpoint),
        }
    }
}

/// Takes app links on link `id`, one after the other; [`LINKS`] of these tasks listen on the same
/// port, so that many apps can be linked at once.
#[embassy_executor::task(pool_size = LINKS)]
pub async fn link_task(stack: Stack<'static>, id: u8) {
    let link = id as usize;
    let (mut rx, mut tx) = (vec![0u8; 8192], vec![0u8; 20_480]);
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(QUIET));
        if let Err(e) = socket.accept(discovery::LINK_PORT).await {
            warn!("app link: {e:?}");
            Timer::after(Duration::from_secs(1)).await;
            continue;
        }
        let from = socket.remote_endpoint();
        match pairing() {
            Some((secret, _)) => {
                let result = serve(&mut socket, &secret, id).await;
                LINKED[link].store(false, Ordering::Relaxed);
                info!("app link {id} from {from:?} ended: {result:?}");
            }
            None => info!("app link from {from:?} refused: not paired"),
        }
        socket.abort();
        let _ = socket.flush().await;
        // Messages for the old link are not for the next one.
        while OUT[link].try_receive().is_ok() {}
    }
}

#[derive(Debug)]
enum Ended {
    Closed,
    Forged,
    Io,
}

async fn serve(socket: &mut TcpSocket<'_>, secret: &[u8; 32], id: u8) -> Result<(), Ended> {
    let link = id as usize;
    // Handshake: the app's random bytes, then the board's.
    let mut app_nonce = [0u8; NONCE_LEN];
    read_exact(socket, &mut app_nonce).await?;
    let mut board_nonce = [0u8; NONCE_LEN];
    esp_hal::rng::Rng::new().read(&mut board_nonce);
    write_all(socket, &board_nonce).await?;
    let mut session = Session::new(secret, &app_nonce, &board_nonce, Side::Board);
    let mut reader = Reader::new();
    let mut sender = Sender::default();
    let mut buf = vec![0u8; 2048];
    let mut first = true;
    loop {
        match select(socket.read(&mut buf), OUT[link].receive()).await {
            Either::First(Ok(0)) => return Err(Ended::Closed),
            Either::First(Ok(n)) => {
                let mut packets: Vec<Packet<ToBoard>> = Vec::new();
                let opened = session.open(&buf[..n], |data| reader.push::<ToBoard>(data, |p| packets.extend(p.ok())));
                if opened.is_err() {
                    return Err(Ended::Forged);
                }
                if first && !packets.is_empty() {
                    first = false;
                    LINKED[link].store(true, Ordering::Relaxed);
                    info!("app linked over Wi-Fi (link {id})");
                }
                for p in packets {
                    IN.send((id, p)).await;
                }
            }
            // Reset by the app, or nothing from it for longer than the socket's timeout.
            Either::First(Err(_)) => return Err(Ended::Closed),
            Either::Second(message) => {
                let (_, bytes) = sender.encode(&message);
                let record = session.seal(&bytes).map_err(|_| Ended::Io)?;
                with_timeout(Duration::from_secs(10), write_all(socket, &record)).await.map_err(|_| Ended::Io)??;
            }
        }
    }
}

async fn write_all(socket: &mut TcpSocket<'_>, mut data: &[u8]) -> Result<(), Ended> {
    while !data.is_empty() {
        match socket.write(data).await {
            Ok(0) | Err(_) => return Err(Ended::Io),
            Ok(n) => data = &data[n..],
        }
    }
    Ok(())
}

async fn read_exact(socket: &mut TcpSocket<'_>, out: &mut [u8]) -> Result<(), Ended> {
    let mut got = 0;
    while got < out.len() {
        match with_timeout(Duration::from_secs(5), socket.read(&mut out[got..])).await {
            Ok(Ok(0)) => return Err(Ended::Closed),
            Ok(Ok(n)) => got += n,
            _ => return Err(Ended::Io),
        }
    }
    Ok(())
}
