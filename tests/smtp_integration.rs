#![cfg(feature = "smtp")]

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rs_mailkit::{
    AttachmentContent, AttachmentEncoding, EmailAttachment, EmailSender, SendMailOptions, SmtpAuth,
    SmtpConfig, SmtpPasswordAuth, SmtpSender,
};

type SharedMessages = Arc<Mutex<Vec<String>>>;
type SharedEnvelopes = Arc<Mutex<Vec<(String, Vec<String>)>>>;

struct TestSmtpServer {
    port: u16,
    messages: SharedMessages,
    envelopes: SharedEnvelopes,
    handle: Option<thread::JoinHandle<()>>,
}

impl TestSmtpServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind SMTP test server");
        listener
            .set_nonblocking(true)
            .expect("set SMTP test server nonblocking");
        let port = listener
            .local_addr()
            .expect("SMTP test server address")
            .port();
        let messages = Arc::new(Mutex::new(Vec::new()));
        let envelopes = Arc::new(Mutex::new(Vec::new()));
        let server_messages = Arc::clone(&messages);
        let server_envelopes = Arc::clone(&envelopes);

        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                match listener.accept() {
                    Ok((stream, _)) => {
                        serve_connection(stream, &server_messages, &server_envelopes);
                        break;
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        if Instant::now() >= deadline {
                            break;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            port,
            messages,
            envelopes,
            handle: Some(handle),
        }
    }

    fn messages(&self) -> Vec<String> {
        self.messages.lock().expect("messages lock").clone()
    }

    fn envelopes(&self) -> Vec<(String, Vec<String>)> {
        self.envelopes.lock().expect("envelopes lock").clone()
    }
}

impl Drop for TestSmtpServer {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve_connection(
    stream: TcpStream,
    messages: &Mutex<Vec<String>>,
    envelopes: &Mutex<Vec<(String, Vec<String>)>>,
) {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("set read timeout");
    let mut writer = stream.try_clone().expect("clone SMTP stream");
    let mut reader = BufReader::new(stream);

    reply(&mut writer, "220 test ESMTP");

    let mut in_data = false;
    let mut data = String::new();
    let mut current_from = String::new();
    let mut current_to: Vec<String> = Vec::new();
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = line.trim_end_matches(['\r', '\n']).to_string();

        if in_data {
            if line == "." {
                in_data = false;
                messages
                    .lock()
                    .expect("messages lock")
                    .push(std::mem::take(&mut data));
                envelopes.lock().expect("envelopes lock").push((
                    std::mem::take(&mut current_from),
                    std::mem::take(&mut current_to),
                ));
                reply(&mut writer, "250 2.0.0 Ok: queued");
            } else {
                if let Some(unstuffed) = line.strip_prefix('.') {
                    data.push_str(unstuffed);
                } else {
                    data.push_str(&line);
                }
                data.push_str("\r\n");
            }
            continue;
        }

        let upper = line.to_ascii_uppercase();

        if upper.starts_with("EHLO") || upper.starts_with("HELO") {
            reply(&mut writer, "250-test ESMTP");
            reply(&mut writer, "250 AUTH PLAIN");
        } else if upper == "AUTH PLAIN" {
            reply(&mut writer, "334 ");
            let mut challenge = String::new();
            if reader.read_line(&mut challenge).unwrap_or(0) == 0 {
                break;
            }
            reply(&mut writer, "235 2.7.0 Authentication successful");
        } else if upper.starts_with("AUTH PLAIN ") {
            reply(&mut writer, "235 2.7.0 Authentication successful");
        } else if upper.starts_with("MAIL FROM:") {
            current_from = parse_address(&line);
            reply(&mut writer, "250 2.1.0 Ok");
        } else if upper.starts_with("RCPT TO:") {
            current_to.push(parse_address(&line));
            reply(&mut writer, "250 2.1.5 Ok");
        } else if upper == "DATA" {
            in_data = true;
            data.clear();
            reply(&mut writer, "354 End data with <CR><LF>.<CR><LF>");
        } else if upper == "QUIT" {
            reply(&mut writer, "221 2.0.0 Bye");
            break;
        } else if upper == "RSET" {
            current_from.clear();
            current_to.clear();
            reply(&mut writer, "250 2.0.0 Ok");
        } else {
            reply(&mut writer, "250 2.0.0 Ok");
        }
    }
}

fn reply(writer: &mut TcpStream, line: &str) {
    let _ = writer.write_all(format!("{line}\r\n").as_bytes());
    let _ = writer.flush();
}

fn parse_address(line: &str) -> String {
    if let Some(start) = line.find('<') {
        if let Some(end) = line[start + 1..].find('>') {
            return line[start + 1..start + 1 + end].to_string();
        }
    }
    line.split(':').nth(1).unwrap_or("").trim().to_string()
}

#[test]
fn sends_a_real_smtp_message_with_an_attachment() {
    let server = TestSmtpServer::start();
    let sender = SmtpSender::new(SmtpConfig {
        port: Some(server.port),
        secure: Some(false),
        ignore_tls: Some(true),
        auth: Some(SmtpAuth::Password(SmtpPasswordAuth::new(
            "user@example.com",
            "pass",
        ))),
        connection_timeout: Some(5000),
        ..SmtpConfig::new("sender@example.com", "127.0.0.1")
    })
    .expect("build SMTP sender");

    let result = sender
        .send(SendMailOptions {
            to: "recipient@example.com".into(),
            subject: "Integration test".to_string(),
            html: "<p>Hello from SMTP</p>".to_string(),
            text: Some("Hello from SMTP".to_string()),
            attachments: Some(vec![EmailAttachment {
                filename: "attachment.txt".to_string(),
                content: AttachmentContent::Text("attachment body".to_string()),
                encoding: Some(AttachmentEncoding::Utf8),
                mime_type: Some("text/plain".to_string()),
                ..Default::default()
            }]),
            ..Default::default()
        })
        .expect("send SMTP message");

    sender.close();
    drop(sender);

    assert!(result.success);
    assert!(
        result
            .message_id
            .as_deref()
            .is_some_and(|id| id.starts_with('<') && id.ends_with('>'))
    );

    let envelopes = server.envelopes();
    assert_eq!(envelopes.len(), 1);
    assert_eq!(envelopes[0].0, "sender@example.com");
    assert_eq!(envelopes[0].1, vec!["recipient@example.com"]);

    let messages = server.messages();
    assert_eq!(messages.len(), 1);
    let raw = &messages[0];
    assert!(raw.contains("Subject: Integration test"));
    assert!(raw.contains("attachment.txt"));
    assert!(raw.contains("Hello from SMTP"));
    assert!(raw.contains("text/plain"));
}
