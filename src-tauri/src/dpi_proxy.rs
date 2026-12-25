use crate::models::{DpiAutoResult, DpiStatus, DpiTargetProbe};
use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex as AsyncMutex;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

const DNS_CACHE_TTL: Duration = Duration::from_secs(300);
const MAX_HTTP_HEADER_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiStrategy {
    TlsRecSni,
    TlsRec1Byte,
    TlsRecMulti,
    TlsRecSniBytes,
    HybridTlsTcp,
    TcpSniSplit,
    Tcp1ByteFirst,
    TcpChunks,
}

impl DpiStrategy {
    pub fn all() -> &'static [DpiStrategy] {
        &[
            DpiStrategy::TlsRecSni,
            DpiStrategy::TlsRecSniBytes,
            DpiStrategy::HybridTlsTcp,
            DpiStrategy::TlsRecMulti,
            DpiStrategy::TlsRec1Byte,
            DpiStrategy::TcpSniSplit,
            DpiStrategy::Tcp1ByteFirst,
            DpiStrategy::TcpChunks,
        ]
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim() {
            "tls_rec_sni" => Self::TlsRecSni,
            "tls_rec_1byte" => Self::TlsRec1Byte,
            "tls_rec_multi" => Self::TlsRecMulti,
            "tls_rec_sni_bytes" => Self::TlsRecSniBytes,
            "hybrid_tls_tcp" => Self::HybridTlsTcp,
            "tcp_sni_split" => Self::TcpSniSplit,
            "tcp_1byte_first" => Self::Tcp1ByteFirst,
            "tcp_chunks" => Self::TcpChunks,
            _ => Self::TlsRecSni,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TlsRecSni => "tls_rec_sni",
            Self::TlsRec1Byte => "tls_rec_1byte",
            Self::TlsRecMulti => "tls_rec_multi",
            Self::TlsRecSniBytes => "tls_rec_sni_bytes",
            Self::HybridTlsTcp => "hybrid_tls_tcp",
            Self::TcpSniSplit => "tcp_sni_split",
            Self::Tcp1ByteFirst => "tcp_1byte_first",
            Self::TcpChunks => "tcp_chunks",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::TlsRecSni => "TLS Record Split (SNI)",
            Self::TlsRec1Byte => "TLS Record Split (1 байт)",
            Self::TlsRecMulti => "TLS Record Multi-split (3 части)",
            Self::TlsRecSniBytes => "TLS Record SNI побайтово (усиленный)",
            Self::HybridTlsTcp => "Гибрид TLS + TCP Split (12 мс)",
            Self::TcpSniSplit => "TCP Split по SNI",
            Self::Tcp1ByteFirst => "TCP 1 байт + остаток (SpoofDPI)",
            Self::TcpChunks => "TCP мелкие чанки (2 байта)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DpiConfig {
    pub enabled: bool,
    pub strategy: DpiStrategy,
    pub use_doh: bool,
}

impl Default for DpiConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            strategy: DpiStrategy::TlsRecSni,
            use_doh: true,
        }
    }
}

pub struct DpiProxy {
    pub port: u16,
    pub config: Arc<Mutex<DpiConfig>>,
    dns_cache: Arc<AsyncMutex<HashMap<String, (Vec<IpAddr>, Instant)>>>,
    doh_client: reqwest::Client,
    active_connections: Arc<AtomicU64>,
    total_requests: Arc<AtomicU64>,
}

impl DpiProxy {
    pub fn start(preferred_port: u16, initial_cfg: DpiConfig) -> Result<Arc<Self>> {
        let std_listener = if preferred_port != 0 {
            std::net::TcpListener::bind(("127.0.0.1", preferred_port))
                .or_else(|_| std::net::TcpListener::bind(("127.0.0.1", 0)))?
        } else {
            std::net::TcpListener::bind(("127.0.0.1", 0))?
        };
        std_listener.set_nonblocking(true)?;
        let port = std_listener.local_addr()?.port();

        let doh_client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_millis(1800))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let proxy = Arc::new(Self {
            port,
            config: Arc::new(Mutex::new(initial_cfg)),
            dns_cache: Arc::new(AsyncMutex::new(HashMap::new())),
            doh_client,
            active_connections: Arc::new(AtomicU64::new(0)),
            total_requests: Arc::new(AtomicU64::new(0)),
        });

