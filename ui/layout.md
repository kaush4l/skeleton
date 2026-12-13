The frame every page sits in: how tall its rows are, how wide its columns,
how far the person may drag them, and whether a column floats over the
content. Sizes are px. Pages say only what goes in each region; this file
says how the regions behave, for every page at once.

The list of pages names the router's pages, in the order its own
Dashboard listed them; the skeleton's Gallery and Showcase stay pages (the
check draws them) but are not listed in this app.

A narrow window needs no rule of its own: these numbers decide. The content
keeps its `min`. When it cannot, the end column narrows towards its `min`,
then the start column does; when even that is short, the end column folds
into the content (after it), then the start column (before it). Inside, each
element fills the width it is given, and a row wraps what does not fit. A
row's `height` is its least: when what it holds wraps, it grows, and the
columns take what is left.

## header
- height: 44
- shows: themes, variations

## start
- width: 240
- shows: pages
- pages: home as Dashboard, status, control, household, plans, learn, dev as Developer
- min: 160
- max: 420
- resizable: yes

## content
- min: 320

## end
- width: 280
- min: 200
- max: 480
- resizable: yes

## footer
- height: 44
