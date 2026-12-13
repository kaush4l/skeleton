One thing the Dashboard watches (the way in, the Wi-Fi, the ad block...),
with its state in one line. Exactly one of good, attention, trouble and
quiet holds words, the tile's name: which one is its colour. The state
says it in words ("OK", "Needs a look", "Problem", "Off or not known"). The group says which part of the Dashboard it
sits in (internet, home, privacy, router), the icon what it is, the level
how full its bar is (0 to 100), the details what it shows opened, and page
the page of this app it opens, with the button's words in opens.

## values
- name: text
- line: text
- state: text
- good: text, optional
- attention: text, optional
- trouble: text, optional
- quiet: text, optional
- group: text
- icon: text
- level: text, optional
- details: list
- page: text, optional
- opens: text, optional

## place
- tiles
  - from: GET /api/live cards
