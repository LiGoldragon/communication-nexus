# Upgrades

## 0.18.5 — the declarations move to Logos

The declarations and their generation check now use Logos Zero 55.0.0.
The ordinary contract is 0.11.0 and the meta contract is 0.12.0; the meta
contract pins that same ordinary revision. No change is needed to the
stored data, wire, runtime configuration or command-line programs. The
Nexus and its translator still use the chosen Translator revision
`1bfe083` from `night/translator-chosen`; keep that branch available.

The frozen `communication-nexus-tests` suite does not cover this two-program
daemon. This repository's gate runs the locked all-features workspace
tests for emissions, the Nexus, and the translator. The Nix default checks
include the member checks and regeneration of the declared Rust; the
default package builds the Nexus, the translator and the Go Matrix client.
These checks do not cover the current two programs end to end on a
homeserver or any live deployment.

## 0.18.4 — an answer is to the words as they were when it was asked for

Nothing is to be done. An edit of his that is heard while an answer waits for
another's post stays `Unanswered`. A listen of many long messages in any
letters is heard, also where the homeserver writes each as `\uXXXX`.

## 0.18.3 — a listen of many long messages is heard

Nothing is to be done. The Matrix client writes `<`, `>` and `&` as they are,
one byte and not six, so a hundred long messages with their HTML no longer
pass what a call may answer.

## 0.18.2 — he is heard while something is posted

Nothing is to be done; the store is the same, and the two programs move
together. What he writes while a post goes up is heard and told at once. The
answer to a plain reply of his begins a thread at his own words, also where he
replied to the first message of a thread. After a kill, Flow may be told twice
of one listen, and nothing of his is left untold. A room post can carry a
thread. The place for pictures is taken as it is said: one that does not do is
`Unsavable` at the first picture, and it need not be private.

## 0.18.1 — what the Matrix client saw of a picture is told

Nothing is to be done. A picture of his that the homeserver does not give is
`Unfetched` with the refusal, one that cannot be saved is `Unsavable` with the
error itself, and an `Unreached` says why.

## 0.18.0 — on the chosen translator alone

Signal is 0.10.1 and Meta 0.11.1. Every socket is the chosen translator's, and
a name in the place: `translator` and `translator-meta` for text, `nexus` and
`nexus-meta` for Signal, `tuning`. The pair launcher, its bootstrap and the
place's name are gone: the Nexus and its translator are two units, written out
in the README, in one directory that is theirs alone. No configuration file and
no variable of the environment is read.

`communication` and `communication-meta` are gone: `say <place>/translator` and
`say <place>/translator-meta` with the same datom. The `Tool` of
`communication-mcp` and of `communication-reference-mcp` begins with the path of
the translator's socket. A request that cannot be read is answered with the
error, where the program ended with a code; a call the Nexus gave no answer to
is `Unsubmitted` or `Unanswered`. `Set.TextBudget` is gone.

From 0.14.0, with the old one stopped:

1. Before it is stopped, `communication-meta Show` tells the settings.
2. Copy its `communication.matrix` into the place, a new directory, 0700.
3. Start the two units.
4. Set the eight settings again with `say translator-meta`, and tune the four
   programs with `say tuning`. Until then a post is refused `Unconfigured` and
   nothing is heard; then it is heard from where it was.

## 0.17.0 — the programs are the translator's

Signal is 0.9.0 and Meta 0.10.0: both ends move together. The Matrix client,
the secret reader, the renderer and Flow are no values of the Nexus any more:
the translator is tuned to them on its own socket, `tuning`, and keeps them in
`programs.signal`, both in the directory the pair is started in. The unit sets
`WorkingDirectory=` to the state directory, and removes `tuning` there before
a start. `COMMUNICATION_INGRESS_ROUTES_FILE` is not read any more: Flow is
tuned with its socket, `env [ FLOW_SOCKET=… flow ]`, and `SubjectOnly` is gone.

The settings are a new table, and the old one is left alone: set the nine
values again, once, as `communication-meta Show` told them before the upgrade,
and tune the four programs. Until then a post is refused `Unconfigured` and
nothing is heard; then it is heard from where it was. The room, the roots, the
references and the inbox stay.

