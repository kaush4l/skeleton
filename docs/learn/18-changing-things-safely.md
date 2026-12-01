# Lesson 18: How wick changes things safely

You will learn: the six stages every change goes through (look, choose, check, plan,
apply, keep or undo), why a change you do not keep undoes itself, how the router
knows how risky a step is, how one program hands a job to another, how changes can
happen by the clock, and how an AI helper uses the same path.

## The story

Have you ever changed the screen size on a computer? The screen goes black for a
moment, comes back, and a box asks: "Keep these display settings? Going back in 15
seconds." If the new setting made the screen unreadable, you cannot click "Keep",
and after 15 seconds the computer puts the old setting back by itself. You can never
get stuck with a screen you cannot see.

Changing a router is like that, but bigger. Change the Wi-Fi password while you are
on the Wi-Fi, and you are thrown off. Change the router's address while you are
using its page, and the page is gone. Change the firewall wrongly, and maybe nobody
can reach the router at all. So wick-router does every change the careful way, the
same way every time, on every page. Each of these six steps is a **stage**:

1. **Look** at what the router is doing right now.
2. **Choose** what you want, in the form. Nothing happens yet.
3. **Check** your choice for problems, and say them in plain words.
4. **Plan**: write down every step, with the exact commands and how to undo each one.
5. **Apply**: do the steps in order, keeping a copy of everything first.
6. **Keep or undo**: you have 90 seconds to press **Keep**. If you do not (perhaps
   because the change cut you off and you cannot), everything is put back, newest
   step first.

## The real words

**The parts.** A **job** is one thing a router does (in the code, the job together
with its ways and settings is a **concept**). A **way** is one program that can do a
job: the Wi-Fi can be run by hostapd or by NetworkManager's hotspot. Each way gives
one **trade-off** line saying why to pick it, cost included. A way can have **way
settings** only it uses (hostapd's bridge name), **way facts** only it reads from
the machine, and numbers only it is tuned by: each is a **way parameter** (how many
devices hostapd lets join). A way lists each **need** (a program it must have, with how to install
it); a way that is installed but cannot work on this machine **can run here** = no.

**The promise.** Every way writes a **declaration** at the top of its file: what it
may read, what it may change, and how much harm each change could do. One line of it
is an **allowance**: a program with the exact shape of its words (`iw dev * station
dump`) or a file path. A change it may make is a **rated change**: an allowance with
its impact and what it does to people. Anything a way did not declare is refused,
twice: by core, and again by the machine.

**Look.** One **look** is one read-only question for the machine: a program to run
or a file to read. The machine's **answers** are turned into what the router is
doing now (**seen**), which is never stored. On a first start, a job with no settings
file takes what it sees as its settings: it is said to **adopt** what runs, so
nothing changes until you change it.

**Choose.** Your **settings** are what you want for one job, stored as a file only
when you keep a change. A **parameter** is a named number that tunes a job (with a
unit, a default and a range); the values you chose for them are the **tuning**. A
**request** is a switch that asks for one action in this plan only (fetch the lists
now, restart now) and is never stored, so nothing repeats it by itself.

**Check.** A **problem** is a plain sentence saying why your settings cannot be
applied ("The pool must leave out the router's own address 10.77.0.1."). A plan
with problems cannot run.

**Plan.** The reply to your changes is a **proposal**: problems, or a **plan**. A
plan is a list of **steps**. Each step has a sentence, the exact commands (each
**command** is a program and its list of words, never a shell line), the commands
that undo it, a
**notice** (what people will notice while it runs) and an **impact**: **low** (it
cannot cut anyone off or open the router up, whatever its value) or **high** (it
could). The top of a plan page, **what changes**, shows each setting from old to new
and each file's lines taken out and added, with secrets hidden.

**Apply and keep.** Only one change at a time is **in flight**. The **keeper** is a
small set of rules in core that knows where it stands (its **keep state**: quiet,
applying, waiting for Keep, undoing). Before each command runs, a **pending record**
of how to undo it is written to disk, so even a crash is undone at the next start.
**Keep** saves your settings; **undo** puts files back and runs the undo commands,
newest first.

**Who and where.** The **actor** is who asked: the owner, an AI agent, a schedule the
owner approved, or wickd at boot. The **mode** is `observe` (look and plan only; the
default, and what the lab uses) or `apply`. Every event is written in the
**journal**, one line each, never with a secret. The **lifecycle view** is the page
"How a change happens" (`/lifecycle`), which shows every stage and the code behind
it.

## A picture: the keeper

This drawing is copied from the comment at the top of
[`core/src/keep.rs`](../../core/src/keep.rs):

```text
 Quiet ──Apply──> Applying ──Applied──> Waiting ──Keep (in time)──> Quiet
   ^                 │                     │
   └──ApplyFailed────┘                     ├──Undo / Tick past deadline / Keep too late──> Undoing
   └──────────────────────Undone───────────────────────────────────────────────────────────┘
```

Read it like a board game. You start on **Quiet**. **Apply** moves you to
**Applying**. If a step fails, everything done so far is undone and you are back on
Quiet. If all steps work, you move to **Waiting**. From there, only **Keep** (in
time) leads straight back to Quiet. Pressing **Undo**, or the clock running out, or
pressing Keep too late, all lead to **Undoing**, and from there back to Quiet.

## Ways change hands

Sometimes you want another program to do a job: the address pool run by a dnsmasq
of its own instead of NetworkManager's. That move is a **handover**: one plan whose
first steps belong to the **old way** (stop) and whose next steps belong to the **new
way** (start), each step running under its own way's declaration (together: **old way / new
way**, the two ways of a handover). Without Keep, the
whole handover is undone. A way the job can be handed to is a **way beside**; one
that is installed but cannot take the job over is **not offered here**, with the
reason. When something about the way needs you (the settings name a way that is not
the one running, say), the page's first sentence is a **way note**.

