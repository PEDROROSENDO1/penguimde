//! Minimal greetd IPC client.
//!
//! greetd authenticates through PAM and starts the session only after this
//! greeter process exits. The protocol is a Unix stream socket named by
//! `$GREETD_SOCK`; every frame is a native-endian `u32` length followed by a
//! UTF-8 JSON payload (see `greetd-ipc(7)`).
//!
//! This module intentionally implements only what a single-user login screen
//! needs: create a session, answer the PAM prompts with the entered password,
//! and start the configured Wayland session. No shell command, password, or
//! PAM detail is ever logged.

use serde_json::{Value, json};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The largest frame accepted from greetd. PAM prompts and errors are tiny;
/// anything larger is a broken or hostile peer.
const MAX_FRAME: usize = 64 * 1024;
/// Enough for username + password + optional info/error prompts.
const MAX_AUTH_ROUNDS: usize = 16;
const IO_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone)]
pub struct LoginError {
    pub message: String,
    /// A wrong password: the greeter stays open and the user can retry.
    /// Fatal errors (socket missing, invalid session command, ...) are also
    /// shown, but are not caused by the credentials.
    pub auth_failed: bool,
}

impl LoginError {
    fn auth(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            auth_failed: true,
        }
    }

    fn fatal(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            auth_failed: false,
        }
    }
}

/// Authenticates `username` with `password` and asks greetd to start the
/// configured session. Returns after greetd accepted `start_session`; the
/// caller must exit so greetd can hand the VT to the user session.
pub fn login(username: String, password: String) -> Result<(), LoginError> {
    let socket = env::var_os("GREETD_SOCK")
        .filter(|path| !path.is_empty())
        .ok_or_else(|| {
            LoginError::fatal(
                "GREETD_SOCK não está definido. Inicie o greeter pelo greetd, não diretamente.",
            )
        })?;
    login_at(Path::new(&socket), username, password)
}

fn login_at(socket: &Path, username: String, password: String) -> Result<(), LoginError> {
    let mut stream = UnixStream::connect(socket).map_err(|err| {
        LoginError::fatal(format!(
            "Não foi possível conectar ao greetd em {}: {err}",
            socket.display()
        ))
    })?;
    // A broken greeter must never freeze the login screen forever.
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    send(
        &mut stream,
        &json!({ "type": "create_session", "username": username }),
    )?;
    finish_authentication(&mut stream, &password)?;

    let command = session_command();
    let environment = session_environment();
    send(
        &mut stream,
        &json!({
            "type": "start_session",
            "cmd": command,
            "env": environment,
        }),
    )?;

    match read(&mut stream)? {
        reply if reply["type"] == "success" => Ok(()),
        reply if reply["type"] == "error" => Err(error_from_reply(&reply)),
        _ => Err(LoginError::fatal(
            "Resposta inesperada do greetd ao iniciar a sessão.",
        )),
    }
}

/// Answers PAM prompts until greetd reports the credentials are accepted.
fn finish_authentication(stream: &mut UnixStream, password: &str) -> Result<(), LoginError> {
    for _ in 0..MAX_AUTH_ROUNDS {
        let reply = read(stream)?;
        match reply["type"].as_str().unwrap_or_default() {
            "success" => return Ok(()),
            "error" => return Err(error_from_reply(&reply)),
            "auth_message" => {
                let kind = reply["auth_message_type"].as_str().unwrap_or_default();
                let response = match kind {
                    // Both visible and secret prompts are answered from the
                    // password field. Standard password PAM uses `secret`;
                    // `visible` covers prompts such as a one-time code.
                    "secret" | "visible" => Some(password),
                    // `info` and `error` are notifications; acknowledge them
                    // without inventing an answer.
                    "info" | "error" => None,
                    other => {
                        return Err(LoginError::fatal(format!(
                            "O greetd pediu um tipo de autenticação desconhecido: {other:?}."
                        )));
                    }
                };

                let mut request = json!({ "type": "post_auth_message_response" });
                if let Some(response) = response {
                    request["response"] = Value::String(response.to_string());
                }
                send(stream, &request)?;
            }
            other => {
                return Err(LoginError::fatal(format!(
                    "Resposta inesperada do greetd durante a autenticação: {other:?}."
                )));
            }
        }
    }

    Err(LoginError::fatal(
        "O greetd pediu autenticação demais; a sessão foi cancelada.",
    ))
}

