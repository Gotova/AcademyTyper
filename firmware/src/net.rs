//! HTTPS downloads over Wi-Fi (weather now, calendar links later), always encrypted and with the
//! server's certificate checked, like the app (SOVEREIGN_GATE.md 6).
//!
//! TLS 1.3 with `embedded-tls`. Its certificate check takes one root and walks the server's chain
//! strictly from the last certificate back to the server's own. Some servers send extra or doubled
//! intermediates (iCloud sends Apple's intermediate twice, signed by DigiCert and by Apple), which
//! that walk rejects; [`Verifier`] therefore tries every root against the chain as sent and
//! against shorter pieces of it, and takes the first that checks out (signatures, dates and the
//! host name, all by embedded-tls). The roots are in `firmware/certs` (exported from Windows' root
//! store): Let's Encrypt (ISRG Root X1), Google (GlobalSign Root CA, GTS Root R1), Microsoft,
//! Apple and many others (DigiCert Global Root G2 / G3).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};
use desk_net::{Link, Parsed, Response};
use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::TcpSocket;
use embassy_net::{IpAddress, Stack};
use embassy_time::Duration;
use embedded_tls::pki::CertVerifier;
use embedded_tls::{Aes128GcmSha256, Certificate, CertificateEntryRef, CertificateRef, CertificateVerifyRef, CryptoProvider, CryptoRngCore, TlsClock, TlsConfig, TlsConnection, TlsContext, TlsError, TlsVerifier};

/// The board's time (Unix seconds, 0 = unknown), for checking certificate dates. (No 64-bit
/// atomics on this chip; u32 lasts until 2106.)
pub static UNIX: AtomicU32 = AtomicU32::new(0);

/// Answers bigger than this are refused (calendar links with years of history reach a few MB).
const MAX_BODY: usize = 3 * 1024 * 1024;
/// The biggest server certificate checked (RSA certificates with many names reach a few KB).
const CERT_SIZE: usize = 8192;

const ROOTS: &[(&str, &[u8])] = &[
    ("isrg-root-x1", include_bytes!("../certs/isrg-root-x1.der")),
    ("globalsign-root-ca", include_bytes!("../certs/globalsign-root-ca.der")),
    ("gts-root-r1", include_bytes!("../certs/gts-root-r1.der")),
    ("digicert-global-root-g2", include_bytes!("../certs/digicert-global-root-g2.der")),
    ("digicert-global-root-g3", include_bytes!("../certs/digicert-global-root-g3.der")),
];

/// One download at a time: two TLS handshakes at once take the chip long enough for servers to
/// give up (seen as a reset connection), and each needs about 40 KB of buffers.
static ONE_AT_A_TIME: embassy_sync::mutex::Mutex<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, ()> = embassy_sync::mutex::Mutex::new(());

/// Downloads a link (following up to four redirects): the body of a 200 answer.
pub async fn get(stack: Stack<'static>, url: &str) -> Result<Vec<u8>, String> {
    let _turn = ONE_AT_A_TIME.lock().await;
    let mut link = Link::parse(url).ok_or("not a web link")?;
    for _ in 0..5 {
        let answer = fetch(stack, &link).await?;
        match answer.status {
            200 => return Ok(answer.body),
            301 | 302 | 303 | 307 | 308 => {
                let to = answer.location.ok_or("redirect without a target")?;
                link = if to.starts_with('/') { Link { host: link.host, path: to } } else { Link::parse(&to).ok_or("redirect to a non-web link")? };
            }
            status => return Err(format!("HTTP {status}")),
        }
    }
    Err("too many redirects".into())
}

async fn fetch(stack: Stack<'static>, link: &Link) -> Result<Response, String> {
    if UNIX.load(Ordering::Relaxed) == 0 {
        return Err("the time is unknown, so certificates can't be checked".into());
    }
    let addresses = stack.dns_query(&link.host, DnsQueryType::A).await.map_err(|e| format!("DNS: {e:?}"))?;
    let address = *addresses.first().ok_or("DNS: no address")?;
    attempt(stack, address, link).await
}