        let proxy_loop = proxy.clone();
        tauri::async_runtime::spawn(async move {
            let listener = match TcpListener::from_std(std_listener) {
                Ok(l) => l,
                Err(_) => return,
            };
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let p = proxy_loop.clone();
                tauri::async_runtime::spawn(async move {
                    p.active_connections.fetch_add(1, Ordering::Relaxed);
                    p.total_requests.fetch_add(1, Ordering::Relaxed);
                    let _ = p.handle_client(stream).await;
                    p.active_connections.fetch_sub(1, Ordering::Relaxed);
                });
            }
        });

        Ok(proxy)
    }

    pub fn proxy_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn update_config(&self, enabled: bool, strategy: &str, use_doh: bool) {
        let mut cfg = self.config.lock().unwrap();
        cfg.enabled = enabled;
        cfg.strategy = DpiStrategy::from_str_lossy(strategy);
        cfg.use_doh = use_doh;
    }

    pub fn config_snapshot(&self) -> DpiConfig {
        self.config.lock().unwrap().clone()
    }

    pub fn status(&self) -> DpiStatus {
        let cfg = self.config.lock().unwrap();
        DpiStatus {
            running: true,
            address: self.proxy_url(),
            port: self.port,
            strategy: cfg.strategy.as_str().to_string(),
            use_doh: cfg.use_doh,
            active_connections: self.active_connections.load(Ordering::Relaxed),
            total_requests: self.total_requests.load(Ordering::Relaxed),
        }
    }

    async fn resolve_host(&self, host: &str, port: u16, use_doh: bool) -> Result<Vec<SocketAddr>> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }

        if use_doh {
            {
                let cache = self.dns_cache.lock().await;
                if let Some((ips, ts)) = cache.get(host) {
                    if ts.elapsed() < DNS_CACHE_TTL && !ips.is_empty() {
                        return Ok(ips.iter().map(|ip| SocketAddr::new(*ip, port)).collect());
                    }
                }
            }

            if let Ok(ips) = self.query_doh(host).await {
                if !ips.is_empty() {
                    let mut cache = self.dns_cache.lock().await;
                    if cache.len() >= 512 {
                        cache.clear();
                    }
                    cache.insert(host.to_string(), (ips.clone(), Instant::now()));
                    return Ok(ips.into_iter().map(|ip| SocketAddr::new(ip, port)).collect());
                }
            }
        }

        let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
            .await
            .with_context(|| format!("DNS lookup failed for {host}:{port}"))?
            .collect();
        if addrs.is_empty() {
            return Err(anyhow!("No addresses resolved for {host}:{port}"));
        }
        Ok(addrs)
    }

    async fn query_doh(&self, host: &str) -> Result<Vec<IpAddr>> {
        let endpoints = [
            format!("https://dns.adguard-dns.com/resolve?name={host}&type=A"),
            format!("https://dns.quad9.net:5053/dns-query?name={host}&type=A"),
            format!("https://doh.sb/dns-query?name={host}&type=A"),
            format!("https://1.1.1.1/dns-query?name={host}&type=A"),
            format!("https://8.8.8.8/resolve?name={host}&type=A"),
            format!("https://dns.nextdns.io/?name={host}&type=A"),
        ];
        let mut set = tokio::task::JoinSet::new();
        for url in endpoints {
            let cli = self.doh_client.clone();
            set.spawn(async move {
                let resp = cli
                    .get(&url)
                    .header("Accept", "application/dns-json")
                    .send()
                    .await
                    .ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let json = resp.json::<Value>().await.ok()?;
                let answers = json.get("Answer")?.as_array()?;
                let ips: Vec<IpAddr> = answers
                    .iter()
                    .filter(|a| a.get("type").and_then(|t| t.as_u64()) == Some(1))
                    .filter_map(|a| a.get("data").and_then(|d| d.as_str()))
                    .filter_map(|s| s.parse::<IpAddr>().ok())
                    .collect();
                if ips.is_empty() { None } else { Some(ips) }
            });
        }
        while let Some(res) = set.join_next().await {
            if let Ok(Some(ips)) = res {
                set.abort_all();
                return Ok(ips);
            }
        }
        Err(anyhow!("DoH returned no A records for {host}"))
    }

    async fn connect_upstream(&self, host: &str, port: u16, use_doh: bool) -> Result<TcpStream> {
        let addrs = self.resolve_host(host, port, use_doh).await?;
        let mut last_err = None;
        for addr in addrs {
            match tokio::time::timeout(Duration::from_secs(8), TcpStream::connect(addr)).await {
                Ok(Ok(stream)) => {
                    let _ = stream.set_nodelay(true);
                    return Ok(stream);
                }
                Ok(Err(e)) => last_err = Some(anyhow!(e)),
                Err(_) => last_err = Some(anyhow!("connect timeout to {addr}")),
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow!("failed to connect {host}:{port}")))
    }

    async fn handle_client(&self, mut client: TcpStream) -> Result<()> {
        let mut first = [0u8; 1];
        if tokio::time::timeout(Duration::from_secs(10), client.read_exact(&mut first))
            .await
            .is_err()
        {
            return Ok(());
        }

        if first[0] == 0x05 {
            self.handle_socks5(client).await
        } else {
            self.handle_http(client, first[0]).await
        }
    }

    async fn handle_socks5(&self, mut client: TcpStream) -> Result<()> {
        let hs_timeout = Duration::from_secs(10);
        let mut nmethods_buf = [0u8; 1];
        tokio::time::timeout(hs_timeout, client.read_exact(&mut nmethods_buf))
            .await
            .map_err(|_| anyhow!("SOCKS5 handshake timeout"))??;
        let nmethods = nmethods_buf[0] as usize;
        if nmethods > 0 {
            let mut methods = vec![0u8; nmethods];
            tokio::time::timeout(hs_timeout, client.read_exact(&mut methods))
                .await
                .map_err(|_| anyhow!("SOCKS5 methods timeout"))??;
        }
        // No authentication
        client.write_all(&[0x05, 0x00]).await?;

        let mut req_head = [0u8; 4];
        tokio::time::timeout(hs_timeout, client.read_exact(&mut req_head))
            .await
            .map_err(|_| anyhow!("SOCKS5 request timeout"))??;
        if req_head[0] != 0x05 || req_head[1] != 0x01 {
            let _ = client
                .write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await;
            return Ok(());
        }

        let host = match req_head[3] {
            0x01 => {
                let mut ip = [0u8; 4];
                tokio::time::timeout(hs_timeout, client.read_exact(&mut ip))
                    .await
                    .map_err(|_| anyhow!("SOCKS5 ipv4 timeout"))??;
                std::net::Ipv4Addr::from(ip).to_string()
            }
            0x03 => {
                let mut len_b = [0u8; 1];
                tokio::time::timeout(hs_timeout, client.read_exact(&mut len_b))
                    .await
                    .map_err(|_| anyhow!("SOCKS5 domain len timeout"))??;
                let mut dom = vec![0u8; len_b[0] as usize];
                tokio::time::timeout(hs_timeout, client.read_exact(&mut dom))
                    .await
                    .map_err(|_| anyhow!("SOCKS5 domain timeout"))??;
                String::from_utf8_lossy(&dom).to_string()
            }
            0x04 => {
                let mut ip = [0u8; 16];
                tokio::time::timeout(hs_timeout, client.read_exact(&mut ip))
                    .await
                    .map_err(|_| anyhow!("SOCKS5 ipv6 timeout"))??;
                std::net::Ipv6Addr::from(ip).to_string()
            }
            _ => {
                let _ = client
                    .write_all(&[0x05, 0x08, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                    .await;
                return Ok(());
            }
        };

        let mut port_buf = [0u8; 2];
        tokio::time::timeout(hs_timeout, client.read_exact(&mut port_buf))
            .await
            .map_err(|_| anyhow!("SOCKS5 port timeout"))??;
        let port = u16::from_be_bytes(port_buf);

        let cfg = self.config_snapshot();
        let upstream = match self.connect_upstream(&host, port, cfg.use_doh).await {
            Ok(s) => s,
            Err(e) => {
                let _ = client
                    .write_all(&[0x05, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                    .await;
                return Err(e);
            }
        };

        client
            .write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
            .await?;
        relay_with_dpi(client, upstream, cfg).await
    }

    async fn handle_http(&self, mut client: TcpStream, first_byte: u8) -> Result<()> {
        let mut buf = Vec::with_capacity(1024);
        buf.push(first_byte);
        let mut tmp = [0u8; 1024];

        let header_end = loop {
            if let Some(pos) = find_double_crlf(&buf) {
                break pos;
            }
            if buf.len() >= MAX_HTTP_HEADER_BYTES {
                return Err(anyhow!("HTTP header too large"));
            }
            let n = tokio::time::timeout(Duration::from_secs(10), client.read(&mut tmp))
                .await
                .map_err(|_| anyhow!("HTTP header read timeout"))??;
            if n == 0 {
                return Ok(());
            }
            buf.extend_from_slice(&tmp[..n]);
        };

        let header_bytes = &buf[..header_end];
        let leftover = &buf[header_end..];
        let header_str = String::from_utf8_lossy(header_bytes);
        let mut lines = header_str.split("\r\n");
        let request_line = lines.next().unwrap_or("");
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("");
        let version = parts.next().unwrap_or("HTTP/1.1");

        let cfg = self.config_snapshot();

        if method.eq_ignore_ascii_case("CONNECT") {
            let (host, port) = parse_host_port(target, 443)?;
            if should_use_eu_relay(&host) && (port == 443 || port == 80) {
                if let Ok(ws) = connect_eu_ws_relay(&host, port).await {
                    client
                        .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                        .await?;
                    return pump_tcp_ws(client, ws).await;
                }
            }
            let upstream = match self.connect_upstream(&host, port, cfg.use_doh).await {
                Ok(s) => s,
                Err(e) => {
                    let _ = client
                        .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                        .await;
                    return Err(e);
                }
            };
            client
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .await?;
            return relay_with_dpi(client, upstream, cfg).await;
        }

        // Plain HTTP proxy request (e.g. GET http://example.com/path HTTP/1.1)
        let (host, port, path) = parse_http_url_target(target, &header_str)?;
        let mut upstream = self.connect_upstream(&host, port, cfg.use_doh).await?;

        let mut rebuilt = format!("{method} {path} {version}\r\n");
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if line.to_ascii_lowercase().starts_with("proxy-connection:") {
                continue;
            }
            rebuilt.push_str(line);
            rebuilt.push_str("\r\n");
        }
        rebuilt.push_str("\r\n");

        if cfg.enabled {
            let raw = rebuilt.as_bytes();
            let split_at = raw.len().min(16);
            upstream.write_all(&raw[..split_at]).await?;
            upstream.flush().await?;
            tokio::time::sleep(Duration::from_millis(3)).await;
            upstream.write_all(&raw[split_at..]).await?;
        } else {
            upstream.write_all(rebuilt.as_bytes()).await?;
        }
        if !leftover.is_empty() {
            upstream.write_all(leftover).await?;
        }
        upstream.flush().await?;

        let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
        Ok(())
    }
}

fn find_double_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| pos + 4)
}

