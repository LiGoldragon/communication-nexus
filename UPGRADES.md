# Upgrades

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
