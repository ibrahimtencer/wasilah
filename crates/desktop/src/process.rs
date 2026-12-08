use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub fn output(program: &str, arguments: &[&str], input: &str, environment: &[(&str, &str)], limit: Duration) -> Option<String> {
    //runs a program and returns what it printed, or None when it fails or outlasts the limit
    let mut child = Command::new(program).args(arguments).envs(environment.iter().copied()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    child.stdin.take()?.write_all(input.as_bytes()).ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success().then(|| child.wait_with_output().ok()).flatten().map(|output| String::from_utf8_lossy(&output.stdout).into_owned()),
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    }
}