fn parse_host_port(target: &str, default_port: u16) -> Result<(String, u16)> {
    let t = target.trim();
    if let Some(rest) = t.strip_prefix('[') {
        if let Some((ip, tail)) = rest.split_once(']') {
            let port = tail
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(default_port);
            return Ok((ip.to_string(), port));
        }
    }
    if let Some((h, p)) = t.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return Ok((h.to_string(), port));
        }
    }
    if t.is_empty() {
        return Err(anyhow!("Empty target host"));
    }
    Ok((t.to_string(), default_port))
}

fn parse_http_url_target(target: &str, headers: &str) -> Result<(String, u16, String)> {
    if let Some(rest) = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("https://"))
    {
        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };
        let (host, port) = parse_host_port(authority, 80)?;
        return Ok((host, port, path.to_string()));
    }

    for line in headers.split("\r\n").skip(1) {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("host") {
                let (host, port) = parse_host_port(val.trim(), 80)?;
                let path = if target.is_empty() { "/" } else { target };
                return Ok((host, port, path.to_string()));
            }
        }
    }
    Err(anyhow!("Cannot determine HTTP target host"))
}

/// Parses TLS ClientHello (after 5-byte TLS record header) and returns byte range of SNI hostname.
pub fn find_sni_range(handshake_payload: &[u8]) -> Option<(usize, usize)> {
    // Handshake type 0x01 = ClientHello, 3-byte length, 2-byte version, 32-byte random => >= 38 bytes
    if handshake_payload.len() < 38 || handshake_payload[0] != 0x01 {
        return None;
    }
    let mut pos: usize = 4 + 2 + 32; // type(1) + len(3) + version(2) + random(32)

    // Session ID
    let sid_len = *handshake_payload.get(pos)? as usize;
    pos = pos.checked_add(1 + sid_len)?;

    // Cipher Suites
    let cs_hi = *handshake_payload.get(pos)? as usize;
    let cs_lo = *handshake_payload.get(pos + 1)? as usize;
    let cs_len = (cs_hi << 8) | cs_lo;
    pos = pos.checked_add(2 + cs_len)?;

    // Compression Methods
    let cm_len = *handshake_payload.get(pos)? as usize;
    pos = pos.checked_add(1 + cm_len)?;

    // Extensions length
    let ext_hi = *handshake_payload.get(pos)? as usize;
    let ext_lo = *handshake_payload.get(pos + 1)? as usize;
    let ext_total_len = (ext_hi << 8) | ext_lo;
    pos = pos.checked_add(2)?;
    let ext_end = pos.checked_add(ext_total_len)?.min(handshake_payload.len());

    while pos + 4 <= ext_end {
        let ext_type = ((handshake_payload[pos] as u16) << 8) | (handshake_payload[pos + 1] as u16);
        let ext_len =
            ((handshake_payload[pos + 2] as usize) << 8) | (handshake_payload[pos + 3] as usize);
        pos += 4;
        let data_end = pos.checked_add(ext_len)?;
        if data_end > ext_end {
            break;
        }
        if ext_type == 0x0000 && ext_len >= 5 {
            // Server Name List length (2), Name Type (1 == 0x00), Name Length (2)
            let name_type = handshake_payload[pos + 2];
            let name_len = ((handshake_payload[pos + 3] as usize) << 8)
                | (handshake_payload[pos + 4] as usize);
            let name_start = pos + 5;
            let name_end = name_start.checked_add(name_len)?;
            if name_type == 0x00 && name_end <= data_end && name_len > 0 {
                return Some((name_start, name_end));
            }
        }
        pos = data_end;
    }

    None
}

