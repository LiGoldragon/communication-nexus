# Upgrades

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
