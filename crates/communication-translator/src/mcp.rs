//! The Communication Nexus as a tool a thread without a shell calls: an MCP
//! server speaking newline-delimited JSON-RPC 2.0 on its standard input and
//! output. Its one tool writes the datom it is given to the translator's
//! socket, as `say` does, and answers with the datom that comes back. Its texts are data: the one datom argument it is
//! started with, a `Tool`.

use std::io::{BufRead, Read as _, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;

use datom_codec::{Composing, Datomizable};
use serde_json::{Map, Value, json};
use signal_communication_nexus::{
    Communication, Faculty, InboxReplyReceipt, InboxRequest, Input, ReferencedReply, SendReceipt,
    Subject, ThreadPost, ThreadStart,
};
use translator::Worded as _;

use crate::generated::mcp::{NewMessage, ReferenceRequest, SocketPath, Tool};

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
                "expected one argument, the Tool datom: {{ «translator socket» «tool name» «tool description» «request description» }}"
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

impl<Configuration: Composing + Datomizable> ToolReading for Configuration {
    fn from_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Self, ToolRefusal> {
        let (Some(text), None) = (arguments.next(), arguments.next()) else {
            return Err(ToolRefusal::Usage);
        };
        Self::read(&text).map_err(|error| ToolRefusal::Invalid(error.word()))
    }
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
/// the answer datom, or why none came.
pub trait RequestSending {
    fn send(&self, request: &str) -> Result<String, String>;
}

/// The translator's socket: the datom is written to it, and what it answers
/// is read to its end.
impl RequestSending for SocketPath {
    fn send(&self, request: &str) -> Result<String, String> {
        let mut answer = String::new();
        UnixStream::connect(&self.0)
            .and_then(|mut stream| {
                stream.write_all(request.as_bytes())?;
                stream.shutdown(Shutdown::Write)?;
                stream.read_to_string(&mut answer)
            })
            .map_err(|error| format!("{}: {error}", self.0))?;
        if answer.is_empty() {
            return Err("no answer came".into());
        }
        Ok(answer)
    }
}

/// A shell-free tool scoped to the configured faculty's address: its request
/// names no room, and no faculty. The answer is the Nexus's own, as it came.
pub struct ReferenceSending<Sending> {
    pub faculty: Faculty,
    pub sending: Sending,
}

impl<Sending: RequestSending> RequestSending for ReferenceSending<Sending> {
    fn send(&self, request: &str) -> Result<String, String> {
        let faculty = self.faculty.clone();
        let receipt = |message_reference| SendReceipt {
            faculty: self.faculty.clone(),
            message_reference,
        };
        let input = match ReferenceRequest::read(request).map_err(|error| error.word())? {
            ReferenceRequest::Inbox(message_limit) => Input::Inbox(InboxRequest {
                faculty,
                message_limit,
            }),
            ReferenceRequest::Reply(reply) => Input::ReplyToInbox(ReferencedReply {
                message_reference: reply.message_reference,
                communication: Communication {
                    faculty,
                    subject: reply.subject,
                    text: reply.text,
                },
            }),
            ReferenceRequest::VerifyReply(message_reference) => {
                Input::VerifyInboxReply(InboxReplyReceipt {
                    faculty,
                    message_reference,
                })
            }
            ReferenceRequest::Send(NewMessage::Room(text)) => {
                Input::CommunicateReferenced(Communication {
                    faculty,
                    subject: Subject(String::new()),
                    text,
                })
            }
            ReferenceRequest::Send(NewMessage::Thread(subject)) => {
                Input::StartThread(ThreadStart { faculty, subject })
            }
            ReferenceRequest::Send(NewMessage::InThread(post)) => Input::PostInThread(ThreadPost {
                faculty,
                message_reference: post.message_reference,
                text: post.text,
            }),
            ReferenceRequest::VerifySend(reference) => Input::VerifySend(receipt(reference)),
            ReferenceRequest::VerifyThreadPost(reference) => {
                Input::VerifyThreadPost(receipt(reference))
            }
        };
        self.sending.send(&input.word())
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
