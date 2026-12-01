# Moving from DD-WRT

This chapter is for an owner whose router runs DD-WRT today and who wants
wick-router instead. It says what you can do now, in order, and what is not
built yet. The long plan behind it, with every source, is
[docs/dropin/dd-wrt.md](../dropin/dd-wrt.md).

## In plain words

DD-WRT is router software, like wick-router. Moving means three things:

1. **Putting wick on the router** (flashing). Not built yet: wick runs today as
   a program on a Linux machine with NetworkManager and systemd (the board, or a
   Raspberry Pi), not as a firmware image for a DD-WRT router.
2. **Bringing your settings across.** Built: wick reads DD-WRT's settings and
   turns them into plans you read one by one. Nothing changes until you apply.
3. **A way back.** For each router model, the image DD-WRT publishes and how
   to write it again. See the drop-in plan, section 9.

So today you can bring a DD-WRT router's settings onto a wick machine that runs
beside it or in its place.

## Step by step: bring your settings across

1. **Take the settings off DD-WRT.** Either open **Administration › Backup**
   and press **Backup**, which saves `nvrambak.bin`; or open **Administration ›
   Commands**, run `nvram show`, and copy what it prints. The backup file is the
   surer one: in the text, a setting that runs over several lines cannot always
   be told from the next. Keep the file as you would a password: it holds your
   Wi-Fi password, and some builds keep more secrets in it.
2. **Open Backup › Bring your settings across from DD-WRT** on wick
   (`/import/dd-wrt`; you must be logged in). Choose the file, or paste the text,
   and press **Read and show the plans**.
3. **Read the list.** wick shows one plan per job, in the order to apply them
   (system, home network, address pool, name lookup, Wi-Fi, uplink, doors,
   shaping, roads, IPv6, gatekeeper, admin access, schedules). Each shows the
   settings it fills in (passwords as "(hidden)"), whether it is ready, or its
   problems. Below them is every DD-WRT setting left out, with why.
4. **Apply the first plan, then Keep it** (or let it undo itself). Applying one
   plan forgets the others: they were made against the router as it was.
5. **Bring the same file again.** What already matches is skipped, so the list
   is one plan shorter. Repeat until nothing is left that you want.

What does not come across: your DD-WRT admin password (set wick's own with
`wickd password`); lists are **replaced** by DD-WRT's, not added to, and each
plan shows the lines that go. An agent with a `plan` token can do steps 2 and 3
with the MCP tool `import_dd_wrt` (GLOSSARY, **MCP**); a person still applies.

## Where things are

wick's **Tabs** layout follows DD-WRT's menu order, and each setting shows its
DD-WRT name beside it ("DD-WRT: WAN Connection Type"). A DD-WRT menu item wick
does not do is in **Not in wick-router**, at the end of the menu, with the
reason. The full map of every DD-WRT menu item is in
[docs/parity.md](../parity.md), part 2.

## What is not built

- An image to flash onto a DD-WRT router: proposed only
  ([docs/dropin/dd-wrt.md](../dropin/dd-wrt.md), sections 2 and 7).
  `wickd install`, which puts wickd on a Linux machine with systemd, is built,
  but not yet run on Linux or on the board; `wickd uninstall` takes it off
  again.
- Ways for a router image without NetworkManager and systemd: listed per job in
  the drop-in plan, section 6.5.
- The DD-WRT items not planned, each with its reason: the drop-in plan,
  section 8.

## Sources

- DD-WRT's settings and their two forms: [docs/dropin/dd-wrt.md](../dropin/dd-wrt.md),
  section 10 (with its sources N1 to N6 and B1 to B5).
- The importer: `packages/router/src/dropin/` (`nvram.rs` reads both forms,
  `dd_wrt.rs` maps names onto jobs' forms).
- Children's page on what flashing is: [docs/learn/flashing.md](../learn/flashing.md).