fn error_from_reply(reply: &Value) -> LoginError {
    let description = reply["description"].as_str().unwrap_or_default();
    let auth_failed = reply["error_type"].as_str() == Some("auth_error");
    if auth_failed {
        let detail = if description.is_empty() {
            "Senha ou usuário incorretos.".to_string()
        } else {
            format!("Falha na autenticação: {description}")
        };
        LoginError::auth(detail)
    } else {
        let detail = if description.is_empty() {
            "O greetd recusou a sessão sem detalhes.".to_string()
        } else {
            format!("Erro do greetd: {description}")
        };
        LoginError::fatal(detail)
    }
}

fn send(stream: &mut UnixStream, value: &Value) -> Result<(), LoginError> {
    let payload = serde_json::to_vec(value)
        .map_err(|err| LoginError::fatal(format!("Falha ao preparar a mensagem: {err}")))?;
    let length = u32::try_from(payload.len())
        .map_err(|_| LoginError::fatal("Mensagem grande demais para o greetd."))?;
    stream
        .write_all(&length.to_ne_bytes())
        .and_then(|()| stream.write_all(&payload))
        .and_then(|()| stream.flush())
        .map_err(|err| LoginError::fatal(format!("Falha ao falar com o greetd: {err}")))
}

fn read(stream: &mut UnixStream) -> Result<Value, LoginError> {
    let mut length = [0u8; 4];
    stream
        .read_exact(&mut length)
        .map_err(|err| LoginError::fatal(format!("O greetd não respondeu: {err}")))?;
    let length = u32::from_ne_bytes(length) as usize;
    if length == 0 || length > MAX_FRAME {
        return Err(LoginError::fatal(
            "O greetd enviou uma mensagem de tamanho inválido.",
        ));
    }

    let mut payload = vec![0u8; length];
    stream
        .read_exact(&mut payload)
        .map_err(|err| LoginError::fatal(format!("Resposta incompleta do greetd: {err}")))?;
    serde_json::from_slice(&payload)
        .map_err(|err| LoginError::fatal(format!("Resposta inválida do greetd: {err}")))
}

/// Command run as the logged-in user after the greeter exits.
///
/// greetd joins `cmd` with spaces and wraps it in `exec …`, so this must be a
/// *single executable path*, not a shell command line: `["sh", "-c", "..."]`
/// would lose its quoting and silently execute `sh -c exec` instead. The
/// launcher script itself sets up the D-Bus session and starts the compositor.
///
/// `PENGUIMDE_SESSION_CMD` overrides it with another executable path.
fn session_command() -> Vec<String> {
    if let Some(command) =
        env::var_os("PENGUIMDE_SESSION_CMD").filter(|command| !command.is_empty())
    {
        return vec![command.to_string_lossy().into_owned()];
    }
    let launcher = find_executable("penguimde-session")
        .or_else(|| find_executable("pila"))
        .or_else(|| find_executable("rpila"))
        .unwrap_or_else(|| PathBuf::from("pila"));
    vec![launcher.to_string_lossy().into_owned()]
}

