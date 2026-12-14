//! The greetd-ipc(7) protocol. Nothing here may print a request: they carry passwords.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;

use gtk::glib;
use serde_json::{Value, json};

/// greetd itself can't pass on a PAM message longer than 10 KiB.
const MAX_REPLY: usize = 64 * 1024;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, PartialEq)]
pub enum Reply {
    Success,
    /// PAM wants an answer.
    Question {
        text: String,
        secret: bool,
    },
    /// PAM only wants this shown.
    Notice(String),
    Failure {
        auth: bool,
        text: String,
    },
}

/// Waits for greetd in every call, so never use it on the thread that draws.
#[derive(Clone)]
pub struct Client(Arc<UnixStream>);

impl Client {
    pub fn connect(path: &str) -> Result<Self, Error> {
        Ok(Self(Arc::new(UnixStream::connect(path)?)))
    }

    pub fn create_session(&self, username: &str) -> Result<Reply, Error> {
        self.request(json!({"type": "create_session", "username": username}))
    }

    pub fn answer(&self, response: Option<&str>) -> Result<Reply, Error> {
        self.request(json!({"type": "post_auth_message_response", "response": response}))
    }

    pub fn start_session(&self, cmd: &[String], env: &[String]) -> Result<Reply, Error> {
        self.request(json!({"type": "start_session", "cmd": quote(cmd), "env": env}))
    }

    pub fn cancel_session(&self) -> Result<Reply, Error> {
        self.request(json!({"type": "cancel_session"}))
    }

    fn request(&self, request: Value) -> Result<Reply, Error> {
        let body = request.to_string();
        let mut message = u32::try_from(body.len())?.to_ne_bytes().to_vec();
        message.extend_from_slice(body.as_bytes());
        let mut stream = &*self.0;
        stream.write_all(&message)?;

        let mut length = [0; 4];
        stream.read_exact(&mut length)?;
        let length = u32::from_ne_bytes(length) as usize;
        if length > MAX_REPLY {
            return Err(format!("greetd announced a reply of {length} bytes").into());
        }
        let mut reply = vec![0; length];
        stream.read_exact(&mut reply)?;
        parse(&reply)
    }
}

/// greetd joins the command with spaces and gives it to `sh -c`, so every argument has to be quoted.
fn quote(cmd: &[String]) -> Vec<String> {
    cmd.iter()
        .map(|arg| glib::shell_quote(arg).to_string_lossy().into_owned())
        .collect()
}

