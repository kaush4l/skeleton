# Builder record: b6-shared (ad block and names once the home network is routed; the Status tiles)

Branch `dev/b6-shared`, from `dev/firmware` at `3c74d92`; `dev/firmware` merged once
(`e273e1e`, the Wi-Fi lane). Port 8286, simulated machine only, settings under
`scratchpad/board/machine2/b6/`; every server started was stopped by its PID.

## Tickets

| id | state | the test | commit | what changed |
|---|---|---|---|---|
| UI-35 (High) | fixed | `simulated::showcase_tests::with_the_home_network_routed_ad_block_still_blocks` | `f742dea` | the pool's own dnsmasq, when it answers names, reads wick's names folder (`hostsdir=`); the blocklist plans against it when the home network is routed (`SharedHome::answered_by_pool`); wildcard lists and counting are refused there, with the reason |
| UI-31 | fixed | `simulated::showcase_tests::after_leaving_shared_mode_the_step_left_is_to_plan_the_address_pool_again` | `f742dea` | the routed way reads the pool's configuration (`dnsmasq::lends_only`); the home network's `next_step` names the step; Keep says "Kept: one more step"; Status lists every job's step left under "Waiting for you" |
| UI-32 | fixed | `pages::tests::on_the_showcase_the_status_page_draws_all_four_tiles` | `91bc6ea` | the uplink card leads with "connected"/"not connected", the devices card with "N connected now", so the four tiles are drawn |

Each test was seen failing first: UI-35 on the refusal, UI-31 on `next_step` being `None`, and
UI-32 on two tiles, `["Wi-Fi", "Waiting for you"]`.

## Walked on the lab (`--machine simulated --dev --mode apply`)

- **Before:** gatekeeper on, then pool "dnsmasq of its own", sharing "wick's own table" and home
  network "routed", each one Check, Apply and Keep (4 plans). The 5th step, Blocklist Check,
  was refused: "no shared dnsmasq to tell this to". The routed Keep said only "Kept", Status
  said "Waiting for you: nothing" and 2 tiles were drawn.
- **After: 8 plans, each one Check, Apply and Keep, with no step stopped:**
  1. Gatekeeper on.
  2. Address pool, "dnsmasq of its own" (no range typed, so NetworkManager's range).
  3. Address sharing, "wick's own table".
  4. Home network, "routed": Keep reads "Kept: one more step", and Status shows 4 tiles with
     "Waiting for you: 1" ("Home network: plan the Address pool once more …").
  5. Address pool, form sent as it is: its configuration answers names and reads wick's folder.
  6. Door forwarding, `game tcp 25565 10.77.0.150`.
  7. Blocklist, StevenBlack on (the fetch).
  8. Blocklist again (the build). The page then says "Shield on".

  One more Check, with OISD small chosen (a wildcard list), is refused with the reason.
  The door was walked on Door forwarding's own form; the Devices page's door action fills the
  same row.

## What changed in what the machine is asked

- The address pool's configuration, when it answers names, ends with
  `hostsdir=/etc/wick/dnsmasq/hosts.d`, and the step writes `/etc/wick/dnsmasq/hosts.d/wick-folder`
  first (the pool's declaration gains `dnsmasq::MAKE_HOSTS_DIR`). A configuration written by
  an older wickd that answers names is rewritten once, and the pool restarted (high impact),
  at its next plan. The handed-over configuration (`port=0`) is unchanged.
- The home network's routed way reads `/etc/wick-dnsmasq/<bridge>.conf` (`dnsmasq::READ_POOL_CONF`).

## Decisions to propose

- **P-1.** Whichever dnsmasq answers the home bridge reads wick's names folder: NetworkManager's
  through the drop-in, or the pool's own through `hostsdir=`. Files in that folder (local names,
  the blocklist's exact names) work in both modes. Lines of NetworkManager's drop-in
  (wildcards, the diary, name lookup's settings) work only in shared mode, and a plan that
  needs them on a routed bridge is refused, with the reason.
- **P-2.** Status's "Waiting for you" lists every job's `next_step`, as well as plans and agents.

## Glossary rows added

None.

## Needs from others

- **name lookup's owner:** on a routed bridge, its own settings (servers, DNSSEC, rebinding)
  still go to NetworkManager's drop-in, which nothing reads there (O25). The pool's
  configuration could take a `conf-file=` of name lookup's, as it now takes the names folder.

## Seen for other lanes or the architect

- The ticket also mentions an empty `<p class="muted"></p>` after the banners. It is not built
  here.
- A link from a Keep page's "one more step" to the page that takes it (`/c/address-pool`) needs
  `How::Kept` to carry a job id. Today the sentence names the page.

## The gate

`scripts/check.sh` exit 0 at `b128d46` (the last code commit, after the merge of
`dev/firmware` at `e273e1e`): fmt, clippy `-D warnings`, 2,281 tests passed, 0 failed; the
structure test passed, and so did the soak (8 clients, 65,859 answers, 0 broken, p99 41 ms).
cargo-deny and cargo-audit are not installed, so they were not checked. The board binary is
8,739,984 bytes (budget 12,000,000).
