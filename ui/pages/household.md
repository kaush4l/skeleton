Who is in the house: every device with an address from the router, and
what the ad block turned away today.

## content
- label: Devices
  - secondary: every device with an address from the router
- device-row: {data.devices}
  - empty: No device yet
    - about: A phone or laptop that joins the Wi-Fi or a cable shows here.
- separator
- label: Turned away today
  - secondary: the names the ad block stopped most
- blocklist-row: {data.blocklist}
  - empty: Nothing turned away yet
    - about: With the ad block on and counting, the names it stops most show here.

## end
- verdict-banner: {data.verdict}
