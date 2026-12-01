# The engineer's manual

This folder is for the person who will change wick-router's code, review it, or check that
it does what the pages say. It explains how the whole program works, from the first line
of `main` to a change kept on the router, and how Rust's ownership rules keep its memory
small and its state safe. Every function it names is a real function in the file it
names: a test reads these pages and fails when one is not
(`packages/router/tests/every_concept_is_explained.rs`,
`every_function_the_engineering_manual_names_is_in_the_code`).

If you only want to use the router, read the manual chapters in [`docs/manual/`](../manual/)
instead. If you want to learn networking, read the course in [`docs/learn/`](../learn/README.md).

## Who it is for

- **A new contributor** who knows some Rust and wants to know where things happen before
  changing them.
- **A reviewer** who must check a change against the rules (one change at a time, looks
  outside the lock, no secret on a command line, every command declared).
- **A Rust learner** who wants to see ownership, borrowing, `Arc`, `Mutex`, traits and
  lifetimes used for a real reason, in code that runs on a router.

You need: Rust to the level of "The Rust Programming Language" chapters 1 to 10, and the
words in [`GLOSSARY.md`](../../GLOSSARY.md). Each Rust idea is explained again where it
first appears, with code from this repository.

## Reading order

1. **[working.md](working.md): the whole working, end to end.** Start, the guard, one
   owner's change through all six stages, a handover, one agent's change through MCP, a
   crash and its recovery, the journal, the background ticks and the boot runs. Every step
   names its function and file. Sequence diagrams show who calls whom.
2. **[ownership.md](ownership.md): ownership and memory.** Where each value lives, who owns
   it, how long it lives, which lock guards it and for how long; where the code borrows and
   where it clones, and why; the memory budget measured page by page, with the biggest
   holders; and the things a contributor must not do.
3. **[concepts.md](concepts.md): every concept present.** An index of everything the
   project has: the core types, the router package's parts, the server's parts, every
   shared parameter, and every job with its ways and every option. The job and parameter
   tables are made from the code, and a test keeps them equal to it.

Then read the job you will change: its folder in `packages/router/src/jobs/`, its chapter
in `docs/manual/`, and [`docs/writing-a-job.md`](../writing-a-job.md), the standard every
job and way follows.

## How this folder relates to the other docs

| Document | What it is | Read it for |
|---|---|---|
| [`docs/manual/`](../manual/) | one chapter per job, built into the program (each job's **Learn** link) | what a job does, every option with its unit, default and range, what Apply runs on the board, the sources |
| [`docs/learn/`](../learn/README.md) | the networking course for children (18 lessons) | the ideas behind the jobs, from zero |
| [`docs/lifecycle.md`](../lifecycle.md) | the six stages with the function and file of each, made from `server/src/places.rs` | a quick map of the stages; this folder tells the same path as a story, with the order of calls |
| [`docs/architecture.md`](../architecture.md) | the decisions (A1 on) and the open questions (O1 on), with why | why the code is shaped this way; this folder says how it works now |
| [`docs/writing-a-job.md`](../writing-a-job.md) | the standard for a job and its ways | writing or changing a job |
| [`docs/standard.md`](../standard.md) | the security and quality standard every part is judged against | what "safe" means here, with the test for each rule |
| [`GLOSSARY.md`](../../GLOSSARY.md) | the words, plain first, expert beside | every term in bold in these pages (a bold lead-in that starts a sentence is not a term) |
| [`CONTRIBUTING.md`](../../CONTRIBUTING.md) | how to send a change | the gates, the commit rules |

When this folder and the code disagree, the code is right and this folder is wrong: fix
it in the same change. The tests catch a function that moved or a job, way or option
that has no row; they cannot catch a sentence that became untrue, so read the paragraph
around what you change.

## The map in one picture

```mermaid
flowchart LR
    browser["Owner's browser"] -->|HTTPS| guard
    agent["AI agent (MCP)"] -->|HTTPS + bearer token| guard
    subgraph wickd["wickd (user wick, no root)"]
        guard["guard: Peers, Slots, guard::gate"] --> handlers["pages / api / mcp"]
        handlers --> life["Lifecycle (one Mutex)"]
        life --> concepts["Concepts, one per job (job + ways + settings)"]
        life --> applier["applier + Pending record"]
        life --> journal["Journal (hash chain)"]
        concepts --> machine["Machine (linux or simulated)"]
        applier --> machine
    end
    machine -->|"one JSON line per request, Unix socket"| helper["root helper (wickd helper, root)"]
    helper --> os["Linux: programs and files"]
```

The three crates:

- **core** (`core/`, crate `wick-core`): the shapes every job shares (`Job`, `Way`, `Plan`,
  `Proposal`, `Keeper`, `Metric`, pages as data). No input or output, no clock: every rule
  is a pure function, tested with plain values.
- **router package** (`packages/router/`, crate `wick-router`): every job and its ways,
  `Concept` (one job with its ways), the `Machine` seam with its two adapters, the applier,
  the journal, the layouts.
- **server** (`server/`, crate `wickd`): the one program. It holds the `Lifecycle`, serves
  the pages, the JSON API and MCP behind the guard, runs the ticks, and is also the root
  helper and the boot runs (`wickd helper`, `wickd apply-kept`).
