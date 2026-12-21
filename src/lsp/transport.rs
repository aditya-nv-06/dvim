use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

const MAX_STDERR_BYTES: usize = 4096;

pub(crate) fn write_message(writer: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}

pub(crate) fn read_messages(reader: impl Read, sender: Sender<Value>) {
    let mut reader = BufReader::new(reader);
    loop {
        let mut content_length = None;
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) if line == "\r\n" || line == "\n" => break,
                Ok(_) => {
                    if let Some((header, value)) = line.split_once(':') {
                        if header.eq_ignore_ascii_case("content-length") {
                            content_length = value.trim().parse::<usize>().ok();
                        }
                    }
                }
            }
        }
        let Some(length) = content_length else {
            continue;
        };
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let Ok(value) = serde_json::from_slice(&body) else {
            continue;
        };
        if sender.send(value).is_err() {
            return;
        }
    }
}

pub(crate) fn capture_stderr(reader: impl Read, output: Arc<Mutex<String>>) {
    let mut reader = BufReader::new(reader);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                if let Ok(mut buffer) = output.lock() {
                    buffer.push_str(&line);
                    if buffer.len() > MAX_STDERR_BYTES {
                        let cut = buffer.len() - MAX_STDERR_BYTES;
                        let boundary = buffer.floor_char_boundary(cut);
                        buffer.drain(..boundary);
                    }
                }
            }
        }
    }
}
