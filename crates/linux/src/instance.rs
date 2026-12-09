use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::sync::OnceLock;

//names the listening socket's file descriptor a restarted process inherits
const HANDED_DOWN: &str = "WASILAH_LISTENER";

static INHERITED: OnceLock<RawFd> = OnceLock::new();
static LISTENING: OnceLock<RawFd> = OnceLock::new();

fn socket() -> PathBuf {
    //one socket per user session
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let session = std::env::var("WAYLAND_DISPLAY").or_else(|_| std::env::var("DISPLAY")).unwrap_or_default().replace(['/', ':'], "_");
    folder.join(format!("wasilah{session}.sock"))
}

pub fn send(message: &str) -> bool {
    //hands a message to the running instance, if there is one
    UnixStream::connect(socket()).and_then(|mut stream| writeln!(stream, "{message}")).is_ok()
}

pub fn inherit() -> bool {
    //adopts the socket handed down by the process this one replaced, so launches during the restart wait for this process instead of starting another; call before any threads start
    let fd = std::env::var(HANDED_DOWN).ok().and_then(|fd| fd.parse().ok());
    unsafe { std::env::remove_var(HANDED_DOWN) };
    fd.is_some_and(|fd| INHERITED.set(fd).is_ok())
}

pub fn listen(received: impl Fn(String) + Send + 'static) {
    //takes over the socket, or keeps the inherited one, and reports each message another invocation sends
    let listener = INHERITED.get().map(|fd| Ok(unsafe { UnixListener::from_raw_fd(*fd) })).unwrap_or_else(|| {
        let _ = std::fs::remove_file(socket());
        UnixListener::bind(socket())
    });
    match listener {
        Ok(listener) => {
            let _ = LISTENING.set(listener.as_raw_fd());
            std::thread::spawn(move || listener.incoming().flatten().for_each(|stream| BufReader::new(stream).lines().map_while(Result::ok).take(1).for_each(&received)));
        }
        Err(error) => eprintln!("wasilah: cannot listen on {}: {error}", socket().display()),
    }
}

pub fn exec_handing_down(command: &mut std::process::Command) -> std::io::Error {
    //replaces this process, keeping the socket open across the switch so no launch finds it closed; returns only when that fails
    match LISTENING.get() {
        Some(fd) => {
            let set_inherited = |inherited: bool| unsafe { libc::fcntl(*fd, libc::F_SETFD, if inherited { 0 } else { libc::FD_CLOEXEC }) };
            set_inherited(true);
            let error = command.env(HANDED_DOWN, fd.to_string()).exec();
            set_inherited(false);
            error
        }
        None => {
            close();
            command.exec()
        }
    }
}

pub fn close() {
    let _ = std::fs::remove_file(socket());
}
