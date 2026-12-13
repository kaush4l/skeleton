The main page.

## content
- label: Projects
- project-card: {data.projects}
  - empty: No projects yet
- dialog: Add a project
  - title: A project
  - form
    - field: Title
      - input: What it is called
        - called: title
    - field: About
      - input: What it is
        - called: about
    - field: Uses
      - input: Rust, GPUI
        - called: uses
  - button: Add
    - call: save-data
      - place: projects
      - values
        - title: {typed.title}
        - about: {typed.about}
        - uses: {typed.uses}

## end
- app-card: {data.app}
