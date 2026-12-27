use std::io::{self, BufRead, BufReader, Read, Write};

/// A connection to the running Rufin: the socket, or on Windows the pipe.
pub(crate) trait Connection: Read + Write {}
impl<T: Read + Write> Connection for T {}

/// `None` when no Rufin runs on this profile.
pub(crate) fn connect() -> io::Result<Option<Box<dyn Connection>>> {
    connect_with_activation(false)
}

pub(crate) fn connect_for_open() -> io::Result<Option<Box<dyn Connection>>> {
    connect_with_activation(true)
}

fn connect_with_activation(_activate_window: bool) -> io::Result<Option<Box<dyn Connection>>> {
    let Some(endpoint) = crate::endpoint() else {
        return Ok(None);
    };
    #[cfg(unix)]
    let connected = std::os::unix::net::UnixStream::connect(endpoint)
        .map(|stream| Box::new(stream) as Box<dyn Connection>);
    #[cfg(windows)]
    let connected = {
        // A pipe takes one client at a time; the next instance is there a moment later.
        const BUSY: i32 = 231;
        let started = std::time::Instant::now();
        let timeout = opening_pipe_timeout(_activate_window);
        loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&endpoint)
            {
                Err(error)
                    if error.raw_os_error() == Some(BUSY)
                        && started.elapsed() < timeout =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Ok(pipe) => {
                    if _activate_window {
                        crate::windows_instance::allow_server_foreground(&pipe);
                    }
                    break Ok(Box::new(pipe) as Box<dyn Connection>);
                }
                Err(error) => break Err(error),
            }
        }
    };
    match connected {
        Ok(connection) => Ok(Some(connection)),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// An explicit GUI activation should survive a temporarily occupied local
/// IPC pipe (e.g. concurrent shortcut launches or an in-progress command).
/// Ordinary CLI requests retain their short wait. Retry only the connection,
/// never an open request that may already have reached the server.
#[cfg(windows)]
fn opening_pipe_timeout(activate_window: bool) -> std::time::Duration {
    std::time::Duration::from_secs(if activate_window { 30 } else { 2 })
}

#[cfg(all(windows, test))]
mod tests {
    use super::*;

    #[test]
    fn freequency_windows_gui_mutex_activation_can_wait_for_busy_pipe() {
        assert_eq!(opening_pipe_timeout(true), std::time::Duration::from_secs(30));
        assert_eq!(opening_pipe_timeout(false), std::time::Duration::from_secs(2));
    }
}

/// Sends one request and returns the status with the body still to read: an events route
/// keeps sending until the reader is dropped.
pub(crate) fn request(
    mut connection: Box<dyn Connection>,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> io::Result<(u16, impl Read)> {
    // HTTP/1.0 ends a body by closing, so there is no chunking to undo.
    let mut head = format!("{method} {path} HTTP/1.0\r\nHost: rufin\r\n");
    if let Some(body) = body {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    head.push_str("\r\n");
    connection.write_all(head.as_bytes())?;
    connection.write_all(body.unwrap_or_default().as_bytes())?;
    connection.flush()?;
    let mut response = BufReader::new(connection);
    let mut line = String::new();
    response.read_line(&mut line)?;
    let status = line
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Rufin sent no answer"))?;
    loop {
        line.clear();
        if response.read_line(&mut line)? == 0 || line == "\r\n" {
            return Ok((status, response));
        }
    }
}