A failure is told by what happened: `CallFailure` (`Untuned`, `Unstarted`,
`Stopped`, `ProcessSignal`, `FailedTool` with the code and the whole standard
error), beside the homeserver's `Refused`, `Unreached` and `Unintelligible`;
`Undrawn` and `Unsigned` have ways of their own. `Failure` and its `Unread` and
`Unrendered` are gone. A post whose Matrix client never ran is `Unposted`.

## 0.16.0 — the answer says what happened

Signal is 0.8.0 and Meta 0.9.1: both ends move together. A store of 0.14.0 or
0.15.0 opens as it is; one table is added, of what he sent beside his words.

`CommunicatedReferenced`, `CommunicatedFileReferenced`, `Replied`,
`InboxReplyPosted`, `ThreadStarted` and `ThreadPosted` now say that every
message of the thing is up. When one is not, the rest is not tried, and the
answer is `CommunicateRefused.Unfinished.{ <first reference> <why> }`, which
tells apart what is not up, what may be, and what is up and not kept. New
refusals: `Held` while the intake is held, `LivingAbsent` when he has left the
room, `Empty` for nothing to post, which was `EmptyThreadDescription`.

`Communicate`, `CommunicateInThread` and `CommunicateFile` are gone, with the
event IDs in their answers. The tool of the threads hands on the Nexus's own
answer: `InboxReplyPosted` where it said `Replied`, `InboxReplyVerified` where
it said `ReplyVerified`, and a refusal as it is.

`Inbox` tells what he sent beside his words as an `Attachment`, where it stood
as text after them, and Flow is told the same on a line of its own. A line he
quotes himself stays in his words. An edit makes its message `Unanswered`.
A value set signs in anew.

## 0.15.0 — no intake kept in the store

Every start is open, and what is said is heard. The store keeps no calls,
no intake, no quarantine and no unknown outcomes; a store that 0.14.0 wrote
opens as it is, and those tables in it are left alone. `ReadIntake` answers
with the mode, the number of requests running, how the last listen ended and
what was missed since the start: all of it in memory. Meta is 0.9.0:
`QuarantinePriorIntake` and `SettlePublicUnknown` are gone, and so are
`communication-reconcile` and `COMMUNICATION_INITIAL_INTAKE`, which a unit
may still set and nothing reads.

A store that was last opened by a version before 0.14.0 must be opened once
by 0.14.0: the older formats are not read any more.

What a homeserver left out of a listen, a notice that Flow did not take, an
edit of nothing known and words with no thread to go to are named in
`ReadIntake`. A write that the store refuses ends the daemon with its error.

## 0.14.0 — Communication on the new Ethos

Move the ordinary and meta contracts, the Nexus pair and the clients
together. The wire names follow their types, and the new codec needs
bare strings where possible. Role and Domain remain text until Flow’s
address contract can be adopted with a store upgrade.

On open, the configuration table advances from v3 to v4: it drops
only the previous OutputLimit field. Process calls use the shared
Signal limit. Do not send Configure.OutputLimit at startup. Keep a
closed predecessor copy for fallback before the new pair takes the store.

If the stored Renderer uses the Communication chart program, set the
Renderer again with its new program and a capitalized Look theme
(`Default`, `Neutral`, `Dark` or `Base`) before drawing. The theme is
inside its argument text, not a new field in the Matrix schema. The
translator gives the renderer a private output file as its last
argument and removes its workspace after the call. The renderer writes
the PNG there, never on stdout.

Before the boot, use bare strings where allowed in
`~/.local/state/nexus/main/communication-ingress-routes.datom` and in the
CriomOS-home bootstrap place argument
(`modules/home/profiles/min/communication-nexus.nix`). The old runtime reads
the bare spelling too; the new one refuses unnecessary guillemets in both
places at startup.

## 0.13.0

Incoming Matrix pictures are downloaded on behalf of the living only after
their destination is known. ConfigureMedia sets the absolute private media
directory and maximum bytes per picture; ReadMedia reads it back. The same
saved path, or filename and reason with no path, reaches the Inbox and Flow.
This adds a media settings table without changing existing record layouts,
the hear cursor or replay policy. A visible standard encrypted attachment
descriptor is decrypted and verified with mautrix; Megolm room events are
not supported by this release.

