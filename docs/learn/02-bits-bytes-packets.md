# Lesson 2: Bits, bytes and packets

You will learn: what computers really send to each other (bits and bytes), how
bytes are written in hexadecimal, why messages are cut into packets, what a
packet's header is, how big a packet may be, and one real packet you can count byte
by byte.

## The story

Imagine you and a friend at the other end of a long garden, with a torch each. You
agree: torch on means 1, torch off means 0. Blink, blink, dark, blink... you can
send any message, one tiny on-or-off at a time, if you both agree what the patterns
mean. Every computer network works like that. Down a cable it is electricity
(on, off), in a glass fibre it is light, in the air it is radio waves. Underneath
everything are just ones and zeros.

One on-or-off is far too small to say much, so they are grouped: eight in a row
make one **byte**, enough to write one letter like `A` or a number from 0 to 255.

Now imagine you want to send a whole book across the garden. You would not send it
as one enormous blink that lasts an hour: if one blink is missed, you would have
to start again, and nobody else could use the torch meanwhile. So you cut the book
into pages, and send them one by one. Each page gets a small label on top: who it
is for, who it is from, which page number it is. Networks do exactly this. The
pages are **packets**, and the label on top is the **header**.

## The real words

- A **bit** (binary digit) is one 0 or 1.
- A **byte** (expert: **octet**) is 8 bits. It can hold 2 x 2 x 2 x 2 x 2 x 2 x 2 x 2
  = 256 different patterns: the numbers 0 to 255.
- **Hexadecimal** (hex for short) writes numbers with 16 digits: `0` to `9`, then
  `a` to `f` for ten to fifteen. One byte is always exactly two hex digits: `00` is
  0, `0d` is 13, `ff` is 255. Network addresses are often written in hex, so you
  will see it a lot.
- A **packet** is one piece of a message, with its own header. The internet's
  packets follow the Internet Protocol (expert: **IP packet**).
- The **header** is the label at the front of a packet: where it is going, where it
  came from, how long it is, and more. After the header comes the **payload**: the
  actual piece of the message.
- On a cable or on Wi-Fi, each packet travels inside a **frame**: one more envelope,
  with the hardware addresses of the two devices at each end of that one link.
- The **largest packet** (expert: **MTU**, maximum transmission unit) is the biggest
  packet a link can carry in one go. On Ethernet cables it is 1500 bytes. With a
  login on the cable (PPPoE, lesson 3) it is 1492. IPv6 needs every link to carry at
  least 1280.
- Speeds are counted in **bits per second**, but sizes in **bytes**. So a line of
  100 megabits per second (Mbit/s) moves at most 12.5 megabytes (MB) each second.
- A **wake-up packet** (expert: Wake-on-LAN **magic packet**) is a special packet
  that makes a sleeping computer start: six bytes `ff`, then the computer's hardware
  address sixteen times.

## A picture: one packet in its frame

```text
  one frame on the cable
  +----------------+------------------+----------------+-------------------+---------+
  | frame header   | IP header        | UDP header     | payload           | check   |
  | 14 bytes:      | 20 bytes:        | 8 bytes:       | the message       | 4 bytes |
  | to/from        | to/from address, | to/from door   | (here: 102 bytes  |         |
  | hardware addr. | length, ...      | (port) numbers | of wake-up packet)|         |
  +----------------+------------------+----------------+-------------------+---------+
                   |<---- the IP packet: at most 1500 bytes (the MTU) ---->|
```

Each layer puts its own label on the outside, like envelopes inside envelopes. The
router reads the IP header to decide where the packet goes next; the frame is
taken off and a new one put on at every link.

## How it really works

- An IPv4 header is at least 20 bytes. It holds the sender's and receiver's IP
  addresses (4 bytes each), the packet's total length, a time to live (lesson 17),
  and which kind of message is inside (TCP, UDP, ICMP).
- Inside the IP packet sits a **TCP** or **UDP** part, with its own header: UDP's is
  8 bytes, TCP's at least 20. Their headers hold the **ports**, the door numbers
  you will meet in lesson 9.
- A cable adds more bytes the packet never sees: on Ethernet, the frame's header,
  its checksum, a short starting pattern (the preamble) and a gap between frames
  come to 38 bytes per packet. wick's traffic shaping counts exactly these 38 bytes
  when it works out how full the line is (lesson 14).
- If a packet is bigger than the next link's largest packet, it cannot go through
  whole. The router either cuts it up (only in IPv4, and only if allowed) or sends
  back an error, "packet too big", so the sender makes smaller ones. That is why the
  firewall must never block those error messages (lesson 10).

## Try it in the lab

Start the lab (see the [course map](README.md)) and open <http://127.0.0.1:8199/>.