/// The root a host's certificate most likely comes from (tried first, to save time).
fn likely_root(host: &str) -> &'static str {
    let ends = |s: &str| host == s || host.ends_with(&format!(".{s}"));
    if ends("google.com") || ends("googleusercontent.com") {
        "globalsign-root-ca"
    } else if ends("office365.com") || ends("outlook.com") || ends("live.com") || ends("microsoft.com") {
        "digicert-global-root-g2"
    } else if ends("icloud.com") || ends("apple.com") {
        "digicert-global-root-g3"
    } else {
        "isrg-root-x1"
    }
}

async fn attempt(stack: Stack<'static>, address: IpAddress, link: &Link) -> Result<Response, String> {
    let other = |e: String| e;
    let (mut rx, mut tx) = (vec![0u8; 4096], vec![0u8; 2048]);
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(20)));
    socket.connect((address, 443)).await.map_err(|e| other(format!("connecting to {}: {e:?}", link.host)))?;

    // TLS records are up to 16 KB plus a header.
    let (mut read_buf, mut write_buf) = (vec![0u8; 16_640], vec![0u8; 16_640]);
    let config = TlsConfig::new().with_server_name(&link.host).enable_rsa_signatures();
    let mut tls = TlsConnection::new(socket, &mut read_buf, &mut write_buf);
    let verifier = Verifier { first: likely_root(&link.host), host: link.host.clone(), chosen: None };
    let mut provider = Box::new(Provider { rng: Rng(esp_hal::rng::Rng::new()), verifier });
    match tls.open(TlsContext::new(&config, &mut *provider)).await {
        Ok(()) => {}
        Err(TlsError::InvalidCertificate | TlsError::InvalidSignature) => return Err(format!("the certificate of {} is not trusted", link.host)),
        Err(e) => return Err(other(format!("TLS with {}: {e:?}", link.host))),
    }

    let request = desk_net::request(link);
    let mut sent = 0;
    while sent < request.len() {
        sent += tls.write(&request[sent..]).await.map_err(|e| other(format!("sending: {e:?}")))?;
    }
    tls.flush().await.map_err(|e| other(format!("sending: {e:?}")))?;

    let mut raw = Vec::new();
    let mut chunk = vec![0u8; 2048];
    loop {
        let (n, closed) = match tls.read(&mut chunk).await {
            Ok(0) | Err(TlsError::ConnectionClosed) => (0, true),
            Ok(n) => (n, false),
            Err(e) => return Err(other(format!("reading: {e:?}"))),
        };
        raw.extend_from_slice(&chunk[..n]);
        if raw.len() > MAX_BODY {
            return Err(other("the answer is too big".to_string()));
        }
        // Parsing reads (and unpacks) the whole answer, so only once it may be complete: after
        // every piece it would take minutes for a calendar of a few MB.
        if !closed && !desk_net::may_be_whole(&raw) {
            continue;
        }
        match desk_net::parse(&raw, closed) {
            Parsed::Done(answer) => return Ok(answer),
            Parsed::Bad(e) => return Err(other(format!("answer from {}: {e}", link.host))),
            Parsed::Incomplete if closed => return Err(other("cut off".to_string())),
            Parsed::Incomplete => {}
        }
    }
}

struct Provider {
    rng: Rng,
    verifier: Verifier,
}

type Checker = CertVerifier<'static, Aes128GcmSha256, Clock, CERT_SIZE>;

/// Checks the server's certificate against every root and against pieces of the chain it sent
/// (see the module notes); embedded-tls does each check.
struct Verifier {
    /// The root to try first.
    first: &'static str,
    host: String,
    /// The check that passed, for the signature over the handshake that follows.
    chosen: Option<Box<Checker>>,
}

