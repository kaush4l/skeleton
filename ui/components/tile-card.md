One thing the Dashboard watches, as a card tinted in the colour of how it
stands: its name, its icon and line, its state in words, its bar in the
same colour, and, opened in place, the numbers behind it and the page it
leads to. Exactly one of the four cards shows: the one whose value holds
the name. One tile's details are open at a time.

## object
- tile

## elements
- card.success: {good}
  - row
    - icon.success: {icon}
    - label: {line}
  - tag.success.small: {state}
  - progress.success: {level}
  - collapsible: Details
    - group: tiles
    - label: {details}
    - button.quiet.small: {opens}
      - call: set-preferences
        - page: {page}
- card.warning: {attention}
  - row
    - icon.warning: {icon}
    - label: {line}
  - tag.warning.small: {state}
  - progress.warning: {level}
  - collapsible: Details
    - group: tiles
    - label: {details}
    - button.quiet.small: {opens}
      - call: set-preferences
        - page: {page}
- card.danger: {trouble}
  - row
    - icon.danger: {icon}
    - label: {line}
  - tag.danger.small: {state}
  - progress.danger: {level}
  - collapsible: Details
    - group: tiles
    - label: {details}
    - button.quiet.small: {opens}
      - call: set-preferences
        - page: {page}
- card.quiet: {quiet}
  - row
    - icon.quiet: {icon}
    - label: {line}
  - tag.quiet.small: {state}
  - progress.quiet: {level}
  - collapsible: Details
    - group: tiles
    - label: {details}
    - button.quiet.small: {opens}
      - call: set-preferences
        - page: {page}
