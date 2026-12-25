//! Bevy Remote Protocol for this machine only, and only with a password. Dev builds only.
//!
//! Bevy's own server answers anyone who can reach the port, and any web page open on this machine can.
//! Here every request needs the random token in [`token_file`], which a web page can't read.

use bevy::{
    prelude::*,
    remote::{BrpMessage, BrpRequest, BrpSender},
};
use serde_json::{Value, json};
use std::{
    hash::{BuildHasher, Hasher, RandomState},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::Mutex,
    time::Duration,
};

/// For `view`. The studio has its own, so both can be open.
pub const VIEW_PORT: u16 = 15712;
pub const STUDIO_PORT: u16 = 15713;

/// Where the program writes the token for its port. Relative to the folder it was started in.
pub fn token_file(port: u16) -> PathBuf {
    PathBuf::from(format!("out/remote-{port}.token"))
}

/// Answers requests on 127.0.0.1. Add it after Bevy's `RemotePlugin`.
pub struct RemoteServer {
    listener: Mutex<Option<TcpListener>>,
    token: String,
}

impl RemoteServer {
    /// Fails if another program already uses the port, instead of leaving agents talking to that one.
    pub fn open(port: u16) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .map_err(|e| format!("port {port} can't be used: {e}. Is another studio or view open?"))?;
        // Each of these is seeded by the operating system.
        let token: String = (0..4).map(|_| format!("{:016x}", RandomState::new().build_hasher().finish())).collect();
        let file = token_file(port);
        write_private(&file, &token).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(Self { listener: Mutex::new(Some(listener)), token })
    }
}

fn write_private(file: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let _ = std::fs::remove_file(file);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)?.write_all(text.as_bytes())
}

impl Plugin for RemoteServer {
    fn build(&self, app: &mut App) {
        let listener = self.listener.lock().unwrap().take().expect("this plugin is only added once");
        let start = Mutex::new(Some((listener, self.token.clone())));
        // `RemotePlugin` makes the other end of the line in `PreStartup`.
        app.add_systems(Startup, move |line: Res<BrpSender>| {
            let Some((listener, token)) = start.lock().unwrap().take() else { return };
            let line = line.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let (line, token) = (line.clone(), token.clone());
                    std::thread::spawn(move || {
                        let _ = answer(stream, &token, &|request| pass_on(&line, request));
                    });
                }
            });
        });
    }
}

fn pass_on(line: &async_channel::Sender<BrpMessage>, request: BrpRequest) -> Value {
    let (sender, receiver) = async_channel::bounded(1);
    let message = BrpMessage { method: request.method, params: request.params, sender };
    let result = line.send_blocking(message).ok().and_then(|()| receiver.recv_blocking().ok());
    match result {
        Some(Ok(result)) => json!({"jsonrpc": "2.0", "id": request.id, "result": result}),
        Some(Err(error)) => json!({"jsonrpc": "2.0", "id": request.id, "error": error}),
        None => problem("the program is closing"),
    }
}

fn problem(message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32600, "message": message}})
}

/// Orders are short. Anything bigger is a mistake or an attack.
const LONGEST: u64 = 1 << 20;

fn answer(stream: TcpStream, token: &str, pass_on: &dyn Fn(BrpRequest) -> Value) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut input = BufReader::new(stream.try_clone()?.take(LONGEST));
    let (mut length, mut allowed, mut line) = (0, false, String::new());
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let text = line.trim_end();
        if text.is_empty() {
            break;
        }
        if let Some((name, value)) = text.split_once(':') {
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().unwrap_or(0),
                "authorization" => allowed = value.trim() == format!("Bearer {token}"),
                _ => {}
            }
        }
    }
    let (status, body) = if !allowed {
        ("401 Unauthorized", problem("the token is missing or wrong"))
    } else if length > LONGEST {
        ("413 Content Too Large", problem("the request is too long"))
    } else {
        let mut body = vec![0; length as usize];
        input.read_exact(&mut body)?;
        match serde_json::from_slice(&body) {
            Ok(request) => ("200 OK", pass_on(request)),
            Err(error) => ("400 Bad Request", problem(&error.to_string())),
        }
    };
    let body = body.to_string();
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}", body.len());
    write!(&stream, "{head}\r\nConnection: close\r\n\r\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sends one request to a server whose token is `secret`, and returns everything it answers.
    fn ask(header: &str, body: &str) -> String {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            answer(listener.accept().unwrap().0, "secret", &|request| json!({"asked": request.method})).unwrap();
        });
        let mut stream = TcpStream::connect(address).unwrap();
        write!(stream, "POST / HTTP/1.1\r\n{header}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut answer = String::new();
        // The server may hang up on a body it doesn't want to read.
        let _ = stream.read_to_string(&mut answer);
        server.join().unwrap();
        answer
    }

    #[test]
    fn only_the_right_token_gets_through() {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"hello"}"#;
        assert!(ask("Authorization: Bearer secret\r\n", body).contains(r#"{"asked":"hello"}"#));
        // What a web page can send without asking the browser for permission first.
        for header in ["", "Content-Type: text/plain\r\n", "Authorization: Bearer guess\r\n"] {
            let answer = ask(header, body);
            assert!(answer.starts_with("HTTP/1.1 401") && !answer.contains("hello"), "{answer}");
        }
    }
}
