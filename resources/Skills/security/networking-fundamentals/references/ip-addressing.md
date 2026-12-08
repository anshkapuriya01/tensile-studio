# IP Addressing — IPv4, subnetting, special ranges, NAT, IPv6

All worked examples below were computed with `scripts/subnet.py`; rerun them to check.

---

## IPv4 structure (RFC 791)

- 32 bits, written as four decimal octets: `192.168.10.77` = `11000000.10101000.00001010.01001101`.
- Split into **network prefix** + **host part**. The prefix length (`/26`) or subnet mask
  (`255.255.255.192`) says how many leading bits are network bits.
- **Network address** = all host bits 0 (identifies the subnet, not assignable in normal subnets).
- **Broadcast address** = all host bits 1 (directed broadcast to the subnet).
- **Usable hosts** = 2^(32−prefix) − 2. Exceptions: **/31** has 2 usable addresses on point-to-point links (RFC 3021); **/32** is a single host route.
- **Wildcard mask** = inverted subnet mask (`0.0.0.63` for /26) — used in ACLs and OSPF network statements.

## Classful addressing (historical — replaced by CIDR in 1993)

| Class | First bits | First octet | Default mask | Purpose |
|---|---|---|---|---|
| A | 0 | 0–127 | /8 (255.0.0.0) | large networks (0 and 127 reserved) |
| B | 10 | 128–191 | /16 (255.255.0.0) | medium |
| C | 110 | 192–223 | /24 (255.255.255.0) | small |
| D | 1110 | 224–239 | — | multicast |
| E | 1111 | 240–255 | — | reserved/experimental |

Classes wasted space (a 300-host org needed a whole class B of 65,534 hosts).
**CIDR** (Classless Inter-Domain Routing, RFC 4632) allows any prefix length and
route aggregation. "Class C" today just colloquially means "/24".

## Subnetting method

1. Hosts needed → host bits `h` = smallest with 2^h − 2 ≥ hosts. Prefix = 32 − h.
2. **Block size** (increment) in the "interesting octet" = 256 − mask value in that octet.
3. Networks start at multiples of the block size; broadcast = next network − 1.

Magic numbers per octet: mask 128/192/224/240/248/252/254/255 → block 128/64/32/16/8/4/2/1.

### Worked example 1 — `192.168.10.77/26`
- /26 → mask 255.255.255.**192**, block = 256 − 192 = **64** in the 4th octet.
- Subnets: .0, .64, .128, .192 → 77 falls in **.64**.
- Network 192.168.10.64 · Broadcast 192.168.10.127 · Hosts .65–.126 · 62 usable · wildcard 0.0.0.63.

### Worked example 2 — `10.20.30.40/19`
- /19 → mask 255.255.**224**.0, block = 32 in the 3rd octet: 0, 32, 64… → 30 is in **0**.
- Network 10.20.0.0 · Broadcast 10.20.31.255 · Hosts 10.20.0.1–10.20.31.254 · 8,190 usable.

### Worked example 3 — `172.16.5.200/23`
- /23 → mask 255.255.**254**.0, block = 2 in the 3rd octet: 4, 6… → 5 is in **4**.
- Network 172.16.4.0 · Broadcast 172.16.5.255 · Hosts 172.16.4.1–172.16.5.254 · 510 usable.

### Worked example 4 — split `192.168.100.0/24` into 4 equal subnets
- 4 = 2² → borrow 2 bits → /26, 62 hosts each:
  `.0/26` (.1–.62, bc .63), `.64/26` (.65–.126, bc .127), `.128/26` (.129–.190, bc .191), `.192/26` (.193–.254, bc .255).
- 6 subnets would need 3 bits (2³ = 8 ≥ 6) → /27, 2 spare.

## VLSM (Variable-Length Subnet Masking)

Different subnet sizes inside one block, so you don't waste addresses. Allocate
**largest first**, each aligned to its own block size.

`192.168.1.0/24` for Sales 100, Eng 50, Ops 20, WAN link 2:

| Need | Size | Subnet | Hosts | Broadcast |
|---|---|---|---|---|
| Sales 100 | /25 (126) | 192.168.1.0/25 | .1–.126 | .127 |
| Eng 50 | /26 (62) | 192.168.1.128/26 | .129–.190 | .191 |
| Ops 20 | /27 (30) | 192.168.1.192/27 | .193–.222 | .223 |
| WAN 2 | /30 (2) | 192.168.1.224/30 | .225–.226 | .227 |

