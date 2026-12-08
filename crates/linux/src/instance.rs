use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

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

pub fn listen(received: impl Fn(String) + Send + 'static) {
    //takes over the socket and reports each message another invocation sends
    let _ = std::fs::remove_file(socket());
    match UnixListener::bind(socket()) {
        Ok(listener) => {
            std::thread::spawn(move || listener.incoming().flatten().for_each(|stream| BufReader::new(stream).lines().map_while(Result::ok).take(1).for_each(&received)));
        }
        Err(error) => eprintln!("wasilah: cannot listen on {}: {error}", socket().display()),
    }
}

pub fn close() {
    let _ = std::fs::remove_file(socket());
}
