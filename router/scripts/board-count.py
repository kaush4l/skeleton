#!/usr/bin/env python3
"""Count the work board, and fail when it does not add up.

Run it from anywhere, after every merge:

    python3 -I scripts/board-count.py

It reads three things, all under docs/board/:

    README.md        the columns: Owner, Doing, Testing, Ready, Backlog, Done, Won't do
    features.md      every feature a user can expect, each with a state and a tier
    issues/*.md      each department's tickets (a heading "### NET-1 . High . title")

It prints the round-metrics tables as Markdown, ready to paste into README.md, and
it exits with 1 (after printing every problem it found) when:

    - an id is on the board twice;
    - a ticket in an issue file has no row on the board;
    - a Ready ticket has no lane;
    - a row's severity, tier or size is not one of the board's words;
    - a row's severity differs from the one its issue file gives;
    - features.md names a ticket the board does not hold;
    - a feature has an unknown state or tier, or is partly or missing with no ticket.

Standard library only. It changes no file.
"""

import collections
import pathlib
import re
import sys

BOARD = pathlib.Path(__file__).resolve().parent.parent / "docs" / "board"

# The columns of the board, in the order a ticket moves through them.
COLUMNS = ["Owner", "Doing", "Testing", "Ready", "Backlog", "Done", "Won't do"]
# A ticket in one of these is still open work.
OPEN = ["Owner", "Backlog", "Ready", "Doing"]
# What the third cell of a ticket's row may say: a severity, or a feature's tier.
LEVELS = ["Critical", "High", "Medium", "Low", "T1", "T2", "T3"]
SIZES = ["S", "M", "L"]
# The states a feature may be in, in features.md.
STATES = ["built", "partly", "missing", "not planned", "out of reach"]

# One ticket id: NET-1, RQ-H3, BB-L10, P-L1, NW3-01, an architecture row such as O29,
# or one of a study's choices for the owner: Q1 (the space study), H1 (the hosting study).
ID = re.compile(r"^(?:[A-Z]+\d*-[A-Z]?\d+|[OQH]\d+)$")

# The owner's five named areas, as row numbers of features.md: (area, first row, last row).
NAMED_AREAS = [
    ("Sub networks", 3, 0, 999),
    ("Tailscale", 7, 20, 999),
    ("Ad block", 8, 0, 21),
    ("Relays (every kind)", 9, 0, 999),
    ("Monitoring and observability", 11, 0, 999),
]


def cells_of(line):
    """The cells of one Markdown table row, trimmed."""
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def read_board(path, problems):
    """Every ticket row of README.md: a list of dicts, one per id."""
    rows = []
    column = None
    in_id_table = False
    for line in path.read_text(encoding="utf-8").splitlines():
        heading = re.match(r"^## (.+)$", line)
        if heading:
            column = heading.group(1).strip() if heading.group(1).strip() in COLUMNS else None
            in_id_table = False
            continue
        if column is None or not line.startswith("|"):
            if not line.startswith("|"):
                in_id_table = False
            continue
        cells = cells_of(line)
        if cells[0] in ("id", "id or source"):
            in_id_table = True
            continue
        if set(cells[0]) <= set("-: ") or not in_id_table:
            continue
        ids = [part.strip() for part in cells[0].split(",")]
        if not all(ID.match(one) for one in ids):
            if column == "Done":
                # A finished need that never had an id: counted, not checked.
                rows.append({"id": None, "column": column, "level": "", "size": "", "lane": ""})
            else:
                problems.append(f"{column}: {cells[0]!r} is not an id")
            continue
        level = size = lane = ""
        if column in ("Doing", "Testing", "Ready", "Backlog"):
            if len(cells) != 7:
                problems.append(f"{column} {cells[0]}: {len(cells)} cells, not 7")
                continue
            level, size, lane = cells[2], cells[3], cells[4]
            if level not in LEVELS:
                problems.append(f"{cells[0]}: {level!r} is not a severity or a tier")
            if size not in SIZES:
                problems.append(f"{cells[0]}: size {size!r} is not S, M or L")
            if column == "Ready" and not lane:
                problems.append(f"{cells[0]} is Ready and has no lane")
        for one in ids:
            rows.append({"id": one, "column": column, "level": level, "size": size, "lane": lane})
    return rows


def read_issues(folder):
    """Every ticket the departments filed: {department: {id: severity}}."""
    filed = {}
    for path in sorted(folder.glob("*.md")):
        tickets = {}
        for line in path.read_text(encoding="utf-8").splitlines():
            heading = re.match(r"^### ([A-Z]+-\d+) · (\w+) · ", line)
            if heading:
                tickets[heading.group(1)] = heading.group(2)
        filed[path.stem] = tickets
    return filed


def read_features(path, problems):
    """Every row of the catalogue: its number, state, tier, tickets, and whether it repeats a row."""
    features = []
    areas = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        heading = re.match(r"^## (\d+)\. (.+)$", line)
        if heading:
            areas[int(heading.group(1))] = heading.group(2).strip()
        if not re.match(r"^\| \d+\.\d+ \|", line):
            continue
        cells = cells_of(line)
        if len(cells) != 7:
            problems.append(f"features {cells[0]}: {len(cells)} cells, not 7")
            continue
        number, feature, _others, where, tier, ticket, _note = cells
        found = re.search(r"\*\*(.+?)\*\*", where)
        state = found.group(1) if found else None
        tickets = [one for one in re.split(r"[,; ]+", ticket) if one]
        if state not in STATES:
            problems.append(f"features {number}: state {state!r}")
        if tier not in ("T1", "T2", "T3"):
            problems.append(f"features {number}: tier {tier!r}")
        if state in ("partly", "missing") and not tickets:
            problems.append(f"features {number}: {state} with no ticket")
        area, row = (int(part) for part in number.split("."))
        features.append(
            {"number": number, "area": area, "row": row, "state": state, "tier": tier,
             "tickets": tickets, "repeats": feature.startswith("= ")}
        )
    return features, areas


