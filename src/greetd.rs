//! The greetd-ipc(7) protocol. Nothing here may print a request: they carry passwords.

use std::error::Error;

use gtk::prelude::*;
use gtk::{gio, glib};
use serde_json::{Value, json};

/// greetd itself can't pass on a PAM message longer than 10 KiB.
const MAX_REPLY: usize = 64 * 1024;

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

#[derive(Clone)]
pub struct Client(gio::SocketConnection);

impl Client {
    pub async fn connect(path: &str) -> Result<Self, glib::Error> {
        let address = gio::UnixSocketAddress::new(std::path::Path::new(path));
        let connection = gio::SocketClient::new().connect_future(&address).await?;
        Ok(Self(connection))
    }

    pub async fn create_session(&self, username: &str) -> Result<Reply, Box<dyn Error>> {
        self.request(json!({"type": "create_session", "username": username}))
            .await
    }

    pub async fn answer(&self, response: Option<&str>) -> Result<Reply, Box<dyn Error>> {
        self.request(json!({"type": "post_auth_message_response", "response": response}))
            .await
    }

    pub async fn start_session(
        &self,
        cmd: &[String],
        env: &[String],
    ) -> Result<Reply, Box<dyn Error>> {
        self.request(json!({"type": "start_session", "cmd": quote(cmd), "env": env}))
            .await
    }

    pub async fn cancel_session(&self) -> Result<Reply, Box<dyn Error>> {
        self.request(json!({"type": "cancel_session"})).await
    }

    async fn request(&self, request: Value) -> Result<Reply, Box<dyn Error>> {
        let body = request.to_string();
        let mut message = u32::try_from(body.len())?.to_ne_bytes().to_vec();
        message.extend_from_slice(body.as_bytes());
        let (_, _, error) = self
            .0
            .output_stream()
            .write_all_future(message, glib::Priority::DEFAULT)
            .await
            .map_err(|(_, e)| e)?;
        if let Some(error) = error {
            return Err(error.into());
        }

        let length = self.read(4).await?;
        let length = u32::from_ne_bytes(length.as_slice().try_into()?) as usize;
        if length > MAX_REPLY {
            return Err(format!("greetd announced a reply of {length} bytes").into());
        }
        parse(&self.read(length).await?)
    }

    /// Reads exactly `length` bytes, however many pieces they arrive in.
    async fn read(&self, length: usize) -> Result<Vec<u8>, Box<dyn Error>> {
        let (data, count, error) = self
            .0
            .input_stream()
            .read_all_future(vec![0; length], glib::Priority::DEFAULT)
            .await
            .map_err(|(_, e)| e)?;
        match error {
            Some(error) => Err(error.into()),
            None if count < length => Err("greetd closed the connection".into()),
            None => Ok(data),
        }
    }
}

/// greetd joins the command with spaces and gives it to `sh -c`, so every argument has to be quoted.
fn quote(cmd: &[String]) -> Vec<String> {
    cmd.iter()
        .map(|arg| glib::shell_quote(arg).to_string_lossy().into_owned())
        .collect()
}

fn parse(data: &[u8]) -> Result<Reply, Box<dyn Error>> {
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
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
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
    fn with_greetd<F: Future<Output = ()>>(
        name: &str,
        replies: Vec<Vec<u8>>,
        client: impl FnOnce(String) -> F,
    ) -> Vec<Value> {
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
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| context.block_on(client(path.to_str().unwrap().to_owned())))
            .unwrap();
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
        let requests = with_greetd("questions", replies, |path| async move {
            let c = Client::connect(&path).await.unwrap();
            assert_eq!(
                c.create_session("ana").await.unwrap(),
                question("Password:", true)
            );
            assert_eq!(
                c.answer(Some("old")).await.unwrap(),
                Reply::Notice("Your password has expired — change it.".into())
            );
            assert_eq!(
                c.answer(None).await.unwrap(),
                question("New password:", true)
            );
            assert_eq!(
                c.answer(Some("new")).await.unwrap(),
                question("7 + 2:", false)
            );
            assert_eq!(c.answer(Some("9")).await.unwrap(), Reply::Success);
            let cmd = ["run me".to_owned(), "$(id)".to_owned()];
            let env = ["XDG_SESSION_TYPE=wayland".to_owned()];
            assert_eq!(c.start_session(&cmd, &env).await.unwrap(), Reply::Success);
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
        with_greetd("errors", replies, |path| async move {
            let c = Client::connect(&path).await.unwrap();
            let failure = |auth| Reply::Failure {
                auth,
                text: "AUTH_ERR".into(),
            };
            assert_eq!(c.answer(Some("wrong")).await.unwrap(), failure(true));
            assert_eq!(c.cancel_session().await.unwrap(), Reply::Success);
            assert_eq!(c.create_session("ana").await.unwrap(), failure(false));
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
            with_greetd(name, vec![reply], |path| async move {
                let c = Client::connect(&path).await.unwrap();
                assert!(c.cancel_session().await.is_err(), "{name}");
            });
        }
    }
}
