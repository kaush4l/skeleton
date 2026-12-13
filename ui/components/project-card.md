One project: its name, what it is, and what it uses.

## object
- project

## elements
- card: {title}
  - label: {about}
  - row
    - tag.quiet.small: {uses}
  - row
    - dialog: Edit
      - title: Edit the project
      - form
        - field: Title
          - input: What it is called
            - called: title
            - starts: {title}
        - field: About
          - input: What it is
            - called: about
            - starts: {about}
        - field: Uses
          - input: Rust, GPUI
            - called: uses
            - starts: {uses}
      - button: Save
        - call: save-data
          - place: projects
          - id: {id}
          - values
            - title: {typed.title}
            - about: {typed.about}
            - uses: {typed.uses}
    - dialog: Remove
      - title: Remove this project?
      - label: {title}
      - button.danger: Remove
        - call: save-data
          - place: projects
          - id: {id}
