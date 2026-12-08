# The OSI Model — layer by layer, with attacks and defences

The OSI reference model (ISO/IEC 7498-1) has seven layers. Real stacks follow
the TCP/IP model (RFC 1122 / RFC 1123), which merges some layers; OSI is still
the shared vocabulary for "which layer is broken / attacked". Mnemonic (L1→L7):
**P**lease **D**o **N**ot **T**hrow **S**ausage **P**izza **A**way.

Encapsulation: each layer wraps the payload from the layer above with its own
header (L2 also adds a trailer — the Ethernet FCS). The receiver unwraps in reverse.

---

## Layer 7 — Application

- **Purpose:** network services the application uses directly (fetch a page, resolve a name, send mail).
- **PDU:** data (message).
- **Protocols/standards:** HTTP (RFC 9110/9112/9113/9114), DNS (RFC 1034/1035), SMTP (RFC 5321), IMAP (RFC 9051), SSH (RFC 4251), FTP (RFC 959), SNMP, LDAP (RFC 4511), DHCP (RFC 2131 — runs over UDP), NTP (RFC 5905), MQTT, gRPC.
- **Devices:** application servers, reverse proxies, WAFs, API gateways, L7 load balancers.
- **Addressing:** URLs/URIs (RFC 3986), hostnames, email addresses.
- **Attacks:** injection/XSS/SSRF and all web classes (see `attacker-mindset-web-security`); HTTP floods (high-rate legitimate-looking requests); Slowloris (holding connections with partial headers); DNS attacks — cache poisoning, open-resolver amplification, DNS hijacking, NXDOMAIN/random-subdomain floods, domain hijack via registrar; credential stuffing; API abuse.
- **Defences:** input validation and secure coding; WAF; per-client rate limits; request/header timeouts and size limits in the server/proxy; CDN absorption; DNSSEC validation (RFC 4033–4035) and randomised source ports/IDs on resolvers; disable open recursion; registrar lock + MFA.

## Layer 6 — Presentation

- **Purpose:** representation of data — encoding, serialisation, compression, encryption — so both ends interpret bytes the same way.
- **PDU:** data.
- **Standards:** character encodings (ASCII, UTF-8 RFC 3629), MIME (RFC 2045), JSON (RFC 8259), XML, ASN.1/DER, JPEG/PNG, compression (gzip RFC 1952). TLS is often *taught* as L6 (it encrypts/encodes), though in practice it sits between L4 and L7.
- **Devices:** none specific — endpoints, TLS terminators.
- **Addressing:** none.
- **Attacks:** TLS downgrade (forcing old protocol versions/weak ciphers: e.g. POODLE against SSL 3.0), SSL stripping (MITM rewrites `https://` links to `http://` on the first plain-HTTP request), certificate spoofing with rogue CAs, compression side-channels (CRIME/BREACH), encoding tricks (overlong UTF-8, Unicode normalisation to bypass filters), parser differentials, XXE, deserialization.
- **Defences:** TLS 1.3 (RFC 8446) or 1.2 only — TLS 1.0/1.1 deprecated by RFC 8996; TLS 1.3 has built-in downgrade protection in ServerHello.random; HSTS (RFC 6797) + HSTS preload to kill stripping; certificate validation (never disable it) and Certificate Transparency monitoring; disable TLS-level compression; canonicalise input before validating; safe parsers.

## Layer 5 — Session

- **Purpose:** establishing, maintaining, synchronising and tearing down sessions/dialogues between applications.
- **PDU:** data.
- **Protocols:** NetBIOS session service, RPC, SOCKS (RFC 1928, often placed at L5), PPTP, SIP session handling (RFC 3261), SMB sessions. In web apps, "session" (cookies, tokens) is application-managed but conceptually L5.
- **Devices:** none specific; gateways and proxies that track sessions.
- **Addressing:** session IDs.
- **Attacks:** session hijacking (stealing session cookies/tokens via XSS, sniffing on plain HTTP, malware), session fixation, TCP session hijacking (sequence prediction — historically), replay, token theft from logs/URLs.
- **Defences:** TLS everywhere; cookies `Secure; HttpOnly; SameSite`; rotate session ID on login (fixation); short idle/absolute timeouts; bind sessions to device signals cautiously; server-side invalidation on logout/password change; never put tokens in URLs.

## Layer 4 — Transport

- **Purpose:** end-to-end delivery between processes: multiplexing via ports, reliability, ordering, flow and congestion control (TCP), or minimal datagrams (UDP).
- **PDU:** segment (TCP) / datagram (UDP).
- **Protocols:** TCP (RFC 9293), UDP (RFC 768), QUIC (RFC 9000 — over UDP, with TLS 1.3 built in), SCTP (RFC 9260).
- **Devices:** stateful firewalls, L4 load balancers, NAT devices (rewrite ports).
- **Addressing:** port numbers (0–65535; well-known 0–1023, registered 1024–49151, dynamic/ephemeral 49152–65535 — RFC 6335).
- **Attacks:** SYN flood (exhausting half-open connection state; RFC 4987); UDP floods and **reflection/amplification** (spoofed source + small request → large response: DNS, NTP monlist, memcached, SSDP, CLDAP); port scanning (SYN/connect/UDP/FIN scans) for reconnaissance; TCP RST injection; connection exhaustion.
- **Defences:** SYN cookies and SYN-backlog tuning (RFC 4987); stateful firewall default-deny with only required ports open; rate limiting; upstream DDoS scrubbing/anycast CDN; disable or restrict amplification-prone UDP services (no public memcached/NTP monlist/open resolvers); expose admin services only on private interfaces/VPN; port-scan detection/alerting.

## Layer 3 — Network