fn parse(data: &[u8]) -> Result<Reply, Error> {
    let reply: Value = serde_json::from_slice(data)?;
    let text = |key: &str| reply[key].as_str().unwrap_or_default().to_owned();
    match reply["type"].as_str() {
        Some("success") => Ok(Reply::Success),
        Some("error") => Ok(Reply::Failure {
            auth: reply["error_type"] == "auth_error",
            text: text("description"),
        }),
        Some("auth_message") => match reply["auth_message_type"].as_str() {
            Some("visible") => Ok(Reply::Question {
                text: text("auth_message"),
                secret: false,
            }),
            Some("secret") => Ok(Reply::Question {
                text: text("auth_message"),
                secret: true,
            }),
            Some("info" | "error") => Ok(Reply::Notice(text("auth_message"))),
            _ => Err("greetd sent an unknown kind of message".into()),
        },
        _ => Err("greetd sent an unknown reply".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::thread::{self, JoinHandle};

    fn receive(stream: &mut UnixStream) -> Value {
        let mut length = [0; 4];
        stream.read_exact(&mut length).unwrap();
        let mut body = vec![0; u32::from_ne_bytes(length) as usize];
        stream.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    fn message(reply: Value) -> Vec<u8> {
        let body = reply.to_string();
        let mut message = (body.len() as u32).to_ne_bytes().to_vec();
        message.extend(body.bytes());
        message
    }

    /// Runs `client` against a fake greetd that sends one raw reply per request, one byte at a
    /// time, then hangs up. Returns the requests it got.
    fn with_greetd(name: &str, replies: Vec<Vec<u8>>, client: impl FnOnce(Client)) -> Vec<Value> {
        let path = std::env::temp_dir().join(format!("greetd-{}-{name}", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let server: JoinHandle<Vec<Value>> = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut requests = Vec::new();
            for reply in replies {
                requests.push(receive(&mut stream));
                for byte in reply {
                    stream.write_all(&[byte]).unwrap();
                    thread::yield_now();
                }
            }
            requests
        });
        client(Client::connect(path.to_str().unwrap()).unwrap());
        std::fs::remove_file(&path).unwrap();
        server.join().unwrap()
    }

    fn ask(kind: &str, text: &str) -> Vec<u8> {
        message(json!({"type": "auth_message", "auth_message_type": kind, "auth_message": text}))
    }

    fn question(text: &str, secret: bool) -> Reply {
        Reply::Question {
            text: text.into(),
            secret,
        }
    }

    #[test]
    fn several_questions_then_start() {
        let success = || message(json!({"type": "success"}));
        let replies = vec![
            ask("secret", "Password:"),
            ask("info", "Your password has expired — change it."),
            ask("secret", "New password:"),
            ask("visible", "7 + 2:"),
            success(),
            success(),
        ];
        let requests = with_greetd("questions", replies, |c| {
            assert_eq!(
                c.create_session("ana").unwrap(),
                question("Password:", true)
            );
            assert_eq!(
                c.answer(Some("old")).unwrap(),
                Reply::Notice("Your password has expired — change it.".into())
            );
            assert_eq!(c.answer(None).unwrap(), question("New password:", true));
            assert_eq!(c.answer(Some("new")).unwrap(), question("7 + 2:", false));
            assert_eq!(c.answer(Some("9")).unwrap(), Reply::Success);
            let cmd = ["run me".to_owned(), "$(id)".to_owned()];
            let env = ["XDG_SESSION_TYPE=wayland".to_owned()];
            assert_eq!(c.start_session(&cmd, &env).unwrap(), Reply::Success);
        });
        assert_eq!(
            requests[0],
            json!({"type": "create_session", "username": "ana"})
        );
        assert_eq!(requests[2]["response"], Value::Null);
        assert_eq!(requests[4]["response"], "9");
        assert_eq!(requests[5]["cmd"], json!(["'run me'", "'$(id)'"]));
        assert_eq!(requests[5]["env"], json!(["XDG_SESSION_TYPE=wayland"]));
    }

    #[test]
    fn auth_error_then_another_try() {
        let error = |kind: &str| {
            message(json!({"type": "error", "error_type": kind, "description": "AUTH_ERR"}))
        };
        let replies = vec![
            error("auth_error"),
            message(json!({"type": "success"})),
            error("error"),
        ];
        with_greetd("errors", replies, |c| {
            let failure = |auth| Reply::Failure {
                auth,
                text: "AUTH_ERR".into(),
            };
            assert_eq!(c.answer(Some("wrong")).unwrap(), failure(true));
            assert_eq!(c.cancel_session().unwrap(), Reply::Success);
            assert_eq!(c.create_session("ana").unwrap(), failure(false));
        });
    }

    #[test]
    fn bad_replies_are_errors() {
        for (name, reply) in [
            ("closed", vec![]),
            (
                "cut-short",
                message(json!({"type": "success"}))[..9].to_vec(),
            ),
            ("huge", u32::MAX.to_ne_bytes().to_vec()),
            ("not-json", [&3u32.to_ne_bytes()[..], b"\xff{]"].concat()),
            ("unknown", message(json!({"type": "surprise"}))),
            ("not-an-object", message(json!([1, 2]))),
        ] {
            with_greetd(name, vec![reply], |c| {
                assert!(c.cancel_session().is_err(), "{name}");
            });
        }
    }
}
