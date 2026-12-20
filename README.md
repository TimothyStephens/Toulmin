# Toulmin

Toulmin is a single-user, command-line tool for scientists on Linux
workstations and shared clusters. It links every claim in a scientific
report to the exact evidence behind it: the registered file versions it
cites, the declared query steps applied to them and the rows those steps
produce when the claim has steps, and, from gate C, the history of the
analysis runs that made each file. It checks what it can check (the
cited evidence still exists; a quantitative assertion still holds),
reports what it cannot check as "not checkable", never as passed, and
leaves scientific judgment to the owner. It is built first for reports
drafted by sandboxed AI agents (agent sessions arrive in gate B) and
reviewed by the scientist who owns the project; this repository's
release is gate A, hand-written claims on registered tables.

**Threat stance.** Toulmin assumes its users are trying to do good work:
it catches accidental changes and (from gate C) changes not carried
downstream, and makes an agent's shortcuts visible (a table edited by
hand, from gate B an assertion loosened, and from gate C a script edited
until a claim passes). It does not defend against an owner who gives an
agent full rights, or against a determined attacker: hash chains detect
accidental damage and partial edits, and from gate B isolation keeps
agents out of the record and unisolated work is labeled. There is no
outside anchor and no signing in V1, so a full rewrite of the record by
an agent running as the owner is not detected.

## Install

`tm` is one static binary with no installation step beyond copying it:

```sh
cp tm-x86_64-linux-musl ~/bin/tm && chmod +x ~/bin/tm
tm --version
```

No daemon, no database server, no root; `tm init` wants a git
repository, and `tm` never runs `git` itself. The release also carries
`tm-x86_64-linux-gnu2.17` for machines where the static binary cannot
run (glibc 2.17 or newer).

## Documentation

- `docs/user/getting-started.md`: init, register, parse specs, claims,
  spans, the static view, audit, with the fixture under `fixtures/` as
  the worked example.
- `docs/user/claims.md`: the citation syntax, the steps file, the
  assertion file, and how to read a claim page.
- `docs/errors.md`: the error catalog (every `E` code `tm` prints).
- `docs/design/toulmin_v1_design.md`: the architecture design, with the
  gate A implementation plan; `docs/decisions.md` records the decisions
  and deviations made while building it; `docs/spec/` holds the
  normative formats, record, checker, and claims specifications, kept
  equal to the design by CI.

## Repository

A Cargo workspace. `crates/tm-cli` is the `tm` binary; `crates/tm-core`
is the Core every front end calls; the libraries are `tm-record`,
`tm-files`, `tm-checker`, and `tm-claims`, over the shared `tm-formats`,
`tm-fsfacts`, `tm-duckdb`, and `tm-index`. `reference/` holds the Python
reference implementations the checker and formats conformance suites
compare the Rust code with (the record suite's cases are written by
`tm-record`'s `gen-chain` example); `conformance/` holds the cases;
`fixtures/` is the small project the guides walk through, which the CLI,
Core, Files, and span tests and the smoke script use. `AGENTS.md`
describes the sandbox the project is developed in.

Code is under the MIT license (`LICENSE`); the specifications under
`docs/spec/` are dedicated to the public domain (`docs/spec/LICENSE`).