## By the clock

The **schedules** job keeps a **timetable**: one line per timed change, like

```text
night-hide daily 23:00-07:00 wireless-network hidden=on/off
```

"Every day at 23:00 hide the Wi-Fi name; at 07:00 show it again." A line with one
time is a one-shot change: `sunday-restart sun 04:00 system reboot=on` restarts the
router every Sunday at 04:00 (a periodic reboot). Older router software does the same
with a crontab line, OpenWrt's wifischedule, or DD-WRT's Keep Alive. When you keep the
timetable, each line gets a **schedule approval**: the commands its plans will run,
their highest impact, and for each file a **content hash** (a short fingerprint of
exactly what will be written). At the line's time, a systemd timer leaves an empty
**due note**; wickd picks it up, makes the plan again, and runs it only if it fits
the approval, and only once the clock has been set from the internet. If the plan
would be different, nothing runs, and you are told.

## After a restart

The kernel forgets some things when the router restarts (firewall tables, queues,
road rules). **Put back at boot** is `wickd apply-kept`: before the network comes up
it loads the firewall tables from their kept files; once the network is up it
plans and applies the rest from your kept settings, as "wickd at boot". A job whose
settings file cannot be read is **left out at boot**, journaled, and the rest go on.
What a job asks of wickd beyond the six stages (being put back at boot, a card of
facts, an action after Keep) is **wickd's part**, written in the job's own
declaration.

## Try it in the lab

1. Open <http://127.0.0.1:8199/lifecycle>, "How a change happens". Six cards, one per
   stage. Each row says which part does the work, the function, and the file: for
   example under **5. Apply**, `Keeper::handle: Apply, then Applied or ApplyFailed`
   in `core/src/keep.rs`. Lower down, **Time to press Keep** is the server parameter
   `keep_window_seconds`.
2. Open <http://127.0.0.1:8199/c/wireless-network> and scroll to the bottom. **What
   this page may read and change on the machine** is the hostapd way's declaration.
   **What was read just now to draw this page** lists every look and its answer
   (two say "The simulated board has no recording of" a `hostapd_cli` question: the
   page says so rather than guess).
