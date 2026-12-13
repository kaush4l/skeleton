# How to read this manual

This manual has one chapter per router job. Each chapter is also built into
the program: open a job's page and choose **Learn** in the **On this page**
links under its title, and the same chapter is there. The `?` beside a
setting says in one sentence what it does, and its **More in the guide**
link goes to that setting's part of the chapter. This page, the list of
every chapter and the glossary are in the program too: **Guide** in the
header.

## How each chapter is laid out

Every chapter follows the same order, so you always know where to look.

1. A short story in plain words. You do not need to know anything about
   networks to follow it.
2. **How it really works**: the same job in expert words, with the names of
   the standards behind it.
3. **The ways**: the programs that can do the job, what each needs, what
   each reads and changes, and what each cannot do.
4. **What this page shows**: every part of the page, explained.
5. **What this job measures**: the numbers the job measures now (its
   metrics), each with its unit and where it is read from. A job that
   measures nothing yet says so, and names the numbers its page shows.
6. **Settings**: one heading for every setting on the page (and on every
   way's form, not only the way in use), with what it does, its expert name,
   its default, and (for numbers) its unit and range.
7. **Exactly what Apply does on the board**: the commands that run, how they
   are undone, and what you will notice.
8. **Safety notes**: what can go wrong, and what protects you.
9. **Sources**: the standards, manuals and source code behind the chapter's
   claims, with the section, so an expert can check each one.

## The words

- A **job** is one thing a router does: run the Wi-Fi, hand out addresses,
  keep a road map. Each job has one page. (The code holds each job, with its ways and settings, in a `Concept`.)
- A **way** is one program that can do a job. The Wi-Fi can be run by
  hostapd or by NetworkManager's hotspot. The page lists every way, says
  which one is in use, and what each one needs to be installed. One way
  does a job at a time: the one found running when wickd first started.
  Where two ways can hand the job over, the form has **Way** under
  **Advanced details**, and one plan moves the job (a handover: stop one
  program, start the other); the plan says what stops, what starts and
  what you will notice. Where they cannot, the form has no way choice.
- **Root** is the user allowed to change anything on a Linux machine.
  wickd, the program behind these pages, is not root: it runs as the user
  `wick`. When a way needs root's power (to read the firewall's rules, to
  write a file in `/etc`), a small **root helper** does that one thing for
  wickd, after checking it against that way's declaration (the list each
  page prints under "What this page may read and change on the machine").
  So where a chapter says a read "needs root", the helper does it.
- A **setting** is something you choose: a network name, a channel.
- A setting's **default** is the value wick uses when nothing on the machine
  says otherwise: the value in a fresh settings file. It is the same on every
  machine, and it is what the "Default" column of the concept index shows.
  **At the first start** (no settings file yet), wick first looks at what
  the machine already runs and adopts it, so a setting may start with
  another value on your router. Where the first start sets a setting
  differently from its default, the chapter says so under the setting's
  heading ("first start: ..."), and the concept index shows the value the
  first start gives on the recorded board beside the default.
- A **metric** is a number a job measures right now: how many devices
  joined, how many bytes went out, how loud the radio next door is. Each has
  a plain name, an expert term and a unit. A number the job could not read
  says "not known" and why, never a zero.
- A **parameter** is a number that tunes how a job behaves: how many devices
  may join at once, where a "strong" Wi-Fi signal starts. Parameters live
  under **Advanced details** on each page (the server's own are on "How a
  change happens"). Every parameter has a unit, a default and a range.
  Numbers that are facts, not choices (a country's channel list, the
  longest network name the Wi-Fi standard allows), are named constants in
  the code with a comment saying where they come from.
- A **plan** is the list of steps that would make the router match your
  settings. Nothing runs until you press Apply.
- **Impact** says how much harm a step could do if it were wrong. A
  **low-impact** step cannot cut anyone off or open the router up, whatever
  its value (dnsmasq re-reading its list of fixed addresses). A
  **high-impact** step could (changing the Wi-Fi password, restarting the
  radio or the home network, changing a road). The plan does not choose:
  each command a way may run is rated in its declaration (shown on the
  page), and a step is as risky as its riskiest command.

## The lifecycle

Every change, on every page, goes through the same six stages.

1. **Look.** The page reads what the router is doing right now. The page
   lists exactly what it read ("What was read just now").
2. **Choose.** You change settings in the form. Nothing runs yet.
3. **Check.** The page lists problems in plain words ("the pool's first
   address is outside the home network"). A plan with problems cannot run.
4. **Plan.** The page shows the steps: one sentence each, the exact
   commands, how each is undone, its impact, and what you will notice.
5. **Apply.** The steps run in order. Before a file is changed, a copy of
   the old one is kept. If any step fails, everything done so far is undone
   at once.
6. **Keep or undo.** You have the keep window (90 seconds unless changed; the server parameter
   `keep_window_seconds`) to press **Keep**. If you do not, every step is
   undone, newest first. This is what saves you when a change cuts you off:
   you cannot press Keep, so the router puts itself back.

The app has a page, **How a change happens**, that shows the same six stages
with the function and the file that does each one, and marks where a plan in
flight has got to.

## How to read a plan page

- **What changes** comes first: each setting with its value now and after
  Apply, then each file the plan writes, with the lines taken out (`-`) and
  added (`+`). Secrets show as `(hidden)`, before and after.
- Each step starts with a sentence: "Write the new Wi-Fi settings to
  /etc/hostapd/wlp3s0.conf and restart the access point".
- A badge says **high impact** or **low impact**.
- **You will notice** says what you will see while it runs ("Wi-Fi devices
  drop for about 5 s").
- **Runs, in this order** lists the exact commands. A command is a program
  and its words, never a shell line, so nothing you type can become a second
  command. A file that will be written is shown whole.
- **Undo, if needed** lists how the step is undone. Files are always put
  back first, then the undo commands run.
- Secrets, like the Wi-Fi password, are never shown. You see `(hidden)` in
  their place, in the plan, the journal and every page.

If something you typed has a problem, nothing is planned: the page comes
back with what you typed still in the form and each problem under its
setting.

If a change is undone without you asking (the keep window ran out, or the
router started again before Keep), the next page you open says which change,
when and why, once.

## Old menus

If you know DD-WRT or OpenWrt (LuCI), choose their layout at the top of any
page: the menu then follows that product's menu, in its order and with its
names, and settings show that product's name for them beside the plain one
("DD-WRT: WAN Connection Type"). An old page that held several jobs (DD-WRT's
Basic Setup) opens as one page with each job's part in the old order. The
old menu items wick-router does not do are not in the menu; one list, **Not
in wick-router**, at the end of the menu, gives each with its reason.

## Agents

An AI agent can use the same lifecycle through the router's MCP endpoint,
with the same checks and plans. It may apply low-impact plans itself. A plan
with any high-impact step waits on the page until you approve it, and then
gets the usual keep window to keep or undo.

## What is built, and what is not

The guide's front page (**Guide** in the header) counts the jobs and lists
every part of a job that is not built, read from the program itself each
time it is opened, so it stays true as jobs grow. An old menu item that
leads to a part that is not built lands on a **Not here** card on that
job's page, which says so and why, instead of nowhere. A part that waits
for another job says what it waits for ("needs a second network").
