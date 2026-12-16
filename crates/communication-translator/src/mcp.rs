//! The Communication Nexus as a tool a thread without a shell calls: an MCP
//! server speaking newline-delimited JSON-RPC 2.0 on its standard input and
//! output. Its one tool sends the datom it is given to the Nexus as the
//! `communication` CLI does, through the same client, and answers with the
//! datom the Nexus answers. Its texts are data: the one datom argument it is
//! started with, a `Tool`.

use std::io::{BufRead, Write};
use std::process::ExitCode;

use communication_emission::Compacting as _;
use communication_nexus::CommunicationNexus;
use datom_codec::{Actualizing, Budget, Composing, Potential};
use serde_json::{Map, Value, json};
use signal_communication_nexus::{
    Communication, Faculty, InboxReplyReceipt, InboxRequest, Input, Output, ReferencedReply,
    Refusal, SendReceipt, Subject, ThreadPost, ThreadStart,
};
use translator_client::{
    ConfigurationFile, ConfigurationLocating, InvocationRefusal, Invoking, RefusalReporting,
    TextCommand, TextInvocation, TextLane, TextRequesting,
};

use crate::generated::mcp::{NewMessage, ReferenceRequest, Tool, ToolRequest};

/// The protocol's own words: the revision this server speaks, its methods,
/// and the JSON-RPC error codes it answers with.
pub struct Protocol;

impl Protocol {
    pub const VERSION: &'static str = "2025-06-18";
    pub const JSON_RPC: &'static str = "2.0";
    pub const PARSE_ERROR: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
}

/// A method a client may request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Initialize,
    Ping,
    ToolsList,
    ToolsCall,
}

impl Method {
    /// The method a name stands for, or none this server answers.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "initialize" => Some(Self::Initialize),
            "ping" => Some(Self::Ping),
            "tools/list" => Some(Self::ToolsList),
            "tools/call" => Some(Self::ToolsCall),
            _ => None,
        }
    }
}

/// Why the server is not started: its argument is not one `Tool` datom.
#[derive(Debug, PartialEq, Eq)]
pub enum ToolRefusal {
    /// The arguments are not exactly one.
    Usage,
    /// The one argument is not a `Tool`.
    Invalid(String),
}

impl std::fmt::Display for ToolRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage => write!(
                formatter,
                "expected one argument, the Tool datom: {{ «tool name» «tool description» «request description» }}"
            ),
            Self::Invalid(reason) => {
                write!(formatter, "the argument is not a Tool datom: {reason}")
            }
        }
    }
}

impl std::error::Error for ToolRefusal {}

/// A `Tool` read from the one datom argument the binary is started with.
pub trait ToolReading: Sized {
    fn from_arguments(arguments: impl Iterator<Item = String>) -> Result<Self, ToolRefusal>;
}

impl<Configuration: Composing> ToolReading for Configuration {
    fn from_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Self, ToolRefusal> {
        let (Some(text), None) = (arguments.next(), arguments.next()) else {
            return Err(ToolRefusal::Usage);
        };
        read_datom(&text).map_err(ToolRefusal::Invalid)
    }
}

fn read_datom<Value: Composing>(text: &str) -> Result<Value, String> {
    let mut budget = Budget {
        remaining: i64::try_from(signal::MAXIMUM_SIGNAL_BYTES).expect("Signal's bound fits i64"),
        reader: protos::ReaderBudget::try_from(signal::MAXIMUM_SIGNAL_BYTES)
            .expect("Signal's bound fits the reader budget"),
        depth: 0,
        maximum_depth: i64::try_from(signal::MAXIMUM_SIGNAL_DEPTH)
            .expect("Signal's depth fits i64"),
    };
    Potential::<Value>::from(text.trim())
        .actualize(&mut budget)
        .map_err(|error| format!("{error:?}"))
}