## 0.12.0 — explicit unknown disposition and orderly restart

The append-only public-outcomes family records the operator's unknown
disposition for one unsettled public request. Existing families do not
change their layout. Pair with Meta 0.6.14; ordinary Signal is unchanged.

Start the candidate Held on the closed predecessor image. Check the
checkpoint and Inbox, then record the authorized public ID as unknown
and inspect the Held state before a separate Resume. Configure orderly
launcher-first shutdown (`KillMode=mixed`); a future start declared Open
resumes a cleanly drained Open store. Never force Open around an
outstanding record.

Before the first new external effect the predecessor seal can be restored
to return to its original held boundary. After any new effect, keep the
current cursor and data: qualify a backward open on a copy of current
bytes instead of restoring the old seal. The predecessor cannot issue or
read back the new unknown disposition through its old Meta contract.

## 0.11.0 — Matrix event prefixes

Each post's Communication reference is the first four case-sensitive
base64url characters after the event ID's `$`, extended by one character
until its spelling is free. A later collision does not change an already
issued prefix. CLI and MCP tools use only short references; the machine
Signal variants and Flow admission IDs are unchanged.

On opening an older Matrix, the reference family advances to format 2.
Before serving, one commit renames references, Inbox keys, reply receipts
and their target links, and quarantined references. Existing events,
room, root and target identities, Inbox order and reply verification
evidence are kept. The cursor is not moved and nothing is replayed.
Historical Flow admissions are not edited; get the new handle from Inbox
rather than copying a counter from an old notice.

Hold intake, settle outstanding calls, stop the predecessor and keep a
closed seal. Rehearse the upgrade on a disposable copy before adoption.
Start the matched service and CLI/MCP packages, read back Held with an
unchanged checkpoint, and check the new Inbox references. Resume is a
separate operator action. The predecessor cannot open upgraded files;
an old seal is not a rollback after resumed intake or any new post.

## 0.10.0 — offline reconciliation of a held Matrix batch

An additive Matrix family records the exact externally reviewed
disposition in the same commit as removal of one held MatrixBatch.
The ordinary and Meta contracts are unchanged. The daemon opens the
incumbent layout; do not run an older executable on reconciled bytes.

An authorized operator stops and seals the predecessor and matches the
actual stopped image to the reviewed seal. Recheck the live Matrix
history with the independent GET-only witness before accepting a cut
that may have changed. Adopt only a successful offline
`Reconciled` output, then read back Held, no pending calls, same kept
checkpoint and Inbox. The existing `ResumeIntake` is a separate operator
action, from that unchanged checkpoint. Never restore a predecessor
seal after any new effect, and do not resend an unconfirmed post.

## 0.9.1 — Inbox while intake is held (rwtd)

`Inbox` reads the persisted view even while intake is held on an
interrupted call. This read does not contact Matrix or Flow, create an
admission, or settle any call. It may not contain messages received
after the last kept checkpoint. Posting and verification keep their
existing intake rules; this release does not reconcile or reopen intake.
The Matrix schema and Signal, Meta and tool vocabulary are unchanged.
An existing scoped 0.9.0 tool can read from the 0.9.1 service.

## 0.9.0 — scoped replies inside Matrix threads (gcsm)

The scoped `Reply` now addresses the exact comment inside its canonical
thread, without mentioning anyone. `VerifyReply` checks the stored
relation kind as well as the root and target. `Send.InThread` and file
continuations are unchanged. The client vocabulary and ordinary and Meta
Signal contracts are unchanged; use the matched daemon and translator
because the private emission contract changed.

On open, Matrix upgrades the reply receipt family in place. Existing
receipts retain their handles, targets, ordering and verification state,
and verify as historical fallback posts, even if they mentioned the
living. The overall Matrix schema version stays 1. Hold intake, settle
and stop the predecessor, then seal a stopped copy before starting this
version. Never open upgraded bytes with the predecessor. Restore the
predecessor seal only with both versions stopped and before any new
effects; do not replay a previous post.

## 0.8.2 — reply handle and optional subject (ne42)