/// Splits a single TLS handshake record payload into multiple TLS records with the given version.
pub fn split_tls_record(version: [u8; 2], payload: &[u8], split_points: &[usize]) -> Vec<Vec<u8>> {
    let mut pts: Vec<usize> = split_points
        .iter()
        .copied()
        .filter(|&p| p > 0 && p < payload.len())
        .collect();
    pts.sort_unstable();
    pts.dedup();

    let mut records = Vec::with_capacity(pts.len() + 1);
    let mut prev = 0;
    for p in pts {
        records.push(wrap_tls_record(version, &payload[prev..p]));
        prev = p;
    }
    records.push(wrap_tls_record(version, &payload[prev..]));
    records
}

fn wrap_tls_record(version: [u8; 2], chunk: &[u8]) -> Vec<u8> {
    let len = chunk.len() as u16;
    let mut out = Vec::with_capacity(5 + chunk.len());
    out.push(0x16);
    out.push(version[0]);
    out.push(version[1]);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(chunk);
    out
}

async fn write_fragments(
    upstream: &mut TcpStream,
    fragments: &[Vec<u8>],
    tail: &[u8],
    delay_ms: u64,
) -> Result<()> {
    for (idx, frag) in fragments.iter().enumerate() {
        upstream.write_all(frag).await?;
        upstream.flush().await?;
        if idx + 1 < fragments.len() && delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }
    if !tail.is_empty() {
        upstream.write_all(tail).await?;
        upstream.flush().await?;
    }
    Ok(())
}