/// The ordinary CLI and MCP expose the same reference-only grammar. The
/// machine Signal lane still admits its own exact-ID operations.
pub fn run_reference_command(mut arguments: impl Iterator<Item = String>) -> ExitCode {
    let (Some(text), None) = (arguments.next(), arguments.next()) else {
        let refusal = InvocationRefusal::Usage;
        eprintln!("{}", refusal.text::<CommunicationNexus>());
        return ExitCode::from(InvocationRefusal::EXIT);
    };
    if let Err(reason) = read_datom::<ToolRequest>(&text) {
        eprintln!("{reason}");
        return ExitCode::from(InvocationRefusal::EXIT);
    }
    TextInvocation::run::<CommunicationNexus>(TextLane::PublicText, std::iter::once(text))
}

/// A tool as `tools/list` lists it.
pub trait ToolListing {
    fn listing(&self) -> Value;
}

impl ToolListing for Tool {
    fn listing(&self) -> Value {
        json!({
            "name": self.tool_name.0,
            "description": self.tool_description.0,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "request": { "type": "string", "description": self.request_description.0 }
                },
                "required": ["request"],
                "additionalProperties": false
            }
        })
    }
}

/// What carries one request datom to the Nexus and brings its answer back:
/// the answer datom, or the text of what went wrong.
pub trait RequestSending {
    fn send(&self, request: &str) -> Result<String, String>;
}

/// A request sent through the client the CLI uses: the place the
/// configuration file names, the public text lane, every answer read until
/// the translator ends them, one to a line.
pub trait Exchanging {
    fn exchange(&self, request: &str) -> Result<String, String>;
}

impl Exchanging for ConfigurationFile {
    fn exchange(&self, request: &str) -> Result<String, String> {
        read_datom::<ToolRequest>(request)?;
        let invocation = TextInvocation::from_arguments::<CommunicationNexus>(
            TextLane::PublicText,
            std::iter::once(request.to_owned()),
            self,
        )
        .map_err(|refusal| refusal.text::<CommunicationNexus>())?;
        let mut answers = Vec::new();
        invocation
            .client
            .request_stream(&invocation.text, |answer| {
                answers.push(answer.to_owned());
                true
            })
            .map_err(|error| error.to_string())?;
        Ok(answers.join("\n"))
    }
}

/// The configuration the process finds, read at each call: from its
/// `XDG_CONFIG_HOME` and its `HOME`, as the CLI reads it.
pub struct ProcessSending;

impl RequestSending for ProcessSending {
    fn send(&self, request: &str) -> Result<String, String> {
        ConfigurationFile::of_process::<CommunicationNexus>()
            .map_err(|refusal| {
                InvocationRefusal::Configuration(refusal).text::<CommunicationNexus>()
            })?
            .exchange(request)
    }
}

/// A configuration file named outright, read at each call.
pub struct FileSending {
    pub configuration: ConfigurationFile,
}

impl RequestSending for FileSending {
    fn send(&self, request: &str) -> Result<String, String> {
        self.configuration.exchange(request)
    }
}

/// A shell-free tool scoped to the configured faculty's address. Its
/// request grammar has no exact-ID operations, no room, and no faculty
/// supplied by the caller. Do not forward lower-layer diagnostics: a Matrix
/// failure can include an internal address.
pub struct ReferenceSending<Sending> {
    pub faculty: Faculty,
    pub sending: Sending,
}