ShortReference ingress sends Flow a typed `MatrixReply` context containing
one existing short reply handle and an optional subject. The living's words
are unchanged. SubjectOnly keeps its existing wire form. No new Matrix
store format, ordinary greeting, or Communication client registration.

Before releasing intake on this version, the configured Flow receiver must
already understand the nested MatrixReply context in both live deliveries
and startup prompts. To roll back both sides, settle and stop this producer
before reverting Flow; do not replay a prior delivery.

## 0.8.1 — addressed reply and readback (issk)

`communication-reference-mcp` keeps the existing `Inbox`, `Reply`, and
`VerifyReply` requests and short receipts. A reply can target only a living
message stored in the configured faculty's inbox. A receipt can be verified
only if it answers one of those messages. Both checks run before any Matrix
post or readback. The trusted ordinary operations remain available to other
clients. Use the matched pair and clients (Signal 0.6.8, Meta 0.6.9).
The Matrix families and short references are unchanged.

## 0.8.0 — held intake and hash-free ingress (issk, 0532)

The ingress declaration is now `{ <env executable> FLOW_SOCKET <main Flow ordinary socket> SubjectOnly }`.
Configure the matched main Flow client as `FlowProgram`. `SubjectOnly` restores
the original subject and words; `ShortReference` instead carries one g1eg
short reference and the original words. There is no exact-ID ingress leg.

Use the matched pair and Meta 0.6.8. A new Matrix family keeps intake and
settlement. Start a handoff with `COMMUNICATION_INITIAL_INTAKE=Held`;
an inherited cursor without an intake attestation also starts held. Read
`ReadIntake` before opening. `QuarantinePriorIntake` keeps short references
and advances a gap-free predecessor cursor without delivery. A limited
timeline cannot be adopted, and `ResumeIntake` refuses unresolved work.
Restore only a stopped predecessor checkpoint, and do not replay unknown
operations.

## 0.7.1 — one referenced ingress route, incumbent wire kept (09ju)

Before binding or opening the store, the paired daemon reads the Datom file
named by `COMMUNICATION_INGRESS_ROUTES_FILE`. Its four fields are the absolute
environment launcher's executable, the socket environment variable, the
incumbent ordinary socket, and the referenced faculty/client/socket tuple:

```datom
{ <env executable> FLOW_SOCKET <incumbent ordinary socket>
  { { <faculty role> <faculty domain> } <referenced Flow client> <referenced ordinary socket> } }
```

Use the matched immutable Flow clients and their exact ordinary sockets.
`Configure.FlowProgram` still names the incumbent client. The selected
referenced faculty gets `MatrixMessage` or `MatrixMessageEdit`; all other
recipients get the original `MatrixThread` or `MatrixEdit` context. Each
event invokes just the selected client, without replay or fallback to the
other. The inbox and sync cursor are kept before attempting Flow delivery;
a crash can leave a notice unsent, not replay a possible admission. No
public contract or Matrix format changes in this revision. The
daemon and translator's private delivery emission changes: use the whole
matched pair. An absent or invalid routing declaration stops startup before
opening the store.

## 0.7.0 — shell-free addressed inbox and verified reply receipts (sa40)

The direct stdio MCP tool scopes Inbox, Reply and VerifyReply to its configured
faculty; it never forwards exact routing identifiers or lower-layer errors.
The Nexus keeps addressed messages even if their Flow notice cannot be sent.
A reply's short receipt is recorded only after Matrix acknowledges the post.
A separate readback checks the exact Matrix relation before the inbox records
an answer as verified.

Two additive tables hold inbox messages and post receipts/readback. The
existing tables and the mautrix JSON process protocol are unchanged. The
ordinary Signal greeting and the internal translator emission contract move:
use Signal 0.6.7, Meta Signal 0.6.6, and this daemon/translator/client together.
No history is replayed or backfilled. Preserve a stopped predecessor store
copy before opening the new owner; rollback means restoring that copy while
both owners are stopped, not pointing an old writer at migrated bytes.

## 0.6.0 — short references for the Thinking Machine (g1eg)

