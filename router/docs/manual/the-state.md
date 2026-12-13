# The state: what wick keeps, and why

Open **/state** to see everything this router keeps or reads to do its work, as tables. It is
the page for someone who wants to look under the hood: nothing on it changes anything.

## Three groups

- **What wickd keeps in memory**: lists wickd holds between requests, such as the plans waiting
  for Apply, the owner's logins and what the machine said lately. They are lost when wickd
  stops, and each has a number that bounds it (its cap).
- **What wick keeps on disk**: its own files (the journal and its key, the undo record,
  `wickd.json`, the certificate, each job's settings) and the files the ways write for the
  programs they drive. The page shows each file's size, never what it says.
- **What the machine holds**: tables the kernel and its programs keep, which wick only reads
  or changes through a plan: the addresses, the road map, the firewall, the devices on the
  Wi-Fi.

## How to read a table

Each row of the list says what one row of that table is, how many rows and bytes it holds now,
its cap, and which **steps** of a change write and read it (look, choose, check, plan, apply,
keep; or wickd's own start, its ticks, a request). "- (not counted)" means the number is not
known without reading something the list never reads. Open a table to see what every column
means, which jobs read and change it (each a link to the job's page), and its rows.

## Who sees what

- A column marked **personal** (a device's address, a login's address) is shown to you, the
  owner, only. An agent's token, through the API, gets such a table's count and no rows.
- A column marked **secret** (a key, a password's hash, the old contents the undo record keeps)
  is shown to nobody: you read "kept secret", so you know it exists.

## What it costs the router

The list asks the machine nothing. A table in memory or on disk asks nothing either. A table on
the machine asks its one question when you open it, or none when a look read it a moment ago;
the devices on the Wi-Fi ask one question for each access point. Nothing reloads by itself.

The same tables, with every column, cap and step, are in [the state document](../state.md),
made from the code. `/lifecycle` lists, under each stage, the tables it writes and reads.