3. In the form, set **Hide the network name** to on and press **Check and show the
   plan**. Read the plan page from the top:
   - **What changes**: the row "Hide the network name", off now and on after Apply;
     and in `/etc/hostapd/wlp3s0.conf` the line `- ignore_broadcast_ssid=0` taken out and
     `+ ignore_broadcast_ssid=1` added.
   - **Step 1**: "Write the new Wi-Fi settings to /etc/hostapd/wlp3s0.conf and restart
     the access point", with a **high impact** badge.
   - **You will notice**: "Wi-Fi devices drop for about 5 s while the access point
     restarts. ... If you are on this Wi-Fi, join again and press Keep before the
     time runs out, or everything goes back."
   - **Runs, in this order**: the whole file, then `systemctl restart
     hostapd@wlp3s0.service`. **Undo, if needed**: put back the old file, restart
     again.
   - At the very end: **apply is off**. The lab is in observe mode.
   <!-- lab: wireless-network | hidden=on -->
4. Make a problem on purpose: on **Address pool**, set the first address to
   `10.77.0.1` and the last to `10.77.0.50`. The page says "Problems: nothing was
   planned", keeps what you typed, and puts "The pool must leave out the router's own
   address 10.77.0.1." under the setting.
   <!-- lab: address-pool | first=10.77.0.1 | last=10.77.0.50 -->
5. Make a low-impact plan: on **System**, set the router's name to `wick-lab`. The
   step is "Rename the router from wick-board to wick-lab", **low impact**, and its
   undo is `hostnamectl set-hostname wick-board`.
   <!-- lab: system | hostname=wick-lab -->
6. Make a handover: on **Address pool**, open **Advanced details**, choose **Way**:
   "dnsmasq of its own", give the first address `10.77.0.100`, the last
   `10.77.0.199` and a lease of `3600`, and check the plan. Step 1 starts with "Old
   way (NetworkManager shared mode (dnsmasq))", step 2 with "New way (dnsmasq of its
   own)", and the notice promises "devices keep their addresses".
   <!-- lab: address-pool | way=dnsmasq | first=10.77.0.100 | last=10.77.0.199 | lease_seconds=3600 -->
7. Make a timetable: on **Schedules**, write the line
   `night-hide daily 23:00-07:00 wireless-network hidden=on/off`. The plan writes two
   timers, one with `OnCalendar=*-*-* 23:00:00` and one with
   `OnCalendar=*-*-* 07:00:00`, then starts them.
   <!-- lab: schedules | entries=night-hide daily 23:00-07:00 wireless-network hidden=on/off -->
8. On the **status page**, "Waiting for you" lists changes waiting for Keep and
   agents' plans waiting for your approval (none in the lab), and "Recent changes"
   shows the journal's newest lines, such as "first start: 29 jobs adopted from the
   machine".
9. For the brave: an AI agent uses the same stages through the **MCP** endpoint. The
   project's README shows how to ask it with `curl`; in the lab, `tools/list` answers
   with seven tools: `look`, `check`, `propose`, `import_dd_wrt`, `apply`, `keep`,
   `undo`.

## Look at the code

How long you have to press Keep is a named parameter in
[`core/src/keep.rs`](../../core/src/keep.rs):

```rust
pub const KEEP_WINDOW: Parameter = Parameter {
    key: "keep_window_seconds",
    label: "Time to press Keep",
    help: "After Apply, how long the owner has to press Keep before every step is undone. Long enough to rejoin a Wi-Fi network that just changed.",
    unit: "seconds",
    default: 90,
    min: 30,
    max: 600,
};
```

Every tunable number in wick looks like this: a key, a plain label, a sentence of
help, a unit, a default and the smallest and largest value allowed. There are no
"magic numbers" hidden in the logic.

