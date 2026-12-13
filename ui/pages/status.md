The router's Status, as its own Status page told it: the one line, each
part in its colour, the problems of the last day, then the readings
behind them: the internet's speed, answer time and signal, the health
checks, and the router's own work and temperature. The Dashboard's
cards that have no page of their own lead here.

## content
- label: Status
  - secondary: live from the router, read again every 2 s
- verdict-banner: {data.verdict}
- row
  - verdict-chip: {data.verdict-parts}
- label: Problems in the last day
- incident-row: {data.incidents}
  - empty: No problem in the last day
- label: Internet
- row
  - tile-card: {data.tiles}
    - only: group internet
- label: Router
- row
  - tile-card: {data.tiles}
    - only: group router

## end
- link-card: {data.link}

## footer
- reading-line: {data.readings}
