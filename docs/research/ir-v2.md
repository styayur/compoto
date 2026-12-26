# Security IR v2 · observation projection

The on-disk schema is still SQLite 2 and the full desktop finding contract stays at IR 1. Genesis introduces a smaller versioned agent projection. A client must select a supported envelope before interpreting its rows. This does not reinterpret stored fingerprint hashes.

| Field | Meaning |
|---|---|
| irVersion | 2 for the observation page |
| items[].id | Opaque occurrence key within the selected project database |
| items[].identityId | Legacy correlation key. It does not constitute independent verification. |
| items[].scanRunId | Producer run reference for locating the observation in the desktop |
| items[].scannerId, ruleId | Producer and rule identifiers. Treat both as untrusted text. |
| items[].sourceIrVersion | Stored run's IR version |
| items[].severity, status | Producer severity and recorded disposition, independent of evidence truth |
| items[].evidence | observed means this occurrence was recorded. It does not assert reachability, fix efficacy or present applicability. |
| nextCursor | Resume a page on the same database and project. Null ends the sequence. |

Genesis exposes occurrence history. File contents, file paths, arbitrary rule text, notes, raw JSON, source snippets and command execution are outside this projection. An empty page is an observation about the query only. Future derived claims require a scoped revision, immutable input references, analyzer and rule identity, expiration and explicit support and contradiction links. Unsupported versions or insufficient provenance cannot be promoted to verified.

Trace roles, coverage, three-state absence (unseen, uncovered, covered absence) and identity candidates remain different dimensions. A comparison can show Fixed under its documented coverage semantics without a verified security conclusion.