def where_from(ticket):
    """The group a ticket is counted under in "by where it came from"."""
    if re.match(r"^BB-[CHML]\d+$", ticket):
        return "research black box (BB-H1, BB-M1…)"
    if re.match(r"^O\d+$", ticket):
        return "architecture's open rows (O)"
    if re.match(r"^Q\d+$", ticket):
        return "the space study's choices (Q)"
    if re.match(r"^H\d+$", ticket):
        return "the hosting study's choices (H)"
    if ticket.startswith("P-"):
        return "P-E, P-L"
    if ticket.startswith("NW"):
        return "networking judges (NW)"
    return ticket.split("-")[0]


def table(header, lines):
    """One Markdown table as text."""
    out = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    out += ["| " + " | ".join(str(cell) for cell in line) + " |" for line in lines]
    return "\n".join(out)


def by_level(rows):
    """How many of the rows carry each level, then how many carry none, then all."""
    counted = collections.Counter(row["level"] for row in rows)
    return [counted[level] for level in LEVELS] + [counted[""], len(rows)]


def by_state(features):
    counted = collections.Counter(feature["state"] for feature in features)
    return [counted[state] for state in STATES] + [len(features)]


def main():
    problems = []
    rows = read_board(BOARD / "README.md", problems)
    filed = read_issues(BOARD / "issues")
    features, areas = read_features(BOARD / "features.md", problems)

    with_id = [row for row in rows if row["id"]]
    seen = collections.Counter(row["id"] for row in with_id)
    for ticket, times in sorted(seen.items()):
        if times > 1:
            problems.append(f"{ticket} is on the board {times} times")
    on_board = {row["id"]: row for row in with_id}

    for department, tickets in filed.items():
        for ticket, severity in tickets.items():
            if ticket not in on_board:
                problems.append(f"{ticket} is in issues/{department}.md and has no row on the board")
            elif on_board[ticket]["level"] and on_board[ticket]["level"] != severity:
                problems.append(f"{ticket}: the board says {on_board[ticket]['level']}, its issue file says {severity}")

    for feature in features:
        for ticket in feature["tickets"]:
            if ticket not in on_board:
                problems.append(f"features {feature['number']} names {ticket}, which has no row on the board")

    # The tables.
    level_header = ["Critical", "High", "Medium", "Low", "T1", "T2", "T3", "No level", "All"]
    print("### Tickets by column\n")
    lines = [[column] + by_level([row for row in rows if row["column"] == column]) for column in COLUMNS]
    lines.append(["**Open** (Owner, Backlog, Ready, Doing)"] + by_level([row for row in rows if row["column"] in OPEN]))
    print(table(["Column"] + level_header, lines))

    print("\n### Open tickets by where they came from\n")
    groups = collections.defaultdict(list)
    for row in with_id:
        if row["column"] in OPEN:
            groups[where_from(row["id"])].append(row)
    lines = [[f"`{name}`"] + by_level(groups[name]) for name in sorted(groups, key=lambda name: (-len(groups[name]), name))]
    print(table(["From"] + level_header, lines))

    print("\n### This round's departments\n")
    lines = []
    for department, tickets in filed.items():
        severities = collections.Counter(tickets.values())
        places = collections.Counter(on_board[ticket]["column"] for ticket in tickets if ticket in on_board)
        lines.append(
            [department, len(tickets)]
            + [severities[level] for level in ("Critical", "High", "Medium", "Low")]
            + [places[column] for column in ("Done", "Testing", "Doing", "Ready", "Backlog", "Won't do")]
        )
    totals = [sum(line[index] for line in lines) for index in range(1, 12)]
    lines.append(["**All**"] + totals)
    print(table(["Department", "Filed", "Critical", "High", "Medium", "Low", "Done", "Testing", "Doing", "Ready", "Backlog", "Won't do"], lines))

    once = [feature for feature in features if not feature["repeats"]]
    state_header = ["built", "partly", "missing", "not planned", "out of reach", "All"]
    print(f"\n### Features: {len(features)} rows, {len(once)} features counted once\n")
    lines = [[f"{area}. {areas[area]}"] + by_state([f for f in once if f["area"] == area]) for area in sorted(areas)]
    lines.append(["**All**"] + by_state(once))
    print(table(["Area"] + state_header, lines))
    print()
    lines = [[tier] + by_state([f for f in once if f["tier"] == tier]) for tier in ("T1", "T2", "T3")]
    print(table(["Tier"] + state_header, lines))
    print("\nThe five named areas, every row of the area (repeats included):\n")
    lines = []
    for name, area, first, last in NAMED_AREAS:
        lines.append([name] + by_state([f for f in features if f["area"] == area and first <= f["row"] <= last]))
    print(table(["Named area"] + state_header, lines))

    if problems:
        print(f"\n{len(problems)} problem(s):", file=sys.stderr)
        for problem in problems:
            print("  " + problem, file=sys.stderr)
        return 1
    print("\nNo problems: every id is on the board once, every filed ticket has a row, every Ready ticket has a lane.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
