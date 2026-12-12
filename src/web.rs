use crate::{
    art::{Frame, Theme},
    atmosphere::{self, Preset},
    board::{self, View},
    discovery::Discovery,
    rooms::parse_theme,
};
use std::{
    error::Error,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    time::Duration,
};

pub fn serve(dir: &Path, port: u16, demo: Option<u16>) -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let port = listener.local_addr()?.port();
    println!("Agent Atrium is at http://127.0.0.1:{port}");
    let mut frame = Frame::new();
    let mut discovered = Discovery::local();
    for stream in listener.incoming() {
        let mut stream = stream?;
        let deadline = Some(Duration::from_millis(500));
        stream.set_read_timeout(deadline)?;
        stream.set_write_timeout(deadline)?;
        if let Err(error) = request(&mut stream, port, dir, demo, &mut frame, &mut discovered) {
            if !matches!(
                error.kind(),
                io::ErrorKind::TimedOut
                    | io::ErrorKind::WouldBlock
                    | io::ErrorKind::BrokenPipe
                    | io::ErrorKind::ConnectionReset
            ) {
                eprintln!("Agent Atrium web request: {error}");
            }
        }
    }
    Ok(())
}

fn request(
    stream: &mut TcpStream,
    port: u16,
    dir: &Path,
    demo: Option<u16>,
    frame: &mut Frame,
    discovered: &mut Discovery,
) -> io::Result<()> {
    let mut reader = BufReader::new((&mut *stream).take(8192));
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(());
    }
    let mut parts = line.split_whitespace();
    let is_get = parts.next() == Some("GET");
    let uri = parts.next().unwrap_or_default().to_string();
    let allowed_hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let mut local_host = false;
    let mut cross_site = false;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        if line.trim_end().is_empty() {
            break;
        }
        if let Some((key, value)) = line.trim_end().split_once(':') {
            if key.eq_ignore_ascii_case("Host") {
                local_host = allowed_hosts.iter().any(|host| host == value.trim());
            }
            if key.eq_ignore_ascii_case("Sec-Fetch-Site") && value.trim() == "cross-site" {
                cross_site = true;
            }
        }
    }
    drop(reader);
    if !local_host || cross_site {
        return reply(
            stream,
            "403 Forbidden",
            "text/plain",
            b"Local requests only",
        );
    }
    if !is_get {
        return reply(stream, "405 Method Not Allowed", "text/plain", b"Use GET");
    }
    let (path, query) = uri.split_once('?').unwrap_or((&uri, ""));
    match path {
        "/" => reply(
            stream,
            "200 OK",
            "text/html; charset=utf-8",
            include_bytes!("web.html"),
        ),
        "/themes.json" => {
            use clap::ValueEnum;
            let catalog: Vec<_> = Theme::ALL
                .into_iter()
                .map(|room| {
                    serde_json::json!({
                        "id": room.to_possible_value().map(|value| value.get_name().to_owned()),
                        "name": room.label(),
                        "sound": room.sound(),
                    })
                })
                .collect();
            let json = serde_json::to_vec(&catalog).map_err(io::Error::other)?;
            reply(stream, "200 OK", "application/json", &json)
        }
        "/sounds.json" => {
            let catalog: Vec<_> = Preset::ALL
                .into_iter()
                .map(|sound| serde_json::json!({"id": sound.id(), "name": sound.label()}))
                .collect();
            let json = serde_json::to_vec(&catalog).map_err(io::Error::other)?;
            reply(stream, "200 OK", "application/json", &json)
        }
        "/ambience.wav" => {
            let id = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("sound="));
            let track = match id.map_or(Some(Preset::Room), Preset::from_id) {
                Some(Preset::Room) => parse_theme(query).map(|theme| Preset::Room.resolve(theme)),
                other => other,
            };
            match track {
                Some(track) => reply(
                    stream,
                    "200 OK",
                    "audio/wav",
                    &atmosphere::wave(track, 0.75),
                ),
                None => reply(stream, "404 Not Found", "text/plain", b"Sound not found"),
            }
        }
        "/agents.json" | "/room.png" => {
            let agents = match board::source(dir, demo, discovered) {
                Ok(agents) => agents,
                Err(_) => {
                    return reply(
                        stream,
                        "503 Service Unavailable",
                        "text/plain",
                        b"State directory unavailable",
                    )
                }
            };
            if path == "/agents.json" {
                let json = serde_json::to_vec(&agents).map_err(io::Error::other)?;
                return reply(stream, "200 OK", "application/json", &json);
            }
            let theme = parse_theme(query).unwrap_or(Theme::Dojo);
            let mut png = Vec::new();
            View::new(theme, true).draw(frame, &agents, demo.is_some(), None);
            frame.png(&mut png).map_err(io::Error::other)?;
            reply(stream, "200 OK", "image/png", &png)
        }
        _ => reply(stream, "404 Not Found", "text/plain", b"Not found"),
    }
}

fn reply(stream: &mut TcpStream, status: &str, kind: &str, data: &[u8]) -> io::Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: default-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'\r\n\r\n", data.len())?;
    stream.write_all(data)
}
