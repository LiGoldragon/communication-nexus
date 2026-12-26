//! The MCP server's line loop: its handshake, its tool listing, its ping, a
//! method it does not know, a notification, and a call whose Nexus cannot be
//! reached; then the binary, started with its one datom argument.

use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use communication_translator::{
    FileSending, McpServer, Serving as _, Tool, ToolReading as _, ToolRefusal,
};
use serde_json::{Value, json};
use translator_client::ConfigurationFile;

const TOOL_DATOM: &str =
    "{ communicate «Hands the living a thing to read.» «One Communication Nexus Input datom.» }";

fn tool() -> Tool {
    Tool::from_arguments([TOOL_DATOM.to_owned()].into_iter()).expect("the Tool datom is read")
}

/// A scratch configuration naming a test-only place, never the configured
/// Nexus. The child process also receives a private runtime directory.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn named(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("config/nexus")).expect("the configuration directory");
        std::fs::create_dir_all(root.join("runtime")).expect("the runtime directory");
        let place = format!("mcp-test-{}-{name}", std::process::id());
        std::fs::write(
            root.join("config/nexus/communication.datom"),
            format!("{{ {place} }}\n"),
        )
        .expect("the configuration file");
        Self { root }
    }

    fn configuration(&self) -> ConfigurationFile {
        ConfigurationFile {
            path: self.root.join("config/nexus/communication.datom"),
        }
    }
}

fn server(scratch: &Scratch) -> McpServer<FileSending> {
    McpServer {
        tool: tool(),
        sending: FileSending {
            configuration: scratch.configuration(),
        },
    }
}

/// Every line of input through the loop; every answer line read back.
fn exchange(server: &McpServer<FileSending>, lines: &[Value]) -> Vec<Value> {
    let input = lines
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    let mut output = Vec::new();
    server
        .serve(input.as_bytes(), &mut output)
        .expect("the loop runs to the end of the input");
    String::from_utf8(output)
        .expect("answers are UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("each answer is one JSON line"))
        .collect()
}

fn request(identifier: u32, method: &str, parameters: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": identifier, "method": method, "params": parameters })
}

#[test]
fn the_handshake_names_the_tool_and_its_version() {
    let scratch = Scratch::named("handshake");
    let answers = exchange(
        &server(&scratch),
        &[request(
            1,
            "initialize",
            json!({ "protocolVersion": "2025-06-18" }),
        )],
    );
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["id"], 1);
    let result = &answers[0]["result"];
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["capabilities"], json!({ "tools": {} }));
    assert_eq!(result["serverInfo"]["name"], "communicate");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn the_tool_is_listed_with_its_configured_texts() {
    let scratch = Scratch::named("listing");
    let answers = exchange(&server(&scratch), &[request(2, "tools/list", json!({}))]);
    assert_eq!(
        answers[0]["result"]["tools"],
        json!([{
            "name": "communicate",
            "description": "Hands the living a thing to read.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "request": { "type": "string", "description": "One Communication Nexus Input datom." }
                },
                "required": ["request"],
                "additionalProperties": false
            }
        }])
    );
}

#[test]
fn a_ping_is_answered_empty() {
    let scratch = Scratch::named("ping");
    let answers = exchange(&server(&scratch), &[request(3, "ping", json!({}))]);
    assert_eq!(answers[0]["result"], json!({}));
}

#[test]
fn an_unknown_method_is_not_found() {
    let scratch = Scratch::named("unknown");
    let answers = exchange(
        &server(&scratch),
        &[request(4, "resources/list", json!({}))],
    );
    assert_eq!(answers[0]["id"], 4);
    assert_eq!(answers[0]["error"]["code"], -32601);
}

#[test]
fn a_notification_is_not_answered() {
    let scratch = Scratch::named("notification");
    let answers = exchange(
        &server(&scratch),
        &[
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "method": "notifications/anything" }),
            request(5, "ping", json!({})),
        ],
    );
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["id"], 5);
}

#[test]
fn a_call_to_a_nexus_that_is_not_there_is_an_error_result_and_the_loop_goes_on() {
    let scratch = Scratch::named("unreachable");
    let call = request(
        6,
        "tools/call",
        json!({
            "name": "communicate",
            "arguments": { "request": "CommunicateReferenced.{ { Code Communication } «The reset rule» «Is it ready to ship?» }" }
        }),
    );
    let answers = exchange(&server(&scratch), &[call, request(7, "ping", json!({}))]);
    assert_eq!(answers.len(), 2);
    assert_eq!(answers[0]["result"]["isError"], true);
    assert_eq!(answers[0]["result"]["content"][0]["type"], "text");
    assert!(
        !answers[0]["result"]["content"][0]["text"]
            .as_str()
            .expect("the error is text")
            .is_empty()
    );
    assert_eq!(answers[1]["id"], 7);
    assert_eq!(answers[1]["result"], json!({}));
}

#[test]
fn a_call_of_another_tool_is_refused() {
    let scratch = Scratch::named("another");
    let call = request(
        8,
        "tools/call",
        json!({ "name": "other", "arguments": { "request": "x" } }),
    );
    let answers = exchange(&server(&scratch), &[call]);
    assert_eq!(answers[0]["error"]["code"], -32602);
}

#[test]
fn a_line_that_is_not_json_is_a_parse_error_and_the_loop_goes_on() {
    let scratch = Scratch::named("garbage");
    let mut output = Vec::new();
    server(&scratch)
        .serve(
            "not json\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}\n".as_bytes(),
            &mut output,
        )
        .expect("the loop runs");
    let lines: Vec<Value> = String::from_utf8(output)
        .expect("answers are UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON line"))
        .collect();
    assert_eq!(lines[0]["error"]["code"], -32700);
    assert_eq!(lines[1]["id"], 9);
}