async fn write_tcp_split(upstream: &mut TcpStream, data: &[u8], split_at: usize, delay_ms: u64) -> Result<()> {
    let idx = split_at.clamp(1, data.len().saturating_sub(1).max(1));
    if idx >= data.len() {
        upstream.write_all(data).await?;
        upstream.flush().await?;
        return Ok(());
    }
    upstream.write_all(&data[..idx]).await?;
    upstream.flush().await?;
    if delay_ms > 0 {
        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
    }
    upstream.write_all(&data[idx..]).await?;
    upstream.flush().await?;
    Ok(())
}

fn should_use_eu_relay(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    const SUFFIXES: &[&str] = &[
        "spotify.com",
        "scdn.co",
        "spotifycdn.com",
        "spoti.fi",
        "spotify-everywhere.com",
    ];
    SUFFIXES
        .iter()
        .any(|s| h == *s || h.ends_with(&format!(".{s}")))
}

async fn connect_eu_ws_relay(
    host: &str,
    port: u16,
) -> Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>> {
    let url = format!(
        "wss://eu.volnamusic.online/relay/tcp?host={}&port={}",
        host.trim().to_ascii_lowercase(),
        port
    );
    let mut req = url.into_client_request()?;
    req.headers_mut()
        .insert("X-Volna-App", "desktop".parse().unwrap());
    let (ws, _) = tokio::time::timeout(
        Duration::from_secs(10),
        tokio_tungstenite::connect_async(req),
    )
    .await
    .map_err(|_| anyhow!("EU WS relay connect timeout"))??;
    Ok(ws)
}

async fn pump_tcp_ws(
    client: TcpStream,
    ws: tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>,
) -> Result<()> {
    let _ = client.set_nodelay(true);
    let (mut c_read, mut c_write) = tokio::io::split(client);
    let (mut ws_write, mut ws_read) = ws.split();

    let c2w = async {
        let mut buf = vec![0u8; 32 * 1024];
        loop {
            let n = c_read.read(&mut buf).await?;
            if n == 0 {
                let _ = ws_write.send(Message::Close(None)).await;
                break;
            }
            ws_write.send(Message::Binary(buf[..n].to_vec())).await?;
        }
        Ok::<(), anyhow::Error>(())
    };

    let w2c = async {
        while let Some(msg) = ws_read.next().await {
            match msg? {
                Message::Binary(data) => {
                    c_write.write_all(&data).await?;
                }
                Message::Text(txt) => {
                    c_write.write_all(txt.as_bytes()).await?;
                }
                Message::Close(_) => break,
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
            }
        }
        let _ = c_write.shutdown().await;
        Ok::<(), anyhow::Error>(())
    };

    let _ = tokio::select! {
        r = c2w => r,
        r = w2c => r,
    };
    Ok(())
}