- **Purpose:** logical addressing and routing packets across multiple networks.
- **PDU:** packet.
- **Protocols:** IPv4 (RFC 791), IPv6 (RFC 8200), ICMP (RFC 792), ICMPv6 (RFC 4443), IPsec (RFC 4301), routing protocols (OSPF RFC 2328/5340, BGP-4 RFC 4271 — BGP actually runs over TCP 179, RIP RFC 2453).
- **Devices:** routers, L3 switches, firewalls.
- **Addressing:** IP addresses + prefix (CIDR, RFC 4632). See `ip-addressing.md`.
- **Attacks:** IP spoofing (forged source addresses — enables reflection DDoS and blind attacks); ICMP floods / ping floods, Smurf (directed-broadcast amplification, historical); fragmentation attacks (overlapping fragments, Teardrop historically); route hijacking — **BGP hijacks/leaks** (announcing someone else's prefix or a more specific one, diverting traffic); rogue IPv6 Router Advertisements; ICMP redirect abuse.
- **Defences:** ingress/egress filtering against spoofing — BCP 38 (RFC 2827) and uRPF (BCP 84, RFC 3704); ICMP rate limiting (don't block it all — PMTUD and ICMPv6 NDP need it); disable directed broadcasts (default since RFC 2644); RPKI route origin validation (RFC 6480, RFC 6811) and prefix filters with peers; RA Guard (RFC 6105); no ICMP redirects on hosts; segment networks.

## Layer 2 — Data Link

- **Purpose:** node-to-node delivery on the same link; framing, MAC addressing, error detection (FCS), media access.
- **PDU:** frame.
- **Protocols/standards:** Ethernet (IEEE 802.3), Wi-Fi MAC (IEEE 802.11), VLAN tagging (IEEE 802.1Q), Spanning Tree (802.1D/802.1w RSTP), link aggregation (802.1AX/LACP), port-based access control (IEEE 802.1X), ARP (RFC 826 — glues L3 to L2), PPP (RFC 1661).
- **Devices:** switches, bridges, wireless access points, NICs.
- **Addressing:** MAC addresses (48-bit EUI-48, e.g. `3c:22:fb:12:34:56`; first 24 bits OUI = vendor; `ff:ff:ff:ff:ff:ff` = broadcast).
- **Attacks:** ARP spoofing/poisoning (forged ARP replies → MITM); MAC flooding (fill the switch CAM table so it floods frames to every port → sniffing); VLAN hopping (switch spoofing via DTP trunk negotiation; double tagging on the native VLAN); STP manipulation (rogue root bridge); DHCP starvation and rogue DHCP servers; MAC spoofing to bypass filters; Wi-Fi deauthentication and evil-twin APs.
- **Defences:** Dynamic ARP Inspection + DHCP snooping; port security (limit MACs per port); disable DTP / set access ports explicitly, don't use VLAN 1 / native VLAN for users, tag native VLAN; BPDU Guard / Root Guard; 802.1X network access control; WPA3 with Protected Management Frames (802.11w); static ARP for critical hosts; encrypt above L2 (TLS/IPsec) so a MITM gets ciphertext.

## Layer 1 — Physical

- **Purpose:** transmitting raw bits over a medium: voltages, light pulses, radio; connectors, cabling, signalling, bit timing.
- **PDU:** bits (symbols).
- **Standards:** Ethernet PHYs (IEEE 802.3 — 1000BASE-T, 10GBASE-SR…), IEEE 802.11 PHY (Wi-Fi radio), DSL, DOCSIS, SONET/SDH, fibre (single-/multi-mode), USB, Bluetooth PHY.
- **Devices:** cables, connectors, repeaters, hubs (repeat to all ports), media converters, transceivers (SFP), modems.
- **Addressing:** none.
- **Attacks:** wiretapping (copper taps, fibre bending taps), rogue devices plugged into open ports, RF jamming of Wi-Fi/cellular, physical destruction/cable cuts, power attacks, emanations (TEMPEST-style), keyloggers/hardware implants.
- **Defences:** physical security (locked wiring closets, CCTV, port disabling on unused jacks), 802.1X so a plugged-in device gets nothing, encryption at higher layers so taps yield ciphertext, redundant paths and diverse cable routes, spectrum monitoring / wireless IDS, tamper-evident seals.

---

## OSI ↔ TCP/IP mapping

| OSI | TCP/IP (RFC 1122 four-layer) | Examples | PDU |
|---|---|---|---|
| 7 Application, 6 Presentation, 5 Session | Application | HTTP, DNS, TLS*, SSH, SMTP | data / message |
| 4 Transport | Transport | TCP, UDP, QUIC | segment / datagram |
| 3 Network | Internet | IPv4, IPv6, ICMP, IPsec | packet |
| 2 Data link, 1 Physical | Link (network access) | Ethernet, Wi-Fi, ARP*, PPP | frame / bits |

\* TLS and ARP are "between-layer" protocols: TLS rides on TCP and serves the
application; ARP resolves L3 addresses to L2 addresses and is carried directly
in Ethernet frames (EtherType 0x0806). Some textbooks use a five-layer model
that separates Physical from Data link.

## Layer-to-tool cheat sheet (macOS)

| Layer | Prove it works with |
|---|---|
| L1/L2 | `ifconfig en0` (status: active), `networksetup -getinfo Wi-Fi`, `arp -an`, `ndp -an` |
| L3 | `ping`, `traceroute -n`, `route -n get <ip>`, `netstat -rn` |
| L4 | `nc -vz host port`, `lsof -nP -iTCP -sTCP:LISTEN`, `nmap` (own hosts) |
| L5–L6 | `openssl s_client -connect host:443 -servername host` |
| L7 | `curl -v`, `dig`, browser devtools, server logs |