impl<Sending: RequestSending> RequestSending for ReferenceSending<Sending> {
    fn send(&self, request: &str) -> Result<String, String> {
        let request = read_datom::<ReferenceRequest>(request)?;
        let (input, response) = match request {
            ReferenceRequest::Inbox(message_limit) => (
                Input::Inbox(InboxRequest {
                    faculty: self.faculty.clone(),
                    message_limit,
                }),
                ReferenceResponse::Inbox,
            ),
            ReferenceRequest::Reply(reply) => (
                Input::ReplyToInbox(ReferencedReply {
                    message_reference: reply.message_reference,
                    communication: Communication {
                        faculty: self.faculty.clone(),
                        subject: reply.subject,
                        text: reply.text,
                    },
                }),
                ReferenceResponse::Reply,
            ),
            ReferenceRequest::VerifyReply(receipt) => (
                Input::VerifyInboxReply(InboxReplyReceipt {
                    faculty: self.faculty.clone(),
                    message_reference: receipt,
                }),
                ReferenceResponse::VerifyReply,
            ),
            ReferenceRequest::Send(NewMessage::Room(text)) => (
                Input::CommunicateReferenced(Communication {
                    faculty: self.faculty.clone(),
                    subject: Subject(String::new()),
                    text,
                }),
                ReferenceResponse::Send,
            ),
            ReferenceRequest::Send(NewMessage::Thread(subject)) => (
                Input::StartThread(ThreadStart {
                    faculty: self.faculty.clone(),
                    subject,
                }),
                ReferenceResponse::StartThread,
            ),
            ReferenceRequest::Send(NewMessage::InThread(post)) => (
                Input::PostInThread(ThreadPost {
                    faculty: self.faculty.clone(),
                    message_reference: post.message_reference,
                    text: post.text,
                }),
                ReferenceResponse::PostInThread,
            ),
            ReferenceRequest::VerifySend(receipt) => (
                Input::VerifySend(SendReceipt {
                    faculty: self.faculty.clone(),
                    message_reference: receipt,
                }),
                ReferenceResponse::VerifySend,
            ),
            ReferenceRequest::VerifyThreadPost(receipt) => (
                Input::VerifyThreadPost(SendReceipt {
                    faculty: self.faculty.clone(),
                    message_reference: receipt,
                }),
                ReferenceResponse::VerifyThreadPost,
            ),
        };
        let answer = self
            .sending
            .send(&input.compact_text())
            .and_then(|text| read_datom::<Output>(&text))
            .map_err(|_| RESPONSE_UNCONFIRMED.to_owned())?;
        response.present(answer)
    }
}

/// Answers from the exact-ID lane cannot pass through even if the server
/// answers an operation it was not asked to carry.
enum ReferenceResponse {
    Inbox,
    Reply,
    VerifyReply,
    Send,
    VerifySend,
    StartThread,
    PostInThread,
    VerifyThreadPost,
}

const RESPONSE_UNCONFIRMED: &str =
    "No confirmed Communication response. Do not assume the message was not posted.";

impl ReferenceResponse {
    fn present(self, answer: Output) -> Result<String, String> {
        match (&self, &answer) {
            (Self::Reply, Output::InboxReplyPosted(receipt)) => {
                Ok(Output::Replied(receipt.clone()).compact_text())
            }
            (Self::VerifyReply, Output::InboxReplyVerified(proof)) => {
                Ok(Output::ReplyVerified(proof.clone()).compact_text())
            }
            (Self::Inbox, Output::InboxListed(_))
            | (Self::Send, Output::CommunicatedReferenced(_))
            | (Self::VerifySend, Output::SendVerified(_))
            | (Self::StartThread, Output::ThreadStarted(_))
            | (Self::PostInThread, Output::ThreadPosted(_))
            | (Self::VerifyThreadPost, Output::ThreadPostVerified(_))
            | (
                _,
                Output::CommunicateRefused(
                    Refusal::InvalidMessageLimit
                    | Refusal::UnknownReplyReceipt
                    | Refusal::ReplyNotRead
                    | Refusal::ReplyMismatch
                    | Refusal::UnknownSendReceipt
                    | Refusal::SendNotRead
                    | Refusal::SendMismatch
                    | Refusal::EmptyThreadDescription
                    | Refusal::UnknownThread
                    | Refusal::ThreadRoomChanged
                    | Refusal::Unconfigured,
                ),
            ) => Ok(answer.compact_text()),
            (_, Output::CommunicateRefused(Refusal::UnknownMessageReference(_))) => {
                Err("Unknown message reference.".into())
            }
            _ => Err(RESPONSE_UNCONFIRMED.into()),
        }
    }
}

/// The MCP server: its tool, and what its calls are sent with.
pub struct McpServer<Sending: RequestSending> {
    pub tool: Tool,
    pub sending: Sending,
}