async fn relay_with_dpi(mut client: TcpStream, mut upstream: TcpStream, cfg: DpiConfig) -> Result<()> {
    let mut first_buf = vec![0u8; 16384];
    let n = match tokio::time::timeout(Duration::from_secs(10), client.read(&mut first_buf)).await {
        Ok(Ok(0)) => return Ok(()),
        Ok(Ok(n)) => n,
        Ok(Err(e)) => return Err(e.into()),
        Err(_) => return Ok(()),
    };
    let pkt = &first_buf[..n];

    if n >= 10 && pkt[0] == 0x16 && pkt[1] == 0x03 {
        let version = [pkt[1], pkt[2]];
        let rec_len = ((pkt[3] as usize) << 8) | (pkt[4] as usize);
        let full_record_in_buf = 5 + rec_len <= n && rec_len >= 4;

        match cfg.strategy {
            DpiStrategy::TlsRecSni if full_record_in_buf => {
                let payload = &pkt[5..5 + rec_len];
                let tail = &pkt[5 + rec_len..n];
                let split_pt = find_sni_range(payload)
                    .map(|(s, e)| if e - s > 1 { s + (e - s) / 2 } else { s + 1 })
                    .unwrap_or(rec_len / 2);
                let frags = split_tls_record(version, payload, &[split_pt]);
                write_fragments(&mut upstream, &frags, tail, 8).await?;
            }
            DpiStrategy::TlsRec1Byte if full_record_in_buf => {
                let payload = &pkt[5..5 + rec_len];
                let tail = &pkt[5 + rec_len..n];
                let frags = split_tls_record(version, payload, &[1]);
                write_fragments(&mut upstream, &frags, tail, 8).await?;
            }
            DpiStrategy::TlsRecMulti if full_record_in_buf => {
                let payload = &pkt[5..5 + rec_len];
                let tail = &pkt[5 + rec_len..n];
                let sni_mid = find_sni_range(payload)
                    .map(|(s, e)| if e - s > 1 { s + (e - s) / 2 } else { s + 1 })
                    .unwrap_or(rec_len / 2);
                let frags = split_tls_record(version, payload, &[1, sni_mid]);
                write_fragments(&mut upstream, &frags, tail, 8).await?;
            }
            DpiStrategy::TlsRecSniBytes if full_record_in_buf => {
                let payload = &pkt[5..5 + rec_len];
                let tail = &pkt[5 + rec_len..n];
                let mut pts = Vec::new();
                if let Some((s, e)) = find_sni_range(payload) {
                    let mut p = s + 2;
                    while p < e {
                        pts.push(p);
                        p += 2;
                    }
                }
                if pts.is_empty() {
                    pts.push(1);
                    pts.push(rec_len / 2);
                }
                let frags = split_tls_record(version, payload, &pts);
                write_fragments(&mut upstream, &frags, tail, 8).await?;
            }
            DpiStrategy::HybridTlsTcp if full_record_in_buf => {
                let payload = &pkt[5..5 + rec_len];
                let tail = &pkt[5 + rec_len..n];
                let sni_mid = find_sni_range(payload)
                    .map(|(s, e)| if e - s > 1 { s + (e - s) / 2 } else { s + 1 })
                    .unwrap_or(rec_len / 2);
                let frags = split_tls_record(version, payload, &[1, sni_mid]);
                for (idx, frag) in frags.iter().enumerate() {
                    if idx == 0 && frag.len() > 2 {
                        write_tcp_split(&mut upstream, frag, 1, 12).await?;
                    } else {
                        upstream.write_all(frag).await?;
                        upstream.flush().await?;
                    }
                    if idx + 1 < frags.len() {
                        tokio::time::sleep(Duration::from_millis(12)).await;
                    }
                }
                if !tail.is_empty() {
                    upstream.write_all(tail).await?;
                    upstream.flush().await?;
                }
            }
            DpiStrategy::TlsRecSni | DpiStrategy::TlsRecSniBytes | DpiStrategy::HybridTlsTcp | DpiStrategy::TcpSniSplit => {
                let payload = &pkt[5..];
                let split_at = find_sni_range(payload)
                    .map(|(s, e)| 5 + if e - s > 1 { s + (e - s) / 2 } else { s + 1 })
                    .unwrap_or(n / 2);
                write_tcp_split(&mut upstream, pkt, split_at, 5).await?;
            }
            DpiStrategy::TlsRec1Byte | DpiStrategy::TlsRecMulti | DpiStrategy::Tcp1ByteFirst => {
                write_tcp_split(&mut upstream, pkt, 1, 5).await?;
            }
            DpiStrategy::TcpChunks => {
                let chunk_limit = n.min(96);
                for ch in pkt[..chunk_limit].chunks(2) {
                    upstream.write_all(ch).await?;
                    upstream.flush().await?;
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
                if chunk_limit < n {
                    upstream.write_all(&pkt[chunk_limit..]).await?;
                    upstream.flush().await?;
                }
            }
        }
    } else {
        upstream.write_all(pkt).await?;
        upstream.flush().await?;
    }

    let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
    Ok(())
}

pub async fn probe_targets(proxy_url: &str) -> Vec<DpiTargetProbe> {
    probe_targets_with_timeout(proxy_url, 5).await
}

pub async fn probe_targets_with_timeout(proxy_url: &str, timeout_secs: u64) -> Vec<DpiTargetProbe> {
    let client_res = if proxy_url.trim().is_empty() {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .build()
            .map_err(|e| e.to_string())
    } else {
        match reqwest::Proxy::all(proxy_url) {
            Ok(p) => reqwest::Client::builder()
                .proxy(p)
                .timeout(Duration::from_secs(timeout_secs))
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
                .build()
                .map_err(|e| e.to_string()),
            Err(e) => Err(format!("Invalid proxy URL: {e}")),
        }
    };
    let client = match client_res {
        Ok(c) => c,
        Err(err) => {
            return vec![DpiTargetProbe {
                name: "Proxy".to_string(),
                host: proxy_url.to_string(),
                ok: false,
                status_code: None,
                latency_ms: 0,
                error: Some(err),
            }]
        }
    };

    let (p1, p2, p3, p4, p5) = tokio::join!(
        probe_one(&client, "SoundCloud", "https://soundcloud.com"),
        probe_one(&client, "SoundCloud API", "https://api-v2.soundcloud.com"),
        probe_one(&client, "SoundCloud CDN", "https://cf-media.sndcdn.com"),
        probe_one(&client, "Spotify API", "https://api.spotify.com"),
        probe_one(&client, "Deezer API", "https://api.deezer.com/chart/0/tracks?limit=1"),
    );

    vec![p1, p2, p3, p4, p5]
}

async fn probe_one(client: &reqwest::Client, name: &str, url: &str) -> DpiTargetProbe {
    let start = Instant::now();
    match client.get(url).send().await {
        Ok(resp) => DpiTargetProbe {
            name: name.to_string(),
            host: url.to_string(),
            ok: true,
            status_code: Some(resp.status().as_u16()),
            latency_ms: start.elapsed().as_millis() as u64,
            error: None,
        },
        Err(e) => DpiTargetProbe {
            name: name.to_string(),
            host: url.to_string(),
            ok: false,
            status_code: None,
            latency_ms: start.elapsed().as_millis() as u64,
            error: Some(e.to_string()),
        },
    }
}

pub async fn auto_select_strategy(proxy: &Arc<DpiProxy>) -> DpiAutoResult {
    let prev_cfg = proxy.config_snapshot();
    let proxy_url = proxy.proxy_url();

    let mut best_strategy = DpiStrategy::TlsRecSni;
    let mut best_score: (usize, usize, u64) = (0, 0, u64::MAX);
    let mut best_results = Vec::new();

    for &strat in DpiStrategy::all() {
        proxy.update_config(true, strat.as_str(), prev_cfg.use_doh);
        let results = probe_targets(&proxy_url).await;
        let ok_count = results.iter().filter(|r| r.ok).count();
        let sc_bonus = results
            .iter()
            .filter(|r| r.ok && (r.name.starts_with("SoundCloud") || r.name == "Deezer API"))
            .count();
        let total_latency: u64 = results
            .iter()
            .filter(|r| r.ok)
            .map(|r| r.latency_ms)
            .sum();

        let better = ok_count > best_score.0
            || (ok_count == best_score.0 && sc_bonus > best_score.1)
            || (ok_count == best_score.0 && sc_bonus == best_score.1 && total_latency < best_score.2);

        if better {
            best_score = (ok_count, sc_bonus, total_latency);
            best_strategy = strat;
            best_results = results;
        }
    }

    proxy.update_config(true, best_strategy.as_str(), prev_cfg.use_doh);

    DpiAutoResult {
        selected_strategy: best_strategy.as_str().to_string(),
        selected_label: best_strategy.label().to_string(),
        results: best_results,
    }
}

fn is_sc_pair_ok(results: &[DpiTargetProbe]) -> bool {
    let sc = results.iter().any(|r| r.name == "SoundCloud" && r.ok);
    let sc_api = results.iter().any(|r| r.name == "SoundCloud API" && r.ok);
    sc && sc_api
}

pub async fn quick_verify_and_select(proxy: &Arc<DpiProxy>) -> DpiAutoResult {
    let prev_cfg = proxy.config_snapshot();
    let proxy_url = proxy.proxy_url();

    proxy.update_config(true, prev_cfg.strategy.as_str(), prev_cfg.use_doh);
    let first_results = probe_targets_with_timeout(&proxy_url, 3).await;
    if is_sc_pair_ok(&first_results) {
        return DpiAutoResult {
            selected_strategy: prev_cfg.strategy.as_str().to_string(),
            selected_label: prev_cfg.strategy.label().to_string(),
            results: first_results,
        };
    }

    let mut best_strategy = prev_cfg.strategy;
    let mut best_results = first_results;
    let mut best_score: (usize, usize, u64) = (
        best_results.iter().filter(|r| r.ok).count(),
        best_results
            .iter()
            .filter(|r| r.ok && (r.name.starts_with("SoundCloud") || r.name == "Deezer API"))
            .count(),
        best_results.iter().filter(|r| r.ok).map(|r| r.latency_ms).sum(),
    );

    for &strat in DpiStrategy::all() {
        if strat == prev_cfg.strategy {
            continue;
        }
        proxy.update_config(true, strat.as_str(), prev_cfg.use_doh);
        let results = probe_targets_with_timeout(&proxy_url, 3).await;
        if is_sc_pair_ok(&results) {
            return DpiAutoResult {
                selected_strategy: strat.as_str().to_string(),
                selected_label: strat.label().to_string(),
                results,
            };
        }

        let ok_count = results.iter().filter(|r| r.ok).count();
        let sc_bonus = results
            .iter()
            .filter(|r| r.ok && (r.name.starts_with("SoundCloud") || r.name == "Deezer API"))
            .count();
        let total_latency: u64 = results.iter().filter(|r| r.ok).map(|r| r.latency_ms).sum();

        let better = ok_count > best_score.0
            || (ok_count == best_score.0 && sc_bonus > best_score.1)
            || (ok_count == best_score.0 && sc_bonus == best_score.1 && total_latency < best_score.2);

        if better {
            best_score = (ok_count, sc_bonus, total_latency);
            best_strategy = strat;
            best_results = results;
        }
    }

    proxy.update_config(true, best_strategy.as_str(), prev_cfg.use_doh);
    DpiAutoResult {
        selected_strategy: best_strategy.as_str().to_string(),
        selected_label: best_strategy.label().to_string(),
        results: best_results,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_fake_client_hello(sni: &str) -> Vec<u8> {
        let host = sni.as_bytes();
        // SNI extension payload: list_len(2) + type(1) + name_len(2) + host
        let sni_list_len = (1 + 2 + host.len()) as u16;
        let sni_ext_len = 2 + sni_list_len as usize;

        let mut ext = Vec::new();
        ext.extend_from_slice(&0x0000u16.to_be_bytes()); // server_name
        ext.extend_from_slice(&(sni_ext_len as u16).to_be_bytes());
        ext.extend_from_slice(&sni_list_len.to_be_bytes());
        ext.push(0x00); // host_name
        ext.extend_from_slice(&(host.len() as u16).to_be_bytes());
        ext.extend_from_slice(host);

        let mut body = Vec::new();
        body.extend_from_slice(&[0x03, 0x03]); // TLS 1.2
        body.extend_from_slice(&[0x11; 32]); // Random
        body.push(0x00); // Session ID len
        body.extend_from_slice(&2u16.to_be_bytes()); // Cipher suites len
        body.extend_from_slice(&[0x13, 0x01]); // TLS_AES_128_GCM_SHA256
        body.push(0x01); // Compression methods len
        body.push(0x00); // null compression
        body.extend_from_slice(&(ext.len() as u16).to_be_bytes());
        body.extend_from_slice(&ext);

        let mut handshake = Vec::new();
        handshake.push(0x01); // ClientHello
        let b_len = body.len();
        handshake.push(((b_len >> 16) & 0xff) as u8);
        handshake.push(((b_len >> 8) & 0xff) as u8);
        handshake.push((b_len & 0xff) as u8);
        handshake.extend_from_slice(&body);
        handshake
    }

    #[test]
    fn test_find_sni_range() {
        let host = "api-v2.soundcloud.com";
        let hello = build_fake_client_hello(host);
        let range = find_sni_range(&hello).expect("SNI should be found");
        assert_eq!(&hello[range.0..range.1], host.as_bytes());
    }

    #[test]
    fn test_split_tls_record() {
        let hello = build_fake_client_hello("soundcloud.com");
        let (s, e) = find_sni_range(&hello).unwrap();
        let mid = s + (e - s) / 2;
        let records = split_tls_record([0x03, 0x01], &hello, &[1, mid]);
        assert_eq!(records.len(), 3);

        let mut reassembled = Vec::new();
        for rec in &records {
            assert_eq!(rec[0], 0x16);
            assert_eq!(rec[1], 0x03);
            assert_eq!(rec[2], 0x01);
            let len = u16::from_be_bytes([rec[3], rec[4]]) as usize;
            assert_eq!(rec.len(), 5 + len);
            reassembled.extend_from_slice(&rec[5..]);
        }
        assert_eq!(reassembled, hello);
    }

    #[test]
    fn test_split_tls_record_sni_bytes() {
        let hello = build_fake_client_hello("api-v2.soundcloud.com");
        let (s, e) = find_sni_range(&hello).unwrap();
        let mut pts = Vec::new();
        let mut p = s + 2;
        while p < e {
            pts.push(p);
            p += 2;
        }
        let records = split_tls_record([0x03, 0x01], &hello, &pts);
        assert!(records.len() > 5);
        let mut reassembled = Vec::new();
        for rec in &records {
            let len = u16::from_be_bytes([rec[3], rec[4]]) as usize;
            assert_eq!(rec.len(), 5 + len);
            reassembled.extend_from_slice(&rec[5..]);
        }
        assert_eq!(reassembled, hello);
    }
}
