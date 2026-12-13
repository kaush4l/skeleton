A change the router worked out: what it does, and the buttons for its
stage. Applying asks first; a change applied waits to be kept, and undoes
itself when nobody keeps it.

## object
- plan

## elements
- card: {title}
  - label: {says}
    - secondary: {stage}
  - alert.warning: {high}
  - row
    - dialog: {apply}
      - title: Apply this change?
      - label: {says}
      - label: It runs now. Then you have a few minutes to check the house still works and keep it; if nobody keeps it, the router puts everything back.
      - button: Apply
        - call: apply-plan
          - plan: {id}
    - button.quiet: {apply}
      - call: decline-plan
        - plan: {id}
    - button: {keep}
      - call: keep-change
    - button.danger: {undo}
      - call: undo-change
