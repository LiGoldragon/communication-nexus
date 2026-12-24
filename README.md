# Communication Nexus

The channel between the living and the flows, over Matrix, one thread per
thing communicated (vision:communication-nexus:0). A thread hands the Nexus
what it has for him; the Nexus posts it to him as the root of a Matrix thread
of its own, so that he is pinged; his reply in that Matrix thread comes back
to the thread that asked, through Flow, as his words: a `Living` request.

A Nexus of architecture 1 (vision:nexus:1), on the nexus core's shared
serving layer and the shared translator. Its contracts are
[signal-communication-nexus](https://github.com/LiGoldragon/signal-communication-nexus)
and [meta-signal-communication-nexus](https://github.com/LiGoldragon/meta-signal-communication-nexus).

## How a thread reaches him

```sh
communication 'CommunicateReferenced.{ { Code Communication } «The reset rule» «Reset.2 is published; it holds one question for you.» }'
CommunicatedReferenced.m01ab23cd
```

The text is Markdown. His client shows it formatted, under the subject in
bold; its plain body is the subject, then the text as written. No post names
the faculty: his reply goes back to the faculty the Nexus records. Each
fenced block whose language is `mermaid` is a chart: it is taken out of the
text, drawn as a picture by the configured renderer, and posted after the
text as an image whose caption is the subject.

The faculty is the thread his words go back to, as Flow names it: a
`Faculty.{ Role Domain }`, written `{ Code Communication }`. The answer
comes once the post is on the homeserver and its short reference is recorded.
His message reaches the faculty on main as a Flow `Living`: one short
reply handle separate from his words, which are unchanged. A genuine
subject appears between the handle and his words; otherwise it is omitted.
Only Communication keeps the room, canonical thread root and event being
answered. An edit carries the same short handle and the new words whole.

```datom
Living.{ Unbound abcd ReplyHandle.CAp- «Is this ready?» }
```

`COMMUNICATION_INGRESS_ROUTES_FILE` names the declaration
`{ <absolute env executable> FLOW_SOCKET <main ordinary socket> ShortReference }`.
`Configure.FlowProgram` names the matched client. The receiver must already
understand the `MatrixReply` context before this intake is opened.
`SubjectOnly` restores the pre-reference wire form: original subject and
words, no handle or Matrix identifiers. The same declaration applies to
every faculty.

To answer there, copy the whole reference:

```sh
communication 'Reply.{ CAp- { { Code Communication } «The reset rule» «Yes, it is ready.» } }'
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
the current kept chat; no thread reply opens a room, and each send still
checks the single-account audience. If he wrote in the room timeline rather
than a thread, his event is the root of the thread the reply starts.

## Direct Matrix tool

A shell-free caller starts the stdio MCP program `communication-reference-mcp`.
Its one argument is `{ <Tool> <Faculty> }`, for example:

```datom
{ { direction_matrix «Read Matrix messages and post by short reference.» «Inbox.<limit>, Reply.{ <reference> <subject> <text> }, VerifyReply.<receipt>, Send.Room.<text>, Send.Thread.<description>, Send.InThread.{ <thread> <text> }, VerifySend.<thread-or-room-receipt>, or VerifyThreadPost.<receipt>.» } { Direction System } }
```

The tool accepts a single JSON argument `request`. No shell, file handoff,
room ID, event ID, or user-supplied faculty is needed. Examples:

| `request` | Meaning |
|---|---|
| `Inbox.10` | Newest ten kept messages in the current room for the configured faculty, even while intake is held. |
| `Reply.{ CAp- «The reset rule» «Yes, it is ready.» }` | Reply to that exact message in its Matrix thread without mentioning anyone. Returns `Replied.<receipt>` after the homeserver acknowledges the post. |
| `VerifyReply.0001` | Read the posted event from Matrix. A direct receipt must match the exact thread root and reply target, have no fallback flag (or have it set to false), and carry an empty `m.mentions` object. Legacy receipts are checked as fallback posts. On a match, `ReplyVerified.{ <receipt> <replied-to reference> }`. |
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
reference into `Send.InThread` for each piece of content. Neither a room
post nor a child receipt can stand in for the thread. The tool can append
only to a named root its configured faculty started in the kept room.

The inbox keeps addressed messages independently of Flow delivery, including
when the Flow notification is refused. An edit updates the same reference.
`Unanswered` means no receipt is kept; `ReplyPosted.<receipt>` means Matrix
acknowledged the post but readback is not yet confirmed; only `Answered.<receipt>`
means the receipt was independently verified. No Flow admission is evidence
of an outbound reply. Verification matches the bot author, posted event,
canonical thread and immediate reply target. Send verification matches the
bot author and exact event in the kept room and requires no reply relation.
If verification fails, retry verification, not posting; a send with no
confirmable response might already have posted.

The inbox is populated by heard messages. The upgrade keeps its existing
messages, order, and verified replies; it does not infer whether historic
messages were answered or replay the old timeline.

## A file, as a thread of its own

```sh
communication 'CommunicateFileReferenced.{ { { Code Communication } «The mautrix fit» «What Hermes uses, and how mautrix-go would fit the Nexus.» } /home/li/primary/flows/a30ae3/mautrix-fit.md }'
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
nothing is posted. His reply anywhere in the thread reaches the faculty
with the subject, as any reply in a kept thread does.

## Exact-ID machine Signal

The wire operations `Communicate`, `CommunicateInThread` and `CommunicateFile`
remain available to code working with Matrix directly. They retain full
event IDs in their receipts, and `CommunicateInThread` takes the exact
`MatrixThread.{ ThreadRoom ThreadRoot ReplyTo }`. The mautrix process and its
Matrix JSON still use the exact IDs for both APIs; references are resolved
before a post is carried. The `communication` CLI and both MCP tools
only expose short-reference operations.

## A thread without a shell: the MCP

`communication-mcp` is the same client as `communication`, offered to a
thread that has no shell as an MCP server: newline-delimited JSON-RPC 2.0 on
its standard input and output, protocol version `2025-06-18`, one tool. It
is built from the same source and version as the CLI, and sends as the CLI
does: the place its configuration names, the public text lane.

Its texts are data. It takes one datom argument, its `Tool`, the name of the
tool, what the tool is for, and what its argument is:

```sh
communication-mcp '{ «communicate» «Hands the living a thing to read; his reply comes back to the thread as his words.» «One short-reference Communication request datom, as a string.» }'
```

The tool takes one argument, `request`: one short-reference request datom, as a string, for
example
`CommunicateReferenced.{ { Code Communication } «The reset rule» «Is it ready to ship?» }`. It
returns the datom the Nexus answers, as text; a datom that cannot be
encoded, or a Nexus that cannot be reached, comes back as text with
`isError: true`, and the server goes on. A missing or unreadable argument
stops it at start, on standard error, with a non-zero exit.

The threads get it once Flow hands it to them (a Flow change to come after
Flow 0.98.0); until then it can be registered by hand where a harness
allows it.

## The parts

| crate | what it holds |
|---|---|
| `communication-emission` | the Emission in Ethos, and under the feature `emitting` each emission's `Emittable` (translator-contract): the call it makes and how its answer is read |
| `communication-nexus` | the Nexus: its Matrix and its Library in Ethos, the store, the carrying and the hearing |
| `communication-nexus-daemon` | the daemon `communication-nexus`, served on the shared layer |
| `communication-translator` | the translator `communication-translator`, served on the shared translator, the CLIs `communication`, `communication-mcp` and `communication-meta`, the pair launcher, and the chart renderer `communication-render` |
| `matrix/` | the Matrix client `communication-matrix`, in Go on mautrix-go |

The Nexus holds no word of Matrix's or Flow's. Each emission is one call the
translator makes, and everything the call needs is in it, its bounds among
it: the call timeout and the output limit. Every Matrix call is one run of
the configured Matrix client: its verb the one argument, a JSON request on
its standard input, the session's token with it, and a JSON answer on its
standard output, the homeserver's own or the failure it was (`refused` with
the status and errcode, `unreached`, `unintelligible`). A run that does not
start, does not end in time, writes more than the output limit, or ends
non-zero is `Unreached`, saying which; an answer that is not one answer
object is `Unintelligible`.

| emission | the call | outcome |
|---|---|---|
| `SignIn` | reads the account from where it is kept, with the configured reader, and signs in as the configured device | `SignedIn.Session` |
| `OpenRoom` | makes a private chat with him, the living invited | `Opened.RoomId` |
| `Survey` | reads the room's whole state: every account joined or invited, by its member event's state key, and whether the room lets anyone join it or read its history; an answer without the machine's own join, a join rule or a history visibility is unintelligible | `Surveyed.Audience` |
| `Draw` | runs the renderer with the chart on its standard input, reads the PNG it answers, and puts it on the homeserver | `Drawn.Picture` |
| `Post` | posts Markdown as the HTML his client shows: standalone, as a thread continuation, or as a direct reply to an exact message with no mention | `Posted.EventId` |
| `Show` | posts a picture as an image with its caption: the subject for a chart, the alternative text for a picture a file names | `Shown.EventId` |
| `Listen` | waits on the homeserver for what was said in the room since the last listen | `Heard.{ ⟦ Words ⟧ Batch }` |
| `Deliver` | sends his words to the thread through the Flow program: `Send.{ { <Role> <Domain> } Living.{ <thread context string> <words> } }` | `Delivered` |
| `Load` | reads a file's text, as the translator's own user | `Loaded.Text` |
| `Upload` | reads a picture a file names, a PNG, and puts it on the homeserver | `Uploaded.Picture` |
| `Extend` | posts a part of a file inside its thread, its text alone, after the message before it | `Extended.EventId` |

An emission the Nexus could not carry to its translator and read the answer
of is `Unobserved`, and is never one of the translator's outcomes: it is
`Unsubmitted` when the translator's socket was not reached, `Rejected` when
the translator answered that it rejected the frame (`Unadmitted` or
`Undecodable`), and `Unanswered` when no answer could be read. A Communicate whose emission is
unobserved is answered `Unobserved` with it, and is not a refusal.

## What the Nexus does

A Communicate, one at a time:

1. Refused `Unconfigured` until every setting but `Unthreaded` is set.
2. Refused `Unchosen` unless the configured choosing lets the faculty through:
   `Everyone`, or `Listed` with the faculty in the list.
3. Signs in when it holds no session (`Unsigned` on failure): with the
   password, by the Matrix login, as the configured device; or with an
   access token, as it is kept, the homeserver naming its account and its
   device. The session is held in memory alone; a refusal of its token
   forgets it.
4. Opens the room when the Matrix holds none (`Unopened` on failure), and
   keeps it. The first thing communicated reaches him as the room's invite;
   a homeserver counts no post made before he joined, so every root after
   his joining pings him, and the first does not.
5. Draws each chart of the text, in order, and puts it on the homeserver;
   the first that fails refuses the whole, `Undrawn`, before anything is
   posted.
6. Surveys the room before the text and again before each picture. The
   machine posts to the living alone: when anyone besides the machine and
   the living is joined or invited, or the room lets anyone join it or read
   its history, the Communicate is refused `Overheard`, naming them
   (`Account.<user id>`, or `Anyone`), and nothing is posted; when the
   members cannot be read it is refused `Unsurveyed`. A survey reads the
   room as it was a moment before the send: Matrix has no send that holds
   only while the room is unchanged.
7. Posts the text without its charts (`Unposted` on failure), keeps the
   root, its faculty and subject (`Unrecorded` on failure), shows each
   picture after it, keeping each as a root of the same faculty and subject,
   so that a reply to a picture goes back alike, and answers
   `Communicated.<event id>` of the text. A picture that fails to post is
   reported; the text is already posted. A survey before a picture that
   refuses stops the pictures left, reported.

The hearing, a thread of its own, waits until the configuration is ready and
a room is kept, then listens, one listen after another. The first listen of a
room only learns how far the room is: nothing said before it is delivered.
The machine acts on the living alone. A message is his when its sender, as
the homeserver names it, is the configured `Living`; any other message
reaches no thread, and one from an account that is not the machine's own is
reported with its event id and sender. The listen hears the kept room and
its messages alone, so an invite, a reaction, a membership change and every
other room reach nothing, and the Nexus joins no room it is invited to. What
a listen heard is judged against the configuration and the room as they are
when it answers, under the serial lock that a value set also takes: a listen
that answers after the living or the room changed is dropped, delivered
nowhere and kept nowhere, and the next listen is made anew. A value that
changes who the living is forgets the kept room in the same commit, so the
next Communicate opens a room inviting the new living alone.

Each message of his is placed:

- in a thread whose root the Matrix keeps: delivered to that root's faculty,
  with its subject;
- a reply to a post whose root the Matrix keeps: the same;
- anywhere else: delivered to the configured `Unthreaded` faculty with an
  empty subject, or reported and left where none is configured;
- an edit of a message of his (`m.replace`): delivered where that message
  was delivered, with its subject, whatever is configured now, his new text
  whole, with the original message's short reference. The translator reads the edited
  message from the homeserver for its place; an edit of a message another
  account wrote, of one that cannot be read, or of one that reached no
  thread, is reported and reaches none.

A message of his once delivered is kept as a root of the faculty and subject
it reached, unless a root of that event is kept already, so that his edit of
it, or a reply or a thread on it, goes back to that faculty.

How far the room is heard is kept after each listen. A delivery Flow refuses
is reported and the hearing goes on; an emission that goes unobserved
(`Unobserved`) leaves the listen unkept, and it is tried again after the
configured pause.

## Configuration

Set one value at a time on the meta socket, kept in the Matrix:

```sh
communication-meta 'Configure.Credential.Password.«matrix.org/machine»'
communication-meta 'Configure.Credential.AccessToken.«matrix.org/machine»'
communication-meta 'Configure.SecretReader.«/run/current-system/sw/bin/gopass»'
communication-meta 'Configure.Living.«@li:matrix.org»'
communication-meta 'Configure.Device.CommunicationNexus'
communication-meta 'Configure.FlowProgram.«/home/li/.local/bin/flow»'
communication-meta 'Configure.Listening.30'
communication-meta 'Configure.CallTimeout.30'
communication-meta 'Configure.Pause.10'
communication-meta 'Configure.Choosing.Everyone'
communication-meta 'Configure.Choosing.Listed.[ { Code Communication } ]'
communication-meta 'Configure.Unthreaded.None'
communication-meta 'Configure.Unthreaded.Some.{ Direction System }'
communication-meta 'Configure.Renderer.{ «/nix/store/…-communication-nexus/bin/communication-render» [ «{ default white 2 16 }» ] }'
communication-meta 'Configure.MatrixClient.«/nix/store/…-communication-nexus/bin/communication-matrix»'
communication-meta 'Configure.OutputLimit.8388608'
communication-meta 'Show'
```

The Matrix client is any program that takes the wire `communication-matrix`
speaks; the package's own is the one written for it. The output limit is the
most bytes one call of any program the translator runs may write, both its
pipes together: the Matrix client, the renderer and the Flow program.

The renderer is any program that reads a Mermaid chart on its standard input
and writes a PNG on its standard output, run with the configured arguments
within the call timeout; a failure is its exit status and its last line on
standard error. The package's `communication-render` draws with the Mermaid
bundle the book tools use (11.16.1) in headless Chromium: the package gives
it its Engine, `{ «browser» [ «flag» … ] «bundle» window-floor }`, and its one
argument is the Look, `{ theme background scale margin }`: the Mermaid theme,
the CSS colour under the chart, the device pixels per CSS pixel, and the
margin in CSS pixels.

The credential says which secret its entry's first line is. A `Password`
entry holds the password on its first line, the Matrix user id in its field
`login` and the homeserver's URL in its field `homeserver`. An `AccessToken`
entry holds the token on its first line and the homeserver's URL in its field
`homeserver`; the homeserver's `whoami` names the account and the device. The
translator reads the entry with `<reader> show -o <entry>` and `<reader> show
<entry> <field>`, holds the password only for the sign-in and the token only
in memory, and never writes either anywhere.

## Departure from the vision

Between two Nexuses there is Signal (vision:nexus:1). His words reach Flow as
the text of the Flow program, through the translator: the shared serving
layer this Nexus stands on and Flow's contract are built on two different
revisions of Signal, and one daemon cannot speak both as one contract. The
edge becomes Signal when they share one.

The Matrix client runs once a call, as Direction ruled (t5t7), where the fit
it was laid out by (mautrix-fit §3) had the translator start one client and
hold it, speaking a JSON line each way: nothing lives between two calls.

## The room is not encrypted

The Nexus speaks Matrix's client API without end-to-end encryption: the room
it opens is a plain private chat, read by the homeserver. mautrix-go's
crypto would encrypt inside the Matrix client's `send` and decrypt inside its
`sync` and `event`, so the translator keeps reading plain events.

## Reconcile a held Matrix batch on a sealed copy

`communication-reconcile` is offline. `Inspect.{ <absolute-copy> <call> }`
returns the BLAKE3 seal digest and exact held call, journal position, room
and kept cursor. Keep that output private; it includes a sync token.
Inspect refuses anything other than one orphaned MatrixBatch at the
held high-water with a kept checkpoint.

An operator independently reviews the full affected Matrix interval and
Flow admissions and checks that resuming from the kept cursor will not
reissue an old notice. For example, an authenticated, complete room
history can cover a conservative interval down to an older trusted
cursor and show all the confirmed events behind the kept cursor. An
absent or inconsistent witness is not permission to clear the call.
The operator's witness file must record the reviewed interval,
per-event disposition and why the retained cursor is safe. The file's
BLAKE3 binds its bytes, not the truth or completeness of its claims.

Invoke `Reconcile.{ <absolute-copy> <new-absolute-copy> <witness-file>
{ <exact-inspected-seal> <BLAKE3-of-witness-file> } }`. It validates the
copied bytes, witness digest and exact boundary, atomically removes
only the held batch and keeps the disposition receipt. It never
overwrites a file. The original stays untouched; the new image still
reads Held and keeps the cursor, Inbox and reply receipts. Repeating
the same approval on the resulting image returns the existing
receipt without writing another image. Only a successful
`Reconciled` authorizes consideration of the new image.

## Record an unknown public outcome while Held

`communication-meta SettlePublicUnknown.<id>` records one unsettled
`PublicRequest` as unknown while intake is Held. It neither contacts Matrix
nor retries or claims an outcome for that request. The unknown record and
removal of that one pending ID are one commit. The kept Matrix cursor, Inbox,
receipts and other pending calls do not change. A running ID, a MatrixBatch
or an unrecognized ID is refused. A repeat while Held returns the same
`PublicUnknownRecorded.<id>` without another write. Resume separately.

For an orderly service stop, signal the pair launcher first: the Nexus cuts
new admission in memory and finishes admitted work while its translator is
still available. In systemd this requires `KillMode=mixed`, with a stop
timeout sufficient for the configured calls to drain. To start again
without a manual resume, the startup declaration must be Open (or absent)
and the kept state must already be Open and settled. An explicit Held
declaration, a held store or an unsettled call is not overridden. A hard
kill, crash or expired stop timeout is not an orderly stop.