/// The chains to try, as indexes into the certificates the server sent (0 is its own): the whole
/// chain, then shorter ones ending earlier, then its own with each single other one.
fn pieces(count: usize) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = (1..=count).rev().map(|n| (0..n).collect()).collect();
    for i in 2..count {
        out.push(vec![0, i]);
    }
    out
}

fn copy<'a>(e: &CertificateEntryRef<'a>) -> CertificateEntryRef<'a> {
    match e {
        CertificateEntryRef::X509(d) => CertificateEntryRef::X509(d),
        CertificateEntryRef::RawPublicKey(d) => CertificateEntryRef::RawPublicKey(d),
    }
}

impl TlsVerifier<Aes128GcmSha256> for Verifier {
    fn set_hostname_verification(&mut self, hostname: &str) -> Result<(), TlsError> {
        self.host = hostname.into();
        Ok(())
    }

    fn verify_certificate(&mut self, transcript: &<Aes128GcmSha256 as embedded_tls::TlsCipherSuite>::Hash, mut cert: CertificateRef) -> Result<(), TlsError> {
        let mut roots: Vec<&(&str, &[u8])> = ROOTS.iter().collect();
        roots.sort_by_key(|(name, _)| *name != self.first);
        for (name, root) in roots {
            for piece in pieces(cert.entries.len()) {
                let mut trial = CertificateRef::with_context(&[]);
                for &i in &piece {
                    trial.add(copy(&cert.entries[i]))?;
                }
                let mut check: Box<Checker> = Box::new(CertVerifier::new(Certificate::X509(root)));
                check.set_hostname_verification(&self.host)?;
                if check.verify_certificate(transcript, trial).is_err() {
                    continue;
                }
                // The real check on the server's own message, so its raw bytes are kept for the
                // signature that follows; only the list of certificates is the piece that passed.
                let kept: Vec<CertificateEntryRef> = piece.iter().map(|&i| copy(&cert.entries[i])).collect();
                cert.entries.clear();
                for e in kept {
                    cert.add(e)?;
                }
                let mut real: Box<Checker> = Box::new(CertVerifier::new(Certificate::X509(root)));
                real.set_hostname_verification(&self.host)?;
                real.verify_certificate(transcript, cert)?;
                if piece.len() > 1 && piece != (0..piece.len()).collect::<Vec<_>>() || *name != self.first {
                    log::info!("{}: certificate checked against {name}", self.host);
                }
                self.chosen = Some(real);
                return Ok(());
            }
        }
        Err(TlsError::InvalidCertificate)
    }

    fn verify_signature(&mut self, verify: CertificateVerifyRef) -> Result<(), TlsError> {
        self.chosen.as_mut().ok_or(TlsError::InvalidCertificate)?.verify_signature(verify)
    }
}

impl CryptoProvider for Provider {
    type CipherSuite = Aes128GcmSha256;
    type Signature = [u8; 0];

    fn rng(&mut self) -> impl CryptoRngCore {
        &mut self.rng
    }

    fn verifier(&mut self) -> Result<&mut impl TlsVerifier<Aes128GcmSha256>, TlsError> {
        Ok(&mut self.verifier)
    }
}

/// The certificate check's clock.
struct Clock;

impl TlsClock for Clock {
    fn now() -> Option<u64> {
        let t = UNIX.load(Ordering::Relaxed);
        (t > 0).then_some(u64::from(t))
    }
}

/// The chip's random numbers (true random while the radio is on).
struct Rng(esp_hal::rng::Rng);

impl rand_core::RngCore for Rng {
    fn next_u32(&mut self) -> u32 {
        self.0.random()
    }
    fn next_u64(&mut self) -> u64 {
        (self.0.random() as u64) << 32 | self.0.random() as u64
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.0.read(dest);
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        self.0.read(dest);
        Ok(())
    }
}

impl rand_core::CryptoRng for Rng {}