fn find_executable(name: &str) -> Option<PathBuf> {
    let mut directories: Vec<PathBuf> = vec![
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
    ];
    if let Some(path) = env::var_os("PATH") {
        directories.extend(env::split_paths(&path));
    }
    directories
        .into_iter()
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn session_environment() -> Vec<String> {
    let mut environment = vec![
        "XDG_SESSION_TYPE=wayland".to_string(),
        "XDG_CURRENT_DESKTOP=PenguinDE".to_string(),
        "XDG_SESSION_DESKTOP=PenguinDE".to_string(),
        "DESKTOP_SESSION=PenguinDE".to_string(),
    ];
    // PAM already owns these, but repeating the runtime directory keeps
    // `dbus-run-session` working on minimal setups.
    for name in ["XDG_RUNTIME_DIR", "XDG_DATA_DIRS", "XDG_CONFIG_DIRS"] {
        if let Some(value) = env::var_os(name)
            && !value.is_empty()
        {
            let mut entry = OsString::from(name);
            entry.push("=");
            entry.push(value);
            if let Ok(entry) = entry.into_string() {
                environment.push(entry);
            }
        }
    }
    environment
}

/// Prefills the username when exactly one human account exists, which is the
/// common single-user desktop case. Never guesses between multiple accounts.
pub fn suggested_username() -> String {
    if let Some(user) = env::var_os("PENGUIMDE_GREETER_USER")
        && !user.is_empty()
    {
        return user.to_string_lossy().into_owned();
    }

    let Ok(passwd) = fs::read_to_string("/etc/passwd") else {
        return String::new();
    };
    let mut candidates = Vec::new();
    for line in passwd.lines() {
        let mut fields = line.split(':');
        let (
            Some(name),
            Some(_password),
            Some(uid),
            Some(_gid),
            Some(_gecos),
            Some(_home),
            Some(shell),
        ) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        )
        else {
            continue;
        };
        let Ok(uid) = uid.parse::<u32>() else {
            continue;
        };
        if !(1000..60000).contains(&uid)
            || name.is_empty()
            || name == "greeter"
            || shell.ends_with("nologin")
            || shell.ends_with("false")
        {
            continue;
        }
        candidates.push(name.to_string());
    }
    if candidates.len() == 1 {
        candidates.remove(0)
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn socket_path(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .unwrap_or(0);
        env::temp_dir().join(format!(
            "penguimde-greetd-{label}-{}-{nonce}.sock",
            std::process::id()
        ))
    }

    #[test]
    fn completes_password_auth_and_starts_a_session() {
        let path = socket_path("login");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let create = read(&mut stream).unwrap();
            assert_eq!(create["type"], "create_session");
            assert_eq!(create["username"], "alice");

            send(
                &mut stream,
                &json!({
                    "type": "auth_message",
                    "auth_message_type": "secret",
                    "auth_message": "Password:",
                }),
            )
            .unwrap();
            let response = read(&mut stream).unwrap();
            assert_eq!(response["type"], "post_auth_message_response");
            assert_eq!(response["response"], "s3cret");

            send(&mut stream, &json!({ "type": "success" })).unwrap();
            let start = read(&mut stream).unwrap();
            assert_eq!(start["type"], "start_session");
            assert!(start["cmd"].as_array().is_some_and(|cmd| !cmd.is_empty()));
            send(&mut stream, &json!({ "type": "success" })).unwrap();
        });

        let result = login_at(&path, "alice".to_string(), "s3cret".to_string());
        server.join().unwrap();
        let _ = fs::remove_file(&path);
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn auth_error_is_not_fatal() {
        let path = socket_path("auth-error");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = read(&mut stream).unwrap();
            send(
                &mut stream,
                &json!({
                    "type": "error",
                    "error_type": "auth_error",
                    "description": "Login incorrect",
                }),
            )
            .unwrap();
        });

        let result = login_at(&path, "alice".to_string(), "wrong".to_string());
        server.join().unwrap();
        let _ = fs::remove_file(&path);
        let error = result.expect_err("wrong password must fail");
        assert!(error.auth_failed);
        assert!(error.message.contains("Login incorrect"));
    }

    #[test]
    fn session_command_is_a_single_executable_argv() {
        let command = session_command();
        assert_eq!(command.len(), 1, "{command:?}");
        assert!(!command[0].is_empty());
    }
}