A step, in [`core/src/plan.rs`](../../core/src/plan.rs):

```rust
pub struct Step {
    /// One plain sentence: "Restart the access point with the new channel".
    pub says: String,
    /// Run in order. If one fails, the step and every step before it are undone.
    pub commands: Vec<Command>,
    /// Run in order to undo this step, after the applier has put back any
    /// file this step overwrote.
    pub undo: Vec<Command>,
    /// What a person will notice while it runs, if anything.
    pub notice: Option<String>,
    /// How much harm it could do. Set by core from the way's declaration
    /// when the plan becomes a proposal (`Proposal::from_way`); high until
    /// then. A way cannot set it.
    pub(crate) impact: Impact,
```

- A `struct` is a box with named compartments: `says`, `commands`, `undo`,
  `notice`, `impact`.
- `Option<String>` means "maybe a sentence, maybe nothing".
- `pub(crate)` on `impact` means only core may fill it in. A way cannot call its own
  step "low impact": core works it out from the way's declaration. That is what makes
  the badge on the plan page trustworthy.

And here is part of that declaration, for the hostapd way, in
[`packages/router/src/jobs/wireless_network/hostapd.rs`](../../packages/router/src/jobs/wireless_network/hostapd.rs):

```rust
    changes: &[
        Change::high(Allow::File { path: "/etc/hostapd/*.conf" }, "sets the radio, the network names and their security"),
```

`Change::high` rates writing hostapd's file as high impact, and says in words what
it does to people. Every plan step that writes that file is therefore high impact.

## What wick does not do

- It never runs a shell line, and it never takes a raw crontab line: a timetable line
  can only change a job's settings through that job's own checks.
- Some steps cannot be undone (installing an update, restarting the router); their
  plans say so plainly.
- An agent may apply low-impact plans by itself only if the owner allows it; a plan
  with any high-impact step waits on the page for the owner's approval (lesson 16).

## Quiz

1. Name the six stages in order.
2. You apply a new Wi-Fi password while you are on the Wi-Fi, your laptop cannot
   rejoin, and you never press Keep. What happens, and after how long (by default)?
3. Who decides whether a step is high or low impact: the way that wrote the step, or
   core? Why does that matter?
4. What is a handover?
5. A timetable line's plan at 23:00 would write a file different from the one
   approved. What does wickd do?

## For grown-ups

- Apply-with-rollback is the model of OpenWrt's: rpcd's ubus `uci apply` with
  `rollback`, then `uci confirm`; LuCI asks for a 90 s window, never shorter. See
  `docs/research/networking-sources.md`, section 18.
- The stages and the code behind each: `docs/lifecycle.md` and `server/src/places.rs`
  (one list, tested against both). Decisions: `docs/architecture.md` (A67 handover,
  A49 schedule approvals with content binding, A29 and A63 put back at boot).
- Journal integrity: each line ends with a keyed BLAKE2b-256 hash chained to the
  line before (`docs/standard.md` E-10; RFC 7693 section 2.5 for keyed BLAKE2).
  Scheduled runs and lines that did not run are journaled (E-09).
- Timers: systemd.timer(5), `OnCalendar=` (systemd.time(7), calendar events).
- Agents: Model Context Protocol, revision 2026-07-28 (see the project README for
  the headers); seven tools, scoped tokens (`read`, `plan`, `apply`): GLOSSARY.md,
  the **MCP** row.
- The guide's own introduction: `docs/manual/00-how-to-read.md`.

## Answers

1. Look, choose, check, plan, apply, keep (or undo).
2. Everything is undone, newest step first, and the old password comes back. The keep
   window is 90 seconds unless the owner changed it (30 to 600 allowed).
3. Core, from the way's declaration. A way cannot mark its own step as harmless, so
   the impact badge can be trusted.
4. One plan that moves a job from one way (program) to another: the old way's stop
   steps, then the new way's start steps, undone as a whole without Keep.
5. It does not run it. It journals that the line did not run and tells the owner.