Flow delivers `MatrixMessage` and `MatrixMessageEdit` contexts with a short
message reference in place of the room, thread root and event IDs. Use
`CommunicateReferenced`, `Reply` and `CommunicateFileReferenced` for short
receipts. The original exact-ID operations and the mautrix JSON protocol
stay unchanged. The ordinary Signal greeting changes; use Signal 0.6.6
and Meta Signal 0.6.5 with this pair.

The existing Matrix tables are unchanged. On open the Nexus registers an
additional reference table, initially empty for an existing store; issued
references are durable, immutable and never reassigned. Previously delivered
raw IDs remain usable through the exact-ID operations, not as short
references.

This version is not a production deployment; the rs0z/D13 hold still applies.

## 0.5.1 — a stopped pair starts again over its old sockets (vtdy; a revision)

On nexus aaf1949, whose nexus-serving 0.10.1 reopens a socket a stopped
process left behind, and on translator 86999b7, whose serving (0.9.6) and
client (0.7.2) take that nexus. A pair stopped by TERM or KILL left its
socket files, and the next start failed on them (`AddrInUse`); now it
reopens them, so the unit needs nothing that clears the place's sockets
before a start. On Signal Communication 0.6.3 and Meta Signal Communication
0.6.2, repins alone. The Matrix format is unchanged: no upgrade, and no
setting to add.

## 0.5.0 — the Matrix side on mautrix-go, the translator on the shared adapter (rs0z; a subversion)

The translator makes no HTTP call of its own. Each Matrix emission runs the
configured Matrix client once: `communication-matrix`, a Go program on
mautrix-go built from `matrix/` into the same package at the same version.
Its one argument is the verb (`login`, `whoami`, `create-room`, `state`,
`send`, `upload`, `sync`, `event`), its request one JSON object on its
standard input, its answer one JSON object on its standard output. The
password and the access token reach it on standard input alone, never in
its arguments. It holds no state and writes no file.

The emissions and their outcomes are a crate of their own,
`communication-emission`. Each emission implements the shared adapter's
`Emittable` (translator-contract), and the translator serves them through
the shared translator. Every Matrix emission carries the `MatrixClient` and
its `Bounds`, the call timeout and the output limit, where it carried the
`CallTimeout`; `Draw` and `Deliver` carry `Bounds` too. The HTTP client and
its TLS stack are gone from the translator.

On Signal Communication 0.6.2 (c871571), Meta Signal Communication 0.6.1
(17c6d4e) and the Nexus core 0.15.0 (2cfaf66). The meta contract adds two
settings: `MatrixClient`, the program each Matrix call is made through, and
`OutputLimit`, the most bytes one program call may write, both pipes
together. The Nexus is `Unconfigured` until both are set. An answer over the
limit is reported as the call that wrote more than that many bytes.

The Matrix format changed: the configuration is kept as v3. A store written
by 0.4 (v2) or by 0.3 (v1) is upgraded on open, every value kept, the
Matrix client and the output limit unset. Set them once it runs:

```sh
communication-meta 'Configure.MatrixClient.«/nix/store/…-communication-nexus/bin/communication-matrix»'
communication-meta 'Configure.OutputLimit.8388608'
```

The wire form of the emissions changed, so the Nexus and its translator are
deployed together.

## 0.4.7 — a file's front matter is not posted (apyz; a revision)

`CommunicateFile` leaves out the YAML front matter a file opens with, as
Markdown reads a YAML-style metadata block: a first line `---`, a line
that is not blank after it, and a closing line `---` or `...`. The parts
begin after it. A rule anywhere else stays in the text, and a file that
opens with a rule and no closing line is posted as written. The front
matter holds no figure. `Communicate` and the translator's rendering are
unchanged. The Matrix format is unchanged: no upgrade, and no setting to
add.

## 0.4.6 — a file posted as a thread of its own (ip6l; a revision)

