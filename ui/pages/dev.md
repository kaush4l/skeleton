For the developer: the router's jobs and the ways each can be done, and
the tools this app calls on the router.

## content
- label: Jobs
  - secondary: every job the router does, and the way it does it now
- job-card: {data.jobs}
  - empty: No job read yet
    - about: Connect to a router to read its jobs.

## end
- link-card: {data.link}
- card.outlined: Tools
  - description-list
    - entry: apply-plan
      - label: POST /api/plans/{plan}/apply
    - entry: decline-plan
      - label: POST /api/plans/{plan}/decline
    - entry: keep-change
      - label: POST /api/keep
    - entry: undo-change
      - label: POST /api/undo
    - entry: open-document
      - label: a file of the book, here
    - entry: connect-router
      - label: the router this app reads
- form
  - field: Router
    - input: http://127.0.0.1:8088
      - called: router
  - field: Connect
    - button: Read this router
      - call: connect-router
        - address: {typed.router}
