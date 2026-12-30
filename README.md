# Communication Nexus

The channel between the living and the flows, over Matrix, one thread per
thing communicated (vision:communication-nexus:0). A thread hands the Nexus
what it has for him; the Nexus posts it to him as the root of a Matrix thread
of its own, so that he is pinged; his reply in that Matrix thread comes back
to the thread that asked, through Flow, as his words: a `Living` request.

A Nexus of architecture 1 (vision:nexus:1), in two programs: the Nexus, which
speaks Signal alone, and its translator, on the libraries of the chosen
[translator](https://github.com/LiGoldragon/translator). Its contracts are
[signal-communication-nexus](https://github.com/LiGoldragon/signal-communication-nexus)
and [meta-signal-communication-nexus](https://github.com/LiGoldragon/meta-signal-communication-nexus).

## How a thread reaches him

```sh
say translator 'CommunicateReferenced.{ { Code Communication } «The reset rule» «Reset.2 is published; it holds one question for you.» }'
CommunicatedReferenced.m01ab23cd
```

`translator` is the translator's socket in the place it runs in: from anywhere
else it is its path. `say` writes the datom to it, and prints what comes back.

The text is Markdown. His client shows it formatted, under the subject in
bold; its plain body is the subject, then the text as written. No post names
the faculty: his reply goes back to the faculty the Nexus records. Each
fenced block whose language is `mermaid` is a chart: it is taken out of the
text, drawn as a picture by the renderer, and posted after the
text as an image whose caption is the subject.

The faculty is the thread his words go back to, as Flow names it: a
`Faculty.{ Role Domain }`, written `{ Code Communication }`. The answer
comes once the post is on the homeserver and its short reference is recorded.
His message reaches the faculty on main as a Flow `Living`: its context is
the short reference to answer at, with the subject where there is one
(`MatrixReply.{ CAp- Some.«The reset rule» }`), and then come his words, which
are unchanged.
Only Communication keeps the room, canonical thread root and event being
answered. An edit carries the same short handle and the new words whole.
What he sent beside his words, a picture, a voice message, a video or a
file, is no part of them: it follows on a line of its own, as
`Attachment.{ Audio «Voice message.ogg» Unsaved }`, since Flow's `Living` has
no place for it.

```datom
Living.{ «MatrixReply.{ CAp- None }» «Is this ready?» }
```

To answer there, copy the whole reference:

```sh
say translator 'Reply.{ CAp- { { Code Communication } «The reset rule» «Yes, it is ready.» } }'
Replied.0001
```

A thread with only Flow can ask Operation Mail to relay that request.
With `communication-mcp`, pass it as the tool's `request`. The receipt is
the new post's reference and can itself be used in `Reply`. References
persist across restarts. They are issued prefixes of Matrix event IDs,
not arbitrary abbreviations: `CommunicateRefused.UnknownMessageReference.<reference>`
means that exact spelling is not held. A reference for a room no longer kept
is refused as `ThreadRoomChanged`. Neither refusal posts a message.

The text and any pictures go in the named thread, the text alone, with
no subject heading. Each carries the thread relation alone: the event it
answers is named only as the reply fallback (`is_falling_back: true`), so his
client draws no quote. The room must match
the current kept chat, and no thread reply opens a room. If he wrote in the room timeline rather
than a thread, his event is the root of the thread the reply starts.

## Direct Matrix tool

A shell-free caller starts the stdio MCP program `communication-reference-mcp`.
Its one argument is `{ <Tool> <Faculty> }`, the Tool beginning with the
translator's socket, for example:

```datom
{ { /home/li/.local/state/nexus/communication/translator direction_matrix «Read Matrix messages and post by short reference.» «Inbox.<limit>, Reply.{ <reference> <subject> <text> }, VerifyReply.<receipt>, Send.Room.<text>, Send.Thread.<description>, Send.InThread.{ <thread> <text> }, VerifySend.<thread-or-room-receipt>, or VerifyThreadPost.<receipt>.» } { Direction System } }
```

The tool accepts a single JSON argument `request`. No shell, file handoff,
room ID, event ID, or user-supplied faculty is needed. The answer is the
Nexus's own, as it came. Examples:

| `request` | Meaning |
|---|---|
| `Inbox.10` | Newest ten kept messages in the current room for the configured faculty, even while intake is held. |
| `Reply.{ CAp- «The reset rule» «Yes, it is ready.» }` | Reply to that exact message in its Matrix thread without mentioning anyone. Returns `InboxReplyPosted.<receipt>` after the homeserver acknowledges the post. |
| `VerifyReply.0001` | Read the posted event from Matrix. A direct receipt must match the exact thread root and reply target, have no fallback flag (or have it set to false), and carry an empty `m.mentions` object. Legacy receipts are checked as fallback posts. On a match, `InboxReplyVerified.{ <receipt> <replied-to reference> }`. |
| `Send.Room.«Good morning.»` | Post text to the room timeline without a subject; returns `CommunicatedReferenced.<receipt>`. |
| `Send.Thread.«The reset rule»` | Post just this brief description as the root; returns `ThreadStarted.<thread>`. |
| `Send.InThread.{ Ab_Z «It is ready.» }` | Put the content inside the thread `Ab_Z` without another mention; returns `ThreadPosted.<receipt>`. |
| `VerifyThreadPost.Ab_Zq` | Read the exact child, its root and its relation from Matrix; on a match, `ThreadPostVerified.{ Ab_Zq Ab_Z }`. |
| `VerifySend.Ab_Z` | Read the exact recorded standalone event from Matrix; on a match, `SendVerified.Ab_Z`. |

A reference starts with the first four base64url characters of the Matrix
event ID after `$`. If that spelling is held, the next character is
included, one at a time. The already-issued spelling never grows, even
when a later event gets a longer spelling. Case and leading zeroes count:
copy `0001` or `CAp-` exactly. A Matrix event ID or an unissued
shortening does not name a post in a Communication tool. On upgrade
from 0.10.0, re-read Inbox for the new names of kept posts; old counter
handles are not aliases.
Put only the description in `Send.Thread`; copy its returned thread
reference into `Send.InThread` for each piece of content. The receipt of a
room post is such a reference too; a child's is not. The tool can append only
to a root its configured faculty sent in the kept room.

The inbox keeps addressed messages independently of Flow delivery, including
when the Flow notification is refused, each with his own words, what he sent
beside them, and whether it is answered. An edit updates the same reference,
and is newer than every answer to the words before it.
`Unanswered` means no receipt is kept; `ReplyPosted.<receipt>` means Matrix
acknowledged the post but readback is not yet confirmed; only `Answered.<receipt>`
means the receipt was independently verified. No Flow admission is evidence
of an outbound reply. Verification matches the bot author, posted event,
canonical thread and immediate reply target. Send verification matches the
bot author and exact event in the kept room and requires no reply relation.
If verification fails, retry verification, not posting.

The inbox is populated by heard messages. The upgrade keeps its existing
messages, order, and verified replies; it does not infer whether historic
messages were answered or replay the old timeline.

## A file, as a thread of its own

```sh
say translator 'CommunicateFileReferenced.{ { { Code Communication } «The mautrix fit» «What Hermes uses, and how mautrix-go would fit the Nexus.» } /home/li/primary/flows/a30ae3/mautrix-fit.md }'
CommunicatedFileReferenced.d0-L
```

The communication is the thread's root: a short post saying what the
thread is about, which pings him. The file follows inside that thread,
read by the Nexus as its own user. Its Markdown is cut at each figure, in
the order written, and each piece of text between figures is one message:
its text alone, mentioning no one. A ```mermaid block is a picture drawn by
the renderer and captioned with the subject. A Markdown image whose
destination is a path, relative to the file's directory or absolute, is
that PNG, captioned with its alternative text. An image at a URL stays in
the text as written. Each message follows the one before it. The YAML
front matter a file opens with, from a first line `---` to its closing
`---` or `...`, is the file's record of itself and is not posted; a rule
anywhere else stays in the text.

Everything is read, drawn and put on the homeserver before anything is
posted. A file that cannot be read, or a picture that is not a readable
PNG, is refused `CommunicateRefused.Unloaded.{ <path> «<why>» }`, and
nothing is posted. His reply to any message of the thread reaches the
faculty with the subject.

## What did not go up

Something communicated is several messages when it is a file or holds a
chart. The first that does not go up ends it, and the answer says what is
up and what that one came to:

```datom
CommunicateRefused.Unfinished.{ Some.d0-L Unposted.Refused.{ 429 M_LIMIT_EXCEEDED } }
```

The reference is that of the first message, where it is up. `Unposted` is the
homeserver's own refusal: the message is not up. `PerhapsPosted`: no answer of
the homeserver's was read, so it may be up. `Unkept.{ <event ID> «<why>» }`: it
is up, and the Nexus could not keep it. `Unobserved`: the translator gave no
outcome. `Empty` is the refusal of a thing with nothing in it to post.

## A thread without a shell: the MCP

`communication-mcp` is `say` for a thread that has no shell, as an MCP
server: newline-delimited JSON-RPC 2.0 on its standard input and output,
protocol version `2025-06-18`, one tool.

Its texts are data. It takes one datom argument, its `Tool`: the translator's
socket, the name of the tool, what the tool is for, and what its argument is:

```sh
communication-mcp '{ /home/li/.local/state/nexus/communication/translator communicate «Hands the living a thing to read; his reply comes back to the thread as his words.» «One short-reference Communication request datom, as a string.» }'
```

The tool takes one argument, `request`: one short-reference request datom, as a string, for
example
`CommunicateReferenced.{ { Code Communication } «The reset rule» «Is it ready to ship?» }`. It
returns what the translator answers, as text: the datom of the Nexus, or why
the request could not be read. A translator that is not there, or that gives no
answer, comes back as text with `isError: true`, and the server goes on. A
missing or unreadable argument
stops it at start, on standard error, with a non-zero exit.

The threads get it once Flow hands it to them (a Flow change to come after
Flow 0.98.0); until then it can be registered by hand where a harness
allows it.

## The parts

| crate | what it holds |
|---|---|
| `communication-emission` | the Emission in Logos, and under the feature `emitting` the programs the translator is tuned to, the call of each, its `ProcessCallable`, and each emission's `Emittable`: the calls it makes and how their answers are read |
| `communication-nexus` | the Nexus, the program `communication-nexus`: its Matrix and its Library in Logos, the store, the carrying and the hearing. No text is read or written in it |
| `communication-translator` | the translator, the program `communication-translator`; `say`, a copy of the translator repository's; the tools `communication-mcp` and `communication-reference-mcp`; and the chart renderer `communication-render` |
| `matrix/` | the Matrix client `communication-matrix`, in Go on mautrix-go |

The Nexus holds no word of Matrix's or Flow's, and names no program. Each
emission is one thing the translator does, and what it takes is in it, the
call timeout too; the program is the one the translator is tuned to at that
moment. Every Matrix call is one run of the Matrix client: its verb the one
argument, a JSON request on its standard input, the session's token with it,
and a JSON answer on its standard output, the homeserver's own or the failure
it was (`refused` with the status and errcode, `unreached`, `unintelligible`);
an answer that is not one answer object is `Unintelligible`.

A call that did not come to an answer is a `CallFailure`, by what happened:
`Untuned`, no program was set; `Unstarted`, none ran, and why; `Stopped`, it
was killed past its timeout or its output's limit; `ProcessSignal`, a signal
ended it; `FailedTool`, it ended with another code than 0, with that code and
all it wrote on its standard error. Of the secret reader the code alone is
told, never what it wrote.

| emission | the call | outcome |
|---|---|---|
| `SignIn` | reads the account with the secret reader, and signs in as the configured device | `Session` |
| `OpenRoom` | makes a private chat with him, the living invited | `RoomId` |
| `Survey` | reads the room's whole state: every account joined or invited, by its member event's state key, and whether the room lets anyone join it or read its history; an answer without the machine's own join, a join rule or a history visibility is unintelligible | `Audience` |
| `Draw` | runs the renderer with the chart on its standard input, reads the PNG from the file named by its last argument, and puts it on the homeserver | `Picture` |
| `Post` | posts one message: Markdown, as the HTML his client shows, or a picture with its caption; standalone, as a thread continuation, or as a direct reply to an exact message; calling him or nobody | `EventId` |
| `ReadPost` | reads a posted message back, and compares it | `ReadBack` or `Different` |
| `Listen` | waits on the homeserver for what was said in the room since the last listen | `Heard.{ ⟦ Words ⟧ Timeline Batch }` |
| `FetchPicture` | saves a picture of his in the configured directory | `SavedFile` |
| `Deliver` | sends his words to the thread through Flow: `Send.{ { <Role> <Domain> } Living.{ <thread context string> <words> } }` | `Delivered` |
| `Load` | reads a file's text, as the translator's own user | `Text` |
| `Upload` | reads a picture a file names, a PNG, and puts it on the homeserver | `Picture` |

An emission the Nexus could not carry to its translator and read the answer
of is `Unobserved`, and is never one of the translator's outcomes: it is
`Unsubmitted` when the translator's socket was not reached,
`Rejection.Undecodable` when the translator could not read the emission, and
`Unanswered` when no answer could be read. Before anything is posted it is
answered `Unobserved`, and is not a refusal; of a post it is told in
`Unfinished`.

## What the Nexus does

A thing communicated, one at a time:

1. Refused `Unconfigured` until every setting but `Unthreaded` is set.
2. Refused `Unchosen` unless the configured choosing lets the faculty through:
   `Everyone`, or `Listed` with the faculty in the list.
3. Signs in when it holds no session (`Unsigned` on failure): with the
   password, by the Matrix login, as the configured device; or with an
   access token, as it is kept, the homeserver naming its account and its
   device. The session is held in memory alone; a refusal of its token
   forgets it, and so does a value set.
4. Opens the room when the Matrix holds none (`Unopened` on failure), and
   keeps it. The first thing communicated reaches him as the room's invite;
   a homeserver counts no post made before he joined, so every root after
   his joining pings him, and the first does not.
5. Draws each chart of the text, in order, and puts it on the homeserver;
   the first that fails refuses the whole, `Undrawn`, before anything is
   posted.
6. Surveys the room, once. The machine posts to the living alone: when
   anyone besides the machine and the living is joined or invited, or the
   room lets anyone join it or read its history, it is refused `Overheard`,
   naming them (`UserId.<user id>`, or `Anyone`); when he is neither in the
   room nor invited, `LivingAbsent`; when the members cannot be read,
   `Unsurveyed`. A survey reads the room as it was a moment before the send:
   Matrix has no send that holds only while the room is unchanged.
7. Posts the text without its charts, under its subject, then each picture,
   and keeps each message as a root of the same faculty and subject, so that a
   reply to any of them goes back alike. The first calls him by name. It
   answers `CommunicatedReferenced.<reference>` of the first once all are up,
   or `Unfinished`.

The hearing, a thread of its own, waits until the configuration is ready and
a room is kept, then listens, one listen after another.
The machine acts on the living alone. A message is his when its sender, as
the homeserver names it, is the configured `Living`; any other message
reaches no thread, and an account that is not the machine's own is named in
`ReadIntake`. The listen hears the kept room and
its messages alone, so an invite, a reaction, a membership change and every
other room reach nothing, and the Nexus joins no room it is invited to. If an
incremental sync is limited, the Nexus keeps the sync tail and reads the gap
in parts from the previous cursor. Each part is kept before the next is
read. A failed part retries from the kept continuation after `Pause`; it
does not undo earlier parts or advance the sync cursor past the gap. Once
the gap ends, the Nexus takes the frozen tail and keeps the new sync cursor.
If an older version advanced the same room's cursor during a rollback,
the Nexus reports and pauses, then completes the remaining saved gap
without rewinding the kept cursor. A sync without new work, or with an
unchanged cursor, waits out the rest of `Pause` before polling again.
A first listen has no previous cursor and does not backfill.
What a listen heard is judged against the configuration and the room as they are
when it answers, under a lock that a value set also takes: a listen
that answers after the living or the room changed is dropped, delivered
nowhere and kept nowhere, and the next listen is made anew. A post under way
does not hold him back: he is heard meanwhile. A value that
changes who the living is forgets the kept room in the same commit, so the
next Communicate opens a room inviting the new living alone.

Each message of his is placed:

- in a thread whose root the Matrix keeps: delivered to that root's faculty,
  with its subject;
- a reply to a post whose root the Matrix keeps: the same;
- anywhere else: delivered to the configured `Unthreaded` faculty with an
  empty subject, or left where none is configured, and named in `ReadIntake`;
- an edit of a message of his (`m.replace`): delivered where that message
  was delivered, with its subject, whatever is configured now, his new text
  whole, with the original message's short reference. The Matrix knows where
  that was; an edit of a message that reached no thread is named in
  `ReadIntake` and reaches none.

His words are kept and told as he wrote them, a line he quotes with them. What
he sent beside them is an `Attachment.{ <kind> <file name> <saved file> }`: a
`Picture`, `Audio`, `Video` or `File`. A picture is saved once `ConfigureMedia` has
set a place and a limit for it, and then its path is told, or why it is
not: `Unsavable`, the place did not take it; `Unfetched`, the homeserver did
not give it; or `Unobserved`. Anything else is `Unsaved`.

A message of his once delivered is kept as a root of the faculty and subject
it reached, unless a root of that event is kept already, so that his edit of
it, or a reply or a thread on it, goes back to that faculty.

How far the room is heard is kept with each listen that brought something,
after Flow is told of it: a Nexus killed in between tells Flow again of what
that listen brought. Otherwise Flow is told of each message once: a notice that
it does not take (any answer but `Sent`, or a `SendAccepted` whose delivery goes
on), or whose end is not seen, is not sent again. The message stands
in `Inbox`, and `ReadIntake` names it, `Untold`, with what Flow answered or
how its call ended.

## Configuration

Set one value at a time on the meta socket, kept in the Matrix:

```sh
say translator-meta 'Configure.Credential.Password.matrix.org/machine'
say translator-meta 'Configure.Credential.AccessToken.matrix.org/machine'
say translator-meta 'Configure.Living.@li:matrix.org'
say translator-meta 'Configure.Device.CommunicationNexus'
say translator-meta 'Configure.Listening.30'
say translator-meta 'Configure.CallTimeout.30'
say translator-meta 'Configure.Pause.10'
say translator-meta 'Configure.Choosing.Everyone'
say translator-meta 'Configure.Choosing.Listed.[ { Code Communication } ]'
say translator-meta 'Configure.Unthreaded.None'
say translator-meta 'Configure.Unthreaded.Some.{ Direction System }'
say translator-meta 'ConfigureMedia.{ /home/li/pictures/matrix 20000000 }'
say translator-meta 'Show'
```

## The place

Both programs run in one directory, the place, and every name they use is a
name in it:

| name | what it is |
|---|---|
| `translator`, `translator-meta` | a datom in, a datom out: a request, a setting |
| `tuning` | the translator's own programs, a datom in and out |
| `nexus`, `nexus-meta` | the same two in Signal, for the translator and for another Nexus |
| `communication.matrix` | what the Nexus keeps |
| `programs.signal` | what the translator is tuned to |

The place is this Nexus's alone, and nobody else may enter it (0700): that is
all that keeps anyone out. Each program is a unit, and the two are always of
one build. A socket that is still there is not taken over, so each unit removes
its own before a start. The Nexus is started after the translator, and so is
stopped before it:

```ini
[Unit]
Description=The translator of the Communication Nexus
[Service]
WorkingDirectory=%S/nexus/communication
ExecStartPre=rm -f translator translator-meta tuning
ExecStart=/nix/store/…-communication-nexus/bin/communication-translator
Restart=on-failure
```

```ini
[Unit]
Description=The Communication Nexus
After=communication-translator.service
[Service]
WorkingDirectory=%S/nexus/communication
ExecStartPre=rm -f nexus nexus-meta
ExecStart=/nix/store/…-communication-nexus/bin/communication-nexus
Restart=on-failure
```

## The programs

The translator is tuned to its programs on the socket `tuning`, and keeps them
in `programs.signal`. The four are tuned together, each a name or a path and
the words it always takes, or `None`:

```sh
say tuning '{
  Some.{ /nix/store/…-communication-nexus/bin/communication-matrix [] }
  Some.{ gopass [] }
  Some.{ /nix/store/…-communication-nexus/bin/communication-render [ «{ Default white 2 16 }» ] }
  Some.{ env [ FLOW_SOCKET=/run/user/1001/nexus/flow-nexus-main/flow-translator.sock flow ] } }'
```

They are, in this order, the Matrix client, the secret reader, the renderer
and Flow. What is tuned is the program of the next call, and the answer is
what is now kept. A program that needs a variable is `env` with it.

The Matrix client is any program that takes the wire `communication-matrix`
speaks; the package includes one. No extra arguments are needed. The data
`intake.datom` in the translator's place optionally replaces the shipped
`{ 100 1048576 1 }`: requested events per sync or history part, target
encoded bytes per part, and changed empty sync cursors per durable
checkpoint. All three are positive integers; the byte target is bounded by
the internal transport. The helper asks for fewer events at the same token
when a page exceeds the target; an indivisible event can use the remaining
wire headroom. A saved explicit `--sync-limit` still overrides the first
value; a saved `--gap-pages` no longer limits the gap. `Listening` sets the
long poll; `Listening` plus `CallTimeout` bounds a sync, and `CallTimeout`
bounds each history part separately. Matrix can only return visible history.

The renderer is any program that reads a Mermaid chart on its standard input
and writes a PNG into the file named by its last argument, in a directory of
that call's own. The package's `communication-render` draws with the Mermaid
bundle the book tools use (11.16.1) in headless Chromium: the package gives
it its Engine, `{ browser [ flag … ] bundle window-floor }`, and the word it is tuned with before the output path
is the Look, `{ theme background scale margin }`: the Mermaid theme,
the CSS colour under the chart, the device pixels per CSS pixel, and the
margin in CSS pixels.

The credential says which secret its entry's first line is. A `Password`
entry holds the password on its first line, the Matrix user id in its field
`login` and the homeserver's URL in its field `homeserver`. An `AccessToken`
entry holds the token on its first line and the homeserver's URL in its field
`homeserver`; the homeserver's `whoami` names the account and the device. The
translator reads the entry with `show -o <entry>` and `show <entry> <field>`, holds the password only for the sign-in and the token only
in memory, and never writes either anywhere.

## Departure from the vision

Between two Nexuses there is Signal (vision:nexus:1). His words reach Flow as
the text of Flow's own client, through the translator: the Flow that runs is
on another revision of Signal. Once it stands on the same translator, the
Nexus says them on its socket, `../flow/nexus`, itself.

The Matrix client runs once a call, as Direction ruled (t5t7), where the fit
it was laid out by (mautrix-fit §3) had the translator start one client and
hold it, speaking a JSON line each way: nothing lives between two calls.

## The room is not encrypted

The Nexus speaks Matrix's client API without end-to-end encryption: the room
it opens is a plain private chat, read by the homeserver. mautrix-go's
crypto would encrypt inside the Matrix client's `send` and decrypt inside its
`sync` and `event`, so the translator keeps reading plain events.

## The intake

`say translator-meta HoldIntake` closes the intake: a post or a verification is
refused, `Held`, and nothing of his is heard, until `ResumeIntake`.
`Inbox` is answered all the same. What a listen brings while the intake is
held is dropped, and heard again after. Both, and `ReadIntake`, answer
`{ <mode> <requests running> <the last listen> [ <missed> … ] }`: how the
last listen ended, and each message of his that reached no thread and
each account that wrote in the room and is not his. A failed gap read is a
failed listen. If a Matrix client still returns an incremental timeline as
limited, it is named `OlderLeftOut` and the cursor is also held. Intake is
all in memory: every start is open, with nothing missed.

Once a word has been delivered or refused, its Matrix event ID is kept,
including each edit's own ID. The translator keeps the last Flow reply
before returning it; the Nexus journals it before proceeding to the next
word. This protects a kill after that local receipt, even before the Nexus
sees the reply. A kill during the external call can still leave an unknown
outcome: Flow may already have acted or emitted its answer while the
translator has not durably kept it. Replaying that one word can give it
twice. Flow's refusal and the reporting of a listen failure are unchanged.

A stop (SIGTERM) closes the intake, answers the requests that were taken in,
and ends the Nexus: a listen that is waiting is not waited for. A write that
the store refuses ends it the same way, with its error, and its unit starts it
again.
