//! Joining the Wi-Fi networks the app sent over USB, and the time from the internet.
//!
//! The board tries the networks it knows that are in range, the newest first, and joins again
//! when the network drops. Once it has an address it asks a time server (NTP) and the USB task
//! sets the clock chip with the answer, so the clock is right without a PC.
//!
//! Only 2.4 GHz networks work (the chip has no 5 GHz radio). WPA3-only networks are not
//! supported yet; WPA2 and mixed WPA2/WPA3 networks are.

use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use desk_store::Network;
use embassy_futures::select::{Either, select};
use embassy_net::dns::DnsQueryType;
use embassy_net::udp::{PacketMetadata, UdpSocket};
use embassy_net::{Runner, Stack};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use esp_radio::wifi::scan::{AccessPointInfo, ScanConfig};
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{AuthenticationMethod, AuthenticationMethodConfig, Config, Interface, WifiController};
use log::{info, warn};

/// The networks to try, newest first: set whenever the stored list changes.
pub static NETWORKS: Signal<CriticalSectionRawMutex, Vec<Network>> = Signal::new();
/// Joined a network and has an address.
pub static ONLINE: AtomicBool = AtomicBool::new(false);
/// Times from the internet (Unix seconds) for the clock chip.
pub static TIMES: Channel<CriticalSectionRawMutex, i64, 2> = Channel::new();

const JOIN_WAIT: Duration = Duration::from_secs(20);
/// After no known network was found or none could be joined.
const RETRY_AFTER: Duration = Duration::from_secs(30);
const NTP_SERVER: &str = "pool.ntp.org";
const NTP_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Seconds from 1900 (NTP) to 1970 (Unix).
const NTP_TO_UNIX: i64 = 2_208_988_800;

/// Keeps the board on one of its networks.
#[embassy_executor::task]
pub async fn join_task(mut controller: WifiController<'static>, stack: Stack<'static>, mut networks: Vec<Network>) {
    loop {
        if networks.is_empty() {
            networks = NETWORKS.wait().await;
            continue;
        }
        let found = match controller.scan_async(&ScanConfig::default().with_max(30)).await {
            Ok(found) => found,
            Err(e) => {
                warn!("Wi-Fi scan failed: {e:?}");
                networks = wait_or_change(RETRY_AFTER, networks).await;
                continue;
            }
        };
        let mut joined = false;
        for (network, auth) in candidates(&networks, &found) {
            let Ok(ssid) = network.ssid.as_str().try_into() else { continue };
            let config = Config::Station(StationConfig::default().with_ssid(ssid).with_authentication(auth));
            if let Err(e) = controller.set_config(&config) {
                warn!("Wi-Fi config for {}: {e:?}", network.ssid);
                continue;
            }
            info!("joining {}", network.ssid);
            match with_timeout(JOIN_WAIT, controller.connect_async()).await {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => {
                    warn!("joining {} failed: {e:?}", network.ssid);
                    continue;
                }
                Err(_) => {
                    warn!("joining {} took too long", network.ssid);
                    let _ = controller.disconnect_async().await;
                    continue;
                }
            }
            joined = true;
            // Online once DHCP gave an address (or the network dropped first).
            if let Either::First(()) = select(stack.wait_config_up(), controller.wait_for_disconnect_async()).await {
                if let Some(c) = stack.config_v4() {
                    info!("online on {} as {}", network.ssid, c.address);
                }
                ONLINE.store(true, Ordering::Relaxed);
                match select(controller.wait_for_disconnect_async(), NETWORKS.wait()).await {
                    Either::First(_) => info!("Wi-Fi dropped"),
                    Either::Second(new) => {
                        networks = new;
                        let _ = controller.disconnect_async().await;
                    }
                }
                ONLINE.store(false, Ordering::Relaxed);
            }
            break;
        }
        if !joined {
            info!("none of {} known network(s) joined", networks.len());
            networks = wait_or_change(RETRY_AFTER, networks).await;
        } else {
            Timer::after(Duration::from_secs(2)).await;
        }
    }
}

/// The known networks in range, newest first, each with the authentication its access point
/// uses (the strongest one if a name is there twice).
fn candidates(networks: &[Network], found: &[AccessPointInfo]) -> Vec<(Network, AuthenticationMethodConfig)> {
    networks
        .iter()
        .filter_map(|n| {
            let ap = found.iter().filter(|ap| ap.ssid.as_str() == n.ssid).max_by_key(|ap| ap.signal_strength)?;
            let password = n.password.as_str().try_into().ok()?;
            let auth = match ap.auth_method {
                Some(AuthenticationMethod::None) => AuthenticationMethodConfig::Open,
                Some(AuthenticationMethod::Wep) => AuthenticationMethodConfig::Wep(password),
                Some(AuthenticationMethod::Wpa) => AuthenticationMethodConfig::Wpa(password),
                Some(AuthenticationMethod::WpaWpa2Personal) => AuthenticationMethodConfig::WpaWpa2Personal(password),
                _ => AuthenticationMethodConfig::Wpa2Personal(password),
            };
            Some((n.clone(), auth))
        })
        .collect()
}

/// Waits, unless the networks change first; returns the networks to use.
async fn wait_or_change(time: Duration, networks: Vec<Network>) -> Vec<Network> {
    match select(Timer::after(time), NETWORKS.wait()).await {
        Either::First(()) => networks,
        Either::Second(new) => new,
    }
}

#[embassy_executor::task]
pub async fn net_task(mut runner: Runner<'static, Interface>) {
    runner.run().await
}

/// Asks a time server whenever the board is online, every few hours.
#[embassy_executor::task]
pub async fn time_task(stack: Stack<'static>) {
    loop {
        stack.wait_config_up().await;
        match ntp(stack).await {
            Ok(unix) => {
                info!("time from {NTP_SERVER}: {unix}");
                let _ = TIMES.try_send(unix);
                Timer::after(NTP_EVERY).await;
            }
            Err(e) => {
                warn!("asking {NTP_SERVER}: {e}");
                Timer::after(Duration::from_secs(60)).await;
            }
        }
    }
}

/// One SNTP request: Unix seconds.
async fn ntp(stack: Stack<'static>) -> Result<i64, String> {
    let addrs = stack.dns_query(NTP_SERVER, DnsQueryType::A).await.map_err(|e| alloc::format!("{e:?}"))?;
    let addr = *addrs.first().ok_or("no address")?;
    let mut rx_meta = [PacketMetadata::EMPTY; 2];
    let mut tx_meta = [PacketMetadata::EMPTY; 2];
    let mut rx_buf = [0u8; 128];
    let mut tx_buf = [0u8; 128];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx_buf, &mut tx_meta, &mut tx_buf);
    socket.bind(50_123).map_err(|e| alloc::format!("{e:?}"))?;
    // Version 4, client mode; the rest stays zero.
    let mut request = [0u8; 48];
    request[0] = 0x23;
    socket.send_to(&request, (addr, 123)).await.map_err(|e| alloc::format!("{e:?}"))?;
    let mut answer = [0u8; 48];
    let (n, _) = with_timeout(Duration::from_secs(5), socket.recv_from(&mut answer))
        .await
        .map_err(|_| String::from("no answer"))?
        .map_err(|e| alloc::format!("{e:?}"))?;
    if n < 48 {
        return Err("short answer".into());
    }
    // The transmit timestamp's seconds.
    let secs = u32::from_be_bytes([answer[40], answer[41], answer[42], answer[43]]) as i64;
    if secs == 0 {
        return Err("no time in the answer".into());
    }
    Ok(secs - NTP_TO_UNIX)
}