Used 228 of 256; 192.168.1.228–.255 free. (`subnet.py vlsm 192.168.1.0/24 --hosts Sales=100 Eng=50 Ops=20 WAN=2`)

## Supernetting / route summarisation

Combine contiguous prefixes into one shorter prefix to shrink routing tables:
`172.16.8.0/24 + .9.0/24 + .10.0/24 + .11.0/24` = **172.16.8.0/22** (the four share
the first 22 bits; 8 is a multiple of 4). Non-contiguous or misaligned sets can only
be covered by a larger prefix that includes extra space — `subnet.py supernet` tells you which.

## Special-purpose IPv4 ranges (IANA registry, RFC 6890)

| Range | Purpose | RFC |
|---|---|---|
| 0.0.0.0/8 | "this network" (0.0.0.0 = unspecified / any) | RFC 791, 1122 |
| 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 | private (not routed on the Internet) | RFC 1918 |
| 100.64.0.0/10 | shared address space for carrier-grade NAT | RFC 6598 |
| 127.0.0.0/8 | loopback (127.0.0.1) | RFC 1122 |
| 169.254.0.0/16 | link-local / APIPA (no DHCP); also cloud metadata 169.254.169.254 | RFC 3927 |
| 192.0.0.0/24 | IETF protocol assignments | RFC 6890 |
| 192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24 | documentation (TEST-NET-1/2/3) — use in examples | RFC 5737 |
| 198.18.0.0/15 | network benchmarking | RFC 2544 |
| 224.0.0.0/4 | multicast (224.0.0.0/24 local control: .1 all hosts, .251 mDNS) | RFC 5771 |
| 240.0.0.0/4 | reserved (former class E) | RFC 1112 |
| 255.255.255.255/32 | limited broadcast | RFC 919, 8190 |

Security note: SSRF filters must block private, loopback, link-local (metadata!),
CGNAT and IPv6 equivalents **after** DNS resolution. Python's `ipaddress.ip_address(x).is_global`
is a good single check.

## NAT and PAT (RFC 3022; behaviour RFC 4787)

- **Static NAT**: one private ↔ one public address (servers).
- **Dynamic NAT**: private hosts take addresses from a public pool.
- **PAT / NAPT / "NAT overload"**: many private hosts share one public IP; the router tracks
  `(private IP, private port) ↔ (public IP, public port)` in a translation table. This is home-router NAT.
- **Port forwarding / DNAT**: inbound public:port → private host:port.
- **CGNAT**: the ISP NATs you again (100.64/10) — inbound port forwarding impossible.
- NAT is **not a firewall**, though stateful NAT drops unsolicited inbound as a side effect. Breaks end-to-end
  (needs STUN/TURN/ICE for P2P, ALGs for FTP/SIP).

---

## IPv6 (RFC 8200; addressing RFC 4291; text format RFC 5952)

- 128 bits, eight groups of 16 bits in hex: `2001:0db8:0000:0000:0008:0800:200c:417a`.
- **Compression rules (RFC 5952):** drop leading zeros in each group (`0db8`→`db8`, `0008`→`8`);
  replace the **longest** run of two or more all-zero groups with `::` **once** (first run if tied);
  don't use `::` for a single zero group; lowercase hex. → `2001:db8::8:800:200c:417a`.
- Typical split: /48 per site, /64 per subnet (64-bit interface ID, required for SLAAC). No broadcast — uses multicast.

| Prefix | Type | RFC |
|---|---|---|
| ::/128 | unspecified | 4291 |
| ::1/128 | loopback | 4291 |
| ::ffff:0:0/96 | IPv4-mapped | 4291 |
| 64:ff9b::/96 | NAT64 well-known prefix | 6052 |
| 2000::/3 | global unicast (public) | 4291 |
| 2001:db8::/32 | documentation | 3849 |
| fc00::/7 (in practice fd00::/8) | unique local addresses (private, like RFC 1918) | 4193 |
| fe80::/10 | link-local (every interface has one; scoped `fe80::1%en0`) | 4291 |
| ff00::/8 | multicast (ff02::1 all nodes, ff02::2 all routers) | 4291 |

- **SLAAC** (RFC 4862): host gets the prefix from a Router Advertisement and forms its own address; temporary
  randomised addresses for privacy (RFC 8981). **DHCPv6** (RFC 8415) for stateful assignment/options.
- **NDP** (RFC 4861) replaces ARP using ICMPv6: Router/Neighbor Solicitation and Advertisement, DAD.
  Blocking ICMPv6 breaks IPv6.
- Security: IPv6 is often enabled but unmonitored — firewall rules must cover v6 too; RA Guard against rogue routers.