`CommunicateFile.{ Communication FilePath }`, from Signal Communication
0.6.0 (3cdfac5), answers `CommunicatedFile.<root>`. Its communication is
the thread's root, a short post saying what the thread is about. The file's
Markdown follows inside that thread, cut at each figure, in the order
written. Each piece of text is one message: its text alone, mentioning no
one, since only the root pings him. Each ```mermaid block is a picture
drawn by the renderer and captioned with the subject. Each Markdown image
whose destination is a path, relative to the file's directory or absolute,
is that PNG, captioned with its alternative text. An image at a URL stays
in the text. Each message follows the one before it, as the reply fallback
alone (`is_falling_back: true`).

The file is read, every chart drawn and every picture read and put on the
homeserver before anything is posted. A file that cannot be read, or a
picture that is not a readable PNG, refuses with `Unloaded.{ FilePath
Diagnostic }`, and a picture the homeserver does not take with `Undrawn`.
Once the root is posted, a part that fails is reported and the rest go on.
The room is surveyed before every message.

The emissions `Load`, `Upload` and `Extend` are new, and `Show` carries a
`Caption` where it carried the subject. On Meta Signal Communication 0.5.1
(0d1eb3d). The wire form of the emissions changed, so the Nexus and its
translator are deployed together. The Matrix format is unchanged: no
upgrade, and no setting to add.

## 0.4.5 — plain posts in a thread (46yt, 5kec, jao6; a revision)

No post names the faculty. A thread's root reads its subject, in bold in his
client, then its text; a post inside a thread is its text alone, with no
heading. His reply still goes back to the faculty the Nexus records, so the
`Post` emission no longer carries the faculty.

A post or picture inside a thread carries the thread relation alone: the
event it answers stays in `m.in_reply_to` only as the reply fallback for a
client without threads, marked `is_falling_back: true`, so his client draws
no quote. Until now it was a real reply, and his client quoted the event
answered above every post.

The emission's wire form changed, so the Nexus and its translator are
deployed together. The Matrix format is unchanged: no upgrade, and no
setting to add.

## 0.4.4 — an emission that goes unobserved (a revision)

The Nexus tells an emission that went unobserved apart from every answer the
translator gives: a Communicate answers `Output::Unobserved(Unobserved)`,
no longer a refusal, and no emission's outcome has a variant for it.
`Unobserved` is the nexus core's: `Unsubmitted`, `Rejected.Rejection` (`Unadmitted` or `Undecodable`) or `Unanswered`. The
Nexus's end of an emission is `Carried`, which returns
`Result<Outcome, Unobserved>`; the translator's end is the generated
`Emittable`, which cannot fail. The hearing's `HearingFailure` takes
`Unobserved(Unobserved)` where it took the lane failure, and the daemon
carries each emission on the lane as it is.

The public socket keeps nobody out: a caller that reaches it directly has
the one authority there is, and is answered as the translator is. The text
budget stays the translator's, read from the bootstrap the pair launcher
gives it; the Nexus refuses `Configure.TextBudget`, as before.

On Signal Communication 0.5.0 (dbcbb56) and Meta Signal Communication 0.5.0
(17662a4), the nexus core 0.14.0 and the shared translator 0.9.0. The wire
form of an emission's outcome and the contracts' digests changed, so the
Nexus, its translator and the CLIs are deployed together. The Matrix format
is unchanged: no upgrade, and no setting to add.

## 0.4.3 — his edits reach the thread (4szl, 4xv2; a revision)

His edit of a message (`m.replace`) reaches the faculty that got the message, as a Flow Living whose context is `MatrixEdit.{ { room root message } subject }` and whose words are his new text whole. The translator reads the edited message from the homeserver for its sender and place. Each message of his that is delivered is now kept in the roots table, with the faculty and subject it reached; an edit goes by that record alone, so a changed `Unthreaded` does not move it. A reply or a thread on one of his delivered messages now also goes back to the faculty that got it. An edit of a message delivered before 0.4.3 finds no record and is reported. The Matrix store format is unchanged.

## 0.4.2 — answer him in the Matrix thread he used (grn0, l5vs)

A Matrix Living carries the room, root, triggering event and subject in its existing Flow context string. CommunicateInThread replies in that thread; ordinary Communicate still posts a new root. Both operations check the same recipient and room audience. There is no Matrix store format change. The CLI, pair and MCP use the new public contract together.

## 0.4.1 — the machine acts on the living alone (a revision)

His word (szc8): the machine answers no account but his. It has heard only
the configured `Living` since 0.1.0; this revision makes the rest of it hold
and shows it:

- Before the text and before each picture the room is surveyed, a new
  emission `Survey` reading its whole state. When anyone besides the machine
  and the living is joined or invited, or the room lets anyone join it or
  read its history, the Communicate is refused `Overheard`, naming them, and
  nothing is posted; members that cannot be read refuse it `Unsurveyed`.
- A value that changes who the living is forgets the kept room in the same
  commit; the next Communicate opens a room inviting the new living alone.
- What a listen heard is judged against the configuration and the room as
  they are when it answers, under the serial lock: a listen that answers
  after the living or the room changed delivers nothing and keeps nothing.
- A message heard from an account that is neither the living nor the machine
  is reported with its event id and sender.

On Signal Communication 0.4.0 (4c18109), which adds `Overheard` and
`Unsurveyed`, and Meta Signal Communication 0.4.1 (8ec48f0). The emission's
`UserId` is the contract's. The Matrix format is unchanged: no upgrade, and
no setting to add.

## 0.4.0 — Markdown and charts (a subversion)

The text is Markdown (mg88): a post carries it as the formatted body his
client shows, under the subject in bold and the faculty in code. Each fenced
`mermaid` block is drawn as a picture by the configured renderer, put on the
homeserver, and posted after the text as an image captioned with the
subject; a chart that does not draw refuses the Communicate, `Undrawn`,
before anything is posted. Two emissions, `Draw` and `Show`, and the
renderer `communication-render`, Mermaid 11.16.1 in headless Chromium. On
Signal Communication 0.3.0 (5d22644) and Meta Signal Communication 0.4.0
(de80a2b).

The Matrix format changed: the stored configuration holds the renderer, and
the Nexus is not ready until one is set. A 0.3 store is upgraded on open,
every value kept and the renderer unset; set it once:

```sh
communication-meta 'Configure.Renderer.{ «<package>/bin/communication-render» [ «{ default white 2 16 }» ] }'
```

## 0.3.0 — a password or an access token (a subversion)

The credential says which secret its entry keeps (ifb9: the machine's
matrix.org account, made through single sign-on, has no password):
`Configure.Credential.Password.«entry»` signs in with the Matrix login as
before, and `Configure.Credential.AccessToken.«entry»` takes the token as it
is kept, its account and device named by the homeserver's `whoami`. On Meta
Signal Communication 0.3.0.

The Matrix format changed: the stored configuration's credential holds the
kind of its secret. No 0.2 store was kept anywhere (the Home unit was never
activated, and every check and rehearsal store was thrown away), so 0.3.0
carries no upgrade.

## 0.2.1 — the MCP (a revision)

`communication-mcp`, an MCP server beside the CLI `communication`, built from
the same crate, for threads without a shell. It takes one datom, its Tool
`{ «tool name» «tool description» «request description» }`, and serves one
tool whose one argument `request` is one Communication Nexus Input datom; the
answer datom comes back as the tool's text. The Matrix format is unchanged.
Threads get it once Flow hands its configured MCP servers to them (a Flow
change after Flow 0.98.0).

## 0.2.0 — The faculty alone (a subversion)

The three-field address form `Address.{ Aspect Topic Model }` is removed
(m81l): the target is the faculty name alone, `Faculty.{ Role Domain }`, as
Flow names a thread. On Signal Communication 0.2.0 (6dd7c86) and Meta Signal
Communication 0.2.0 (71907b4).

The Matrix format changed: a kept thread root holds a Faculty, and the
stored configuration's choosing (`Listed`) and `Unthreaded` hold faculties.

0.1.0 never ran where a store is kept (it was not deployed, and its check and
read-back stores were thrown away), so there is no 0.1.0 store to upgrade and
0.2.0 carries no upgrade.

## 0.1.0 — The first Communication Nexus

The Nexus, its daemon `communication-nexus` and its translator
`communication-translator` with the CLIs `communication` and
`communication-meta` and the pair launcher `communication-pair`, on the
shared serving layer (nexus-serving 0.3.0, translator-serving at
2739d58) and the contracts signal-communication-nexus 0.1.0 and
meta-signal-communication-nexus 0.1.0. Its Matrix is
`communication.matrix` in its place's state directory, on matrix-engine
0.20.1. There is nothing before it to upgrade from.