1. Open **Devices** (<http://127.0.0.1:8199/c/devices>). The **hardware address**
   column shows each device's address as six bytes in hex, joined by colons:
   `02:00:00:00:00:0d` for the phone `pixel-9`, `00:00:5e:00:53:01` for the
   printer. Count them: six pairs of hex digits, six bytes, 48 bits.
   <!-- lab: devices -->
2. Open **Usage** (<http://127.0.0.1:8199/c/usage>). "Each connection, since it came
   up" counts the bytes each connection received and sent. The uplink
   `wlx020000000a90` received **750.4 MB** and sent **76.4 MB**: on the uplink,
   received is what the home downloaded. wick counts kB, MB and GB in thousands
   (1 kB = 1000 bytes), as network speeds do.
   <!-- lab: usage -->
3. Back on **Devices**, press **Wake** beside the printer (`00:00:5e:00:53:01`). The
   page says "One line was added to 'Wake these devices now' below". That is a
   **suggested line**: nothing has happened yet.
4. Scroll down and press **Check and show the plan**. The plan has one step:
   "Send a wake-up packet for 00:00:5e:00:53:01 to the home network (UDP port 9)",
   marked **low impact**: one packet cannot cut anyone off. Under "Runs, in this
   order" is the exact command, `/usr/local/bin/wickd wake 00:00:5e:00:53:01
   10.77.0.255`, and under "Undo, if needed": "(nothing to undo)". At the end it says
   **apply is off**: the lab never sends it.
   <!-- lab: devices | wake=00:00:5e:00:53:01 -->
5. Open **Uplink** (<http://127.0.0.1:8199/c/uplink>) and find the card **The port**.
   It says the largest packet (MTU) is a setting of the cable and PPPoE ways; the lab's
   uplink is a Wi-Fi, so this way has no such setting. Under **Settings** in the
   guide (**Learn**), "Largest packet (MTU)" says: 0 leaves it to the port (1500 on
   almost every Ethernet port), otherwise 1280 to 9000; with PPPoE, 1280 to 1492.
   <!-- lab: uplink -->

## Look at the code

The wake-up packet is built in
[`packages/router/src/programs/wickd.rs`](../../packages/router/src/programs/wickd.rs):

```rust
/// The magic packet's length: 6 + 16 x 6 bytes.
pub const MAGIC_PACKET_BYTES: usize = 6 + WAKE_REPEATS * 6;
```

A `const` is a value that never changes. `WAKE_REPEATS` is 16, so the packet is
6 + 16 x 6 = 102 bytes long. `usize` is Rust's kind of number for counting things.

```rust
/// Six bytes 0xFF, then the hardware address sixteen times.
pub fn magic_packet(mac: Mac) -> [u8; MAGIC_PACKET_BYTES] {
    let mut packet = [0xFF; MAGIC_PACKET_BYTES];
    for copy in 0..WAKE_REPEATS {
        let at = 6 + copy * 6;
        packet[at..at + 6].copy_from_slice(&mac.bytes());
    }
    packet
}
```

- `[u8; MAGIC_PACKET_BYTES]` is a row of 102 boxes, each holding one byte (`u8`: a
  number from 0 to 255).
- `[0xFF; MAGIC_PACKET_BYTES]` fills all 102 boxes with `0xFF`. In Rust, `0x` means
  "hex follows", so `0xFF` is 255: a byte with all eight bits on.
- `for copy in 0..WAKE_REPEATS` repeats 16 times, with `copy` counting 0, 1, 2 ... 15.
- `let at = 6 + copy * 6;` works out where this copy starts: after the first six
  bytes, every six bytes.
- `copy_from_slice(&mac.bytes())` writes the device's six hardware-address bytes
  into those six boxes. So the first six boxes stay `ff`, and the other 96 hold the
  address 16 times.

The file's test checks it with plain numbers:

```rust
        assert_eq!(packet.len(), 102);
        assert_eq!(&packet[..6], &[0xFF; 6]);
```

"The packet is 102 bytes long, and its first six bytes are all `0xFF`." The story,
the code and the test say the same thing.

## What wick cannot do

- wick does not let you change the largest packet on a Wi-Fi uplink; only the cable
  and PPPoE ways have the setting.
- The lab cannot really wake anything: it is observe mode, and the printer is a
  recording.

## Quiz

1. How many bits are in a byte, and what is the biggest number one byte can hold?
2. What is `0d` in hex as an ordinary number?
3. Why are long messages cut into packets?
4. How long is a wake-up packet, and what is in it?
5. A line is 80 Mbit/s. How many megabytes can it move in one second, at most?

## For grown-ups

- IPv4 header format and Total Length: RFC 791, section 3.1. IP over Ethernet and
  its 1500-byte MTU: RFC 894. The Ethernet frame: IEEE Std 802.3, clause 3.
- IPv6's 1280-byte minimum link MTU: RFC 8200, section 5. PPPoE's 1492: RFC 2516,
  section 7. Path MTU discovery: RFC 1191 (IPv4), RFC 8201 (IPv6).
- UDP's 8-byte header: RFC 768. TCP's header: RFC 9293, section 3.1.
- The magic packet: AMD's white paper "Magic Packet Technology" (1995); sent by
  wick as one UDP datagram to the directed broadcast address (RFC 919, RFC 922) on
  port 9, the discard port (RFC 863). Code and tests:
  `packages/router/src/programs/wickd.rs`. Ethernet's 38 bytes per frame as CAKE
  counts them: `ETHERNET_OVERHEAD` in
  `packages/router/src/jobs/traffic_shaping/cake.rs`.
- Byte amounts on the pages are powers of 1000 (`amount` in
  `packages/router/src/firewall.rs`).

## Answers

1. 8 bits; 255 (256 patterns, 0 to 255).
2. 13 (`0` sixteens and `d` = thirteen ones).
3. So a lost piece can be sent again alone, and so many devices can share the same
   link, taking turns piece by piece.
4. 102 bytes: six bytes `ff`, then the sleeping computer's hardware address (6
   bytes) sixteen times.
5. 10 MB (80 divided by 8), before any header bytes are taken off.