/// The answer to one line of input, if the line asks for one.
pub trait Replying {
    fn reply(&self, line: &str) -> Option<Value>;
}

/// The server's line loop: one answer line per request, flushed, until the
/// input ends.
pub trait Serving {
    fn serve(&self, input: impl BufRead, output: impl Write) -> std::io::Result<()>;
}

impl<Sending: RequestSending> Serving for McpServer<Sending> {
    fn serve(&self, mut input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        let mut line = Vec::new();
        loop {
            line.clear();
            if input.read_until(b'\n', &mut line)? == 0 {
                return Ok(());
            }
            if let Some(answer) = self.reply(&String::from_utf8_lossy(&line)) {
                writeln!(output, "{answer}")?;
                output.flush()?;
            }
        }
    }
}

impl<Sending: RequestSending> Replying for McpServer<Sending> {
    fn reply(&self, line: &str) -> Option<Value> {
        if line.trim().is_empty() {
            return None;
        }
        let message: Value = match serde_json::from_str(line) {
            Ok(message) => message,
            Err(error) => {
                return Some(Self::failure(
                    Value::Null,
                    Protocol::PARSE_ERROR,
                    error.to_string(),
                ));
            }
        };
        let Some(object) = message.as_object() else {
            return Some(Self::failure(
                Value::Null,
                Protocol::INVALID_REQUEST,
                "a message is a JSON object".into(),
            ));
        };
        // A message with no id is a notification: it is never answered.
        let identifier = object.get("id")?.clone();
        let Some(name) = object.get("method").and_then(Value::as_str) else {
            return Some(Self::failure(
                identifier,
                Protocol::INVALID_REQUEST,
                "a request names its method".into(),
            ));
        };
        let parameters = object.get("params").and_then(Value::as_object);
        Some(match Method::named(name) {
            Some(Method::Initialize) => Self::success(identifier, self.initialization()),
            Some(Method::Ping) => Self::success(identifier, json!({})),
            Some(Method::ToolsList) => {
                Self::success(identifier, json!({ "tools": [self.tool.listing()] }))
            }
            Some(Method::ToolsCall) => match self.call(parameters) {
                Ok(result) => Self::success(identifier, result),
                Err(reason) => Self::failure(identifier, Protocol::INVALID_PARAMS, reason),
            },
            None => Self::failure(
                identifier,
                Protocol::METHOD_NOT_FOUND,
                format!("method not found: {name}"),
            ),
        })
    }
}

impl<Sending: RequestSending> McpServer<Sending> {
    fn success(identifier: Value, result: Value) -> Value {
        json!({ "jsonrpc": Protocol::JSON_RPC, "id": identifier, "result": result })
    }

    fn failure(identifier: Value, code: i64, message: String) -> Value {
        json!({
            "jsonrpc": Protocol::JSON_RPC,
            "id": identifier,
            "error": { "code": code, "message": message }
        })
    }

    fn initialization(&self) -> Value {
        json!({
            "protocolVersion": Protocol::VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": self.tool.tool_name.0,
                "version": env!("CARGO_PKG_VERSION")
            }
        })
    }

    /// A call of the tool: its request datom sent to the Nexus. What goes
    /// wrong in the sending is a result with `isError`, never an exit;
    /// parameters that are not a call of this tool are refused.
    fn call(&self, parameters: Option<&Map<String, Value>>) -> Result<Value, String> {
        let parameters = parameters.ok_or("a call carries params")?;
        let name = parameters.get("name").and_then(Value::as_str);
        if name != Some(self.tool.tool_name.0.as_str()) {
            return Err(format!("unknown tool: {}", name.unwrap_or("none named")));
        }
        let request = parameters
            .get("arguments")
            .and_then(|arguments| arguments.get("request"))
            .and_then(Value::as_str)
            .ok_or("the argument request is a string")?;
        let outcome = self.sending.send(request);
        let is_error = outcome.is_err();
        let text = outcome.unwrap_or_else(|reason| reason);
        Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
    }
}
