use super::*;

use desk_render::icons::Weather;

#[test]
fn links_are_https_with_a_path() {
    let l = Link::parse("https://api.open-meteo.com/v1/forecast?latitude=1").unwrap();
    assert_eq!((l.host.as_str(), l.path.as_str()), ("api.open-meteo.com", "/v1/forecast?latitude=1"));
    let l = Link::parse("webcal://P01-Caldav.iCloud.com/published/2/abc").unwrap();
    assert_eq!((l.host.as_str(), l.path.as_str()), ("p01-caldav.icloud.com", "/published/2/abc"));
    assert_eq!(Link::parse("HTTP://example.com").unwrap().path, "/");
    assert_eq!(Link::parse("https://example.com?x=1").unwrap().path, "/?x=1");
    assert_eq!(Link::parse("ftp://example.com/a"), None);
    assert_eq!(Link::parse("https://user@example.com/"), None);
    assert_eq!(Link::parse("https://example.com:8443/"), None);
}

#[test]
fn the_request_asks_for_a_plain_closed_answer() {
    let r = request(&Link::parse("https://a.example/x?y").unwrap());
    let text = core::str::from_utf8(&r).unwrap();
    assert!(text.starts_with("GET /x?y HTTP/1.1\r\nHost: a.example\r\n"));
    assert!(text.contains("Connection: close\r\n"));
    assert!(text.ends_with("\r\n\r\n"));
}

#[test]
fn answers_with_a_length() {
    let raw = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 5\r\n\r\nhello";
    assert_eq!(parse(&raw[..raw.len() - 2], false), Parsed::Incomplete);
    assert_eq!(parse(raw, false), Parsed::Done(Response { status: 200, location: None, body: b"hello".to_vec() }));
    assert_eq!(parse(&raw[..raw.len() - 2], true), Parsed::Bad("cut off"));
}

#[test]
fn chunked_answers() {
    let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n6;x=y\r\npedia \r\n0\r\n\r\n";
    assert_eq!(parse(&raw[..raw.len() - 5], false), Parsed::Incomplete);
    match parse(raw, false) {
        Parsed::Done(r) => assert_eq!(r.body, b"Wikipedia ".to_vec()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_huge_chunk_size_is_refused_instead_of_crashing() {
    let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nab";
    assert_eq!(parse(raw, false), Parsed::Bad("too big"));
    let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n500000\r\nab";
    assert_eq!(parse(raw, false), Parsed::Bad("too big"));
}

#[test]
fn an_answer_is_parsed_once_it_may_be_whole() {
    let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n0\r\n\r\n";
    assert!(!may_be_whole(&chunked[..20]));
    assert!(!may_be_whole(&chunked[..chunked.len() - 1]));
    assert!(may_be_whole(chunked));
    assert!(may_be_whole(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n"));
    let sized = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";
    assert!(!may_be_whole(&sized[..sized.len() - 1]));
    assert!(may_be_whole(sized));
    assert!(may_be_whole(b"HTTP/1.1 302 Found\r\nLocation: /x\r\n\r\n"));
    // Without a length only the server closing ends it.
    assert!(!may_be_whole(b"HTTP/1.1 200 OK\r\n\r\nhello"));
    assert!(may_be_whole(b"nonsense\r\n\r\n"));
}

#[test]
fn redirects_and_closed_answers() {
    let raw = b"HTTP/1.1 302 Found\r\nLocation: https://b.example/c\r\n\r\n";
    match parse(raw, false) {
        Parsed::Done(r) => assert_eq!((r.status, r.location.as_deref()), (302, Some("https://b.example/c"))),
        other => panic!("{other:?}"),
    }
    let raw = b"HTTP/1.0 200 OK\r\n\r\nall of it";
    assert_eq!(parse(raw, false), Parsed::Incomplete);
    assert_eq!(parse(raw, true), Parsed::Done(Response { status: 200, location: None, body: b"all of it".to_vec() }));
    assert_eq!(parse(b"garbage\r\n\r\n", true), Parsed::Bad("not HTTP/1.x"));
}

#[test]
fn reads_an_open_meteo_answer() {
    // The app's test answer (src-tauri/src/desk/weather.rs), plus the unit objects Open-Meteo sends.
    let body = br#"{"latitude":52.38,"current_units":{"temperature_2m":"degC","weather_code":"wmo code"},"current":{"time":"2026-12-06T14:45","temperature_2m":8.6,"weather_code":61},"daily_units":{"temperature_2m_max":"degC"},"daily":{"time":["2026-12-06"],"temperature_2m_max":[11.7],"temperature_2m_min":[5.5]}}"#;
    let w = weather::parse(body).unwrap();
    assert_eq!((w.kind, w.temp, w.high, w.low), (Weather::Rain, 9, 12, 6));
}

#[test]
fn frost_rounds_away_from_zero() {
    let body = br#"{"current":{"temperature_2m":-2.5,"weather_code":71},"daily":{"temperature_2m_max":[ -0.4 ],"temperature_2m_min":[-7.6]}}"#;
    let w = weather::parse(body).unwrap();
    assert_eq!((w.kind, w.temp, w.high, w.low), (Weather::Snow, -3, 0, -8));
}

#[test]
fn a_broken_answer_gives_nothing() {
    assert!(weather::parse(b"{\"error\":true,\"reason\":\"bad\"}").is_none());
    assert!(weather::parse(&[0xFF, 0xFE]).is_none());
}

#[test]
fn the_weather_link() {
    let u = weather::url(52.3759, 9.732);
    assert!(u.starts_with("https://api.open-meteo.com/v1/forecast?latitude=52.3759&longitude=9.7320&current="));
}

#[test]
fn a_gzipped_chunked_answer_arrives_unpacked() {
    const PACKED: &[u8] = &[0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x0a, 0x73, 0x72, 0x75, 0xf7, 0xf4, 0xb3, 0x0a, 0x73, 0x76, 0xf4, 0x71, 0xf5, 0x73, 0x71, 0x0c, 0xe2, 0xe5, 0x0a, 0x0e, 0xf5, 0xf5, 0x75, 0x0c, 0x8a, 0xb4, 0xf2, 0x4b, 0x2d, 0xcd, 0x4a, 0xcc, 0x28, 0xe2, 0xe5, 0x72, 0xf5, 0x73, 0x41, 0x96, 0x77, 0xa2, 0xb9, 0x06, 0x00, 0xbc, 0x4f, 0x79, 0x6c, 0x93, 0x00, 0x00, 0x00];
    let mut raw = b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    raw.extend_from_slice(alloc::format!("{:x}\r\n", PACKED.len()).as_bytes());
    raw.extend_from_slice(PACKED);
    raw.extend_from_slice(b"\r\n0\r\n\r\n");
    let Parsed::Done(r) = parse(&raw, false) else { panic!("not done") };
    assert_eq!(r.body, "BEGIN:VCALENDAR\r\nSUMMARY:Neujahr\r\nEND:VCALENDAR\r\nBEGIN:VCALENDAR\r\nSUMMARY:Neujahr\r\nEND:VCALENDAR\r\nBEGIN:VCALENDAR\r\nSUMMARY:Neujahr\r\nEND:VCALENDAR\r\n".as_bytes());
    assert!(matches!(parse(&raw[..raw.len() - 20], true), Parsed::Bad(_)));
    assert!(gunzip(&PACKED[..PACKED.len() - 1]).is_err());
    assert!(gunzip(b"BEGIN:VCALENDAR and more text").is_err());
}
