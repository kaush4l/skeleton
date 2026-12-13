The family Dashboard: how the house's internet is, at a glance, read again
every two seconds. The banner says it in one line, each part in its own
colour, with the problems of the last day under it and what the colours
mean. Then the cards, in four groups: the internet, the home network,
privacy and the router, each card tinted by how it stands. A card's
details open in place, one at a time. The footer says how many readings
the router made for this update.

## content
- label: Dashboard
  - secondary: live from the router, read again every 2 s
- verdict-banner: {data.verdict}
- row
  - verdict-chip: {data.verdict-parts}
- incident-row: {data.incidents}
  - empty: No problem in the last day
- button.quiet.small: Every problem, on Status
  - call: set-preferences
    - page: status
- row
  - tag.success.small: OK
  - tag.warning.small: Needs a look
  - tag.danger.small: Problem
  - tag.quiet.small: Off or not known
- label: Internet
- row
  - tile-card: {data.tiles}
    - only: group internet
- label: Home network
- row
  - tile-card: {data.tiles}
    - only: group home
- collapsible: Who is online
  - device-row: {data.devices}
    - empty: No device is at home now
- label: Privacy
- row
  - tile-card: {data.tiles}
    - only: group privacy
- label: Router
- row
  - tile-card: {data.tiles}
    - only: group router

## end
- link-card: {data.link}
- mode-card: {data.mode}

## footer
- reading-line: {data.readings}