#[test]
fn the_tool_argument_is_one_datom() {
    assert_eq!(
        Tool::from_arguments(std::iter::empty()),
        Err(ToolRefusal::Usage)
    );
    assert_eq!(
        Tool::from_arguments(["{ a b c }".to_owned(), "extra".to_owned()].into_iter()),
        Err(ToolRefusal::Usage)
    );
    assert!(matches!(
        Tool::from_arguments(["not a tool".to_owned()].into_iter()),
        Err(ToolRefusal::Invalid(_))
    ));
}

#[test]
fn the_binary_serves_a_call_against_a_place_with_no_socket() {
    let scratch = Scratch::named("binary");
    let mut child = Command::new(env!("CARGO_BIN_EXE_communication-mcp"))
        .arg(TOOL_DATOM)
        .env("XDG_CONFIG_HOME", scratch.root.join("config"))
        .env("XDG_RUNTIME_DIR", scratch.root.join("runtime"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the binary starts");
    let call = request(
        10,
        "tools/call",
        json!({
            "name": "communicate",
            "arguments": { "request": "CommunicateReferenced.{ { Code Communication } «The reset rule» «Is it ready to ship?» }" }
        }),
    );
    child
        .stdin
        .take()
        .expect("standard input")
        .write_all(format!("{call}\n{}\n", request(11, "ping", json!({}))).as_bytes())
        .expect("the requests are written");
    let mut output = String::new();
    child
        .stdout
        .take()
        .expect("standard output")
        .read_to_string(&mut output)
        .expect("the answers are read to the end of the input");
    assert!(child.wait().expect("the binary ends").success());
    let answers: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON line"))
        .collect();
    assert_eq!(answers[0]["result"]["isError"], true);
    assert_eq!(answers[1]["id"], 11);
}

#[test]
fn the_binary_without_its_argument_exits_with_a_failure() {
    let output = Command::new(env!("CARGO_BIN_EXE_communication-mcp"))
        .output()
        .expect("the binary runs");
    assert!(!output.status.success());
    assert!(!output.stderr.is_empty());
}

#[test]
fn the_reference_tool_asks_for_its_faculty_and_hands_the_answer_on_as_it_came() {
    use communication_translator::{ReferenceSending, RequestSending};
    use signal_communication_nexus::{Domain, Faculty, Role};

    struct Answering;
    impl RequestSending for Answering {
        fn send(&self, request: &str) -> Result<String, String> {
            match request {
                "Inbox.{ { Direction System } 1 }" => Ok("InboxListed.[]".into()),
                "ReplyToInbox.{ 0001 { { Direction System } topic words } }" => {
                    Ok("InboxReplyPosted.Ab-_".into())
                }
                "VerifyInboxReply.{ { Direction System } Ab-_ }" => {
                    Ok("InboxReplyVerified.{ Ab-_ 0001 }".into())
                }
                "CommunicateReferenced.{ { Direction System } «» morning }" => {
                    Ok("CommunicatedReferenced.0".into())
                }
                "StartThread.{ { Direction System } topic }" => Ok("ThreadStarted.Ab-_7".into()),
                "PostInThread.{ { Direction System } Ab-_7 words }" => {
                    Ok("ThreadPosted.AB-z".into())
                }
                "VerifyThreadPost.{ { Direction System } AB-z }" => {
                    Ok("ThreadPostVerified.{ AB-z Ab-_7 }".into())
                }
                "VerifySend.{ { Direction System } Ab-_7 }" => Ok("SendVerified.Ab-_7".into()),
                "VerifySend.{ { Direction System } f }" => {
                    Ok("CommunicateRefused.UnknownSendReceipt".into())
                }
                _ => panic!("unexpected request: {request}"),
            }
        }
    }

    let tool = ReferenceSending {
        faculty: Faculty {
            role: Role("Direction".into()),
            domain: Domain("System".into()),
        },
        sending: Answering,
    };
    assert_eq!(tool.send("Inbox.1").unwrap(), "InboxListed.[]");
    assert_eq!(
        tool.send("Reply.{ 0001 topic words }").unwrap(),
        "InboxReplyPosted.Ab-_"
    );
    assert_eq!(
        tool.send("VerifyReply.Ab-_").unwrap(),
        "InboxReplyVerified.{ Ab-_ 0001 }"
    );
    assert!(tool.send("Communicate.root").is_err());
    assert_eq!(
        tool.send("Send.Room.morning").unwrap(),
        "CommunicatedReferenced.0"
    );
    assert_eq!(
        tool.send("Send.Thread.topic").unwrap(),
        "ThreadStarted.Ab-_7"
    );
    assert!(tool.send("Send.Thread.{ topic words }").is_err());
    assert_eq!(
        tool.send("Send.InThread.{ Ab-_7 words }").unwrap(),
        "ThreadPosted.AB-z"
    );
    assert_eq!(
        tool.send("VerifyThreadPost.AB-z").unwrap(),
        "ThreadPostVerified.{ AB-z Ab-_7 }"
    );
    assert_eq!(tool.send("VerifySend.Ab-_7").unwrap(), "SendVerified.Ab-_7");
    assert_eq!(
        tool.send("VerifySend.f").unwrap(),
        "CommunicateRefused.UnknownSendReceipt"
    );
}
