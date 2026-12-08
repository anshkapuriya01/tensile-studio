# Core Protocols — ARP/NDP, DHCP, DNS, TCP, UDP, ports, TLS 1.3, HTTP

---

## ARP (RFC 826) and NDP (RFC 4861)

- **ARP** maps IPv4 → MAC on the local link. Host broadcasts "Who has 192.168.1.1? Tell 192.168.1.20";
  the owner unicasts "192.168.1.1 is at aa:bb:…". Results are cached (`arp -an`). **Gratuitous ARP**
  announces your own mapping (used after failover — and by attackers).
- ARP has no authentication → ARP spoofing. Defences: Dynamic ARP Inspection, DHCP snooping, static entries for gateways, encryption above L2.
- **NDP** (IPv6) does the same with ICMPv6: Neighbor Solicitation/Advertisement, plus Router Solicitation/Advertisement,
  redirects and Duplicate Address Detection. SEND (RFC 3971) exists but is rarely deployed; RA Guard (RFC 6105) is the common defence.

## DHCP (RFC 2131) — DORA, UDP 67 (server) / 68 (client)

1. **Discover** — client broadcasts (src 0.0.0.0, dst 255.255.255.255).
2. **Offer** — server offers an address + options (mask, router, DNS, lease time).
3. **Request** — client broadcasts which offer it accepts.
4. **Ack** — server confirms; lease starts. Renewal at T1 (50% of lease) unicast, rebinding at T2 (87.5%).

Relays (`ip helper-address`) forward across subnets. Attacks: starvation, rogue DHCP (hand out attacker gateway/DNS).
Defence: DHCP snooping (trusted ports only), 802.1X. IPv6: SLAAC and/or DHCPv6 (RFC 8415, UDP 546/547).

## DNS (RFC 1034/1035)

**Record types:** A (IPv4), AAAA (IPv6, RFC 3596), CNAME (alias — not at zone apex), MX (mail, with preference),
NS (delegation), SOA (zone authority, serial, timers), TXT (SPF RFC 7208, DKIM, DMARC, domain verification),
PTR (reverse, `in-addr.arpa` / `ip6.arpa`), SRV (service location, RFC 2782), CAA (which CAs may issue, RFC 8659),
HTTPS/SVCB (RFC 9460), DNSKEY/RRSIG/DS/NSEC (DNSSEC).

**Resolution:** stub resolver (your OS) → **recursive resolver** (ISP, 1.1.1.1, 8.8.8.8) which, on a cache miss,
iterates: root servers → TLD servers (`.com`) → the domain's **authoritative** servers, then caches each answer
for its **TTL**. Negative answers (NXDOMAIN) are cached too (RFC 2308, SOA minimum). Transport: UDP 53, TCP 53 for
large responses/zone transfers (TCP support required, RFC 7766).

**Security:**
- Cache poisoning (forged responses) → source-port + ID randomisation; **DNSSEC** (RFC 4033/4034/4035) signs records so validating resolvers detect forgery (integrity, not confidentiality).
- Privacy: **DoT** DNS over TLS on TCP 853 (RFC 7858); **DoH** DNS over HTTPS (RFC 8484).
- Open resolvers → amplification DDoS; disable recursion for the public. Restrict zone transfers (AXFR).
- Dangling CNAMEs → subdomain takeover. Registrar lock + MFA against domain hijack.

```bash
dig example.com A +noall +answer        # answer + TTL
dig example.com +trace                  # walk root → TLD → authoritative
dig @1.1.1.1 example.com AAAA
dig example.com +dnssec                 # RRSIG present? "ad" flag set by validating resolver?
dig -x 1.1.1.1                          # reverse (PTR) → one.one.one.one.
```

## TCP (RFC 9293)

**Header flags:** SYN (synchronise sequence numbers), ACK, FIN (no more data), RST (abort), PSH (push), URG,
plus ECE/CWR (ECN, RFC 3168).

**Three-way handshake:**
```
Client                         Server (LISTEN)
SYN  seq=x            ──────▶  SYN-RECEIVED
     ◀──────  SYN+ACK seq=y ack=x+1
ACK  ack=y+1          ──────▶  ESTABLISHED (both)
```

**Teardown (four-way):** FIN → ACK, then FIN ← ACK. The side that closes first goes through FIN-WAIT-1 → FIN-WAIT-2 →
**TIME-WAIT** (2×MSL, so stray segments die and the last ACK can be resent) → CLOSED; the other side CLOSE-WAIT → LAST-ACK → CLOSED.
RST aborts immediately ("connection reset by peer"; a RST in reply to SYN = "connection refused").

**States:** CLOSED, LISTEN, SYN-SENT, SYN-RECEIVED, ESTABLISHED, FIN-WAIT-1, FIN-WAIT-2, CLOSE-WAIT, CLOSING, LAST-ACK, TIME-WAIT.
(`netstat -an -p tcp` shows them; piles of CLOSE-WAIT = your app isn't closing sockets.)

**Reliability and flow control:** sequence/ack numbers, retransmission on timeout or 3 duplicate ACKs (fast retransmit),
**receive window** (flow control — how much the receiver can buffer; window scaling RFC 7323 extends beyond 64 KB),
**congestion window** (slow start, congestion avoidance — RFC 5681; CUBIC RFC 9438 is the common default; BBR is another).
MSS negotiated in SYN options. Nagle's algorithm batches small writes (disable with TCP_NODELAY for latency-sensitive apps).

## UDP (RFC 768)

8-byte header (src port, dst port, length, checksum). No handshake, ordering, retransmission or congestion control —
the application handles it. Used by DNS, DHCP, NTP, VoIP/RTP, games, QUIC. Spoofable source → reflection/amplification attacks.

## Common ports (IANA registry; ranges per RFC 6335)

| Port | Service | Port | Service |
|---|---|---|---|
| 20/21 TCP | FTP data/control | 443 TCP/UDP | HTTPS / HTTP/3 (QUIC) |
| 22 TCP | SSH, SFTP, SCP | 445 TCP | SMB |
| 23 TCP | Telnet (plaintext — disable) | 465 / 587 TCP | SMTP submission (implicit TLS / STARTTLS) |
| 25 TCP | SMTP relay | 514 UDP | syslog |
| 53 UDP/TCP | DNS | 636 TCP | LDAPS |
| 67/68 UDP | DHCP | 853 TCP | DNS over TLS |
| 80 TCP | HTTP | 993 / 995 TCP | IMAPS / POP3S |
| 110 TCP | POP3 | 1433 / 1521 TCP | MS SQL / Oracle |
| 123 UDP | NTP | 3306 TCP | MySQL |
| 143 TCP | IMAP | 3389 TCP | RDP |
| 161/162 UDP | SNMP / traps | 5432 TCP | PostgreSQL |
| 179 TCP | BGP | 6379 TCP | Redis |
| 389 TCP | LDAP | 27017 TCP | MongoDB |
| 500 / 4500 UDP | IKE / IPsec NAT-T | 51820 UDP | WireGuard (default) |

Databases, Redis, Elasticsearch (9200), Docker API (2375/2376) and admin panels must never face the Internet.

## TLS 1.3 (RFC 8446)

**Full handshake (1-RTT):**
1. **ClientHello** — supported versions, cipher suites, key shares (e.g. X25519), SNI (server name), ALPN (`h2`, `http/1.1`).
2. **ServerHello** — chosen suite + server key share. Both derive handshake keys (ECDHE). Everything after is encrypted.
3. Server sends **EncryptedExtensions**, **Certificate**, **CertificateVerify** (signature proving key ownership), **Finished**.
4. Client verifies the chain to a trusted CA, hostname match (SAN), validity, then sends **Finished**. Application data flows.

Changes from 1.2: one round trip; only AEAD ciphers (AES-GCM, ChaCha20-Poly1305); forward secrecy mandatory (no static RSA key exchange);
removed RC4, CBC-mode, SHA-1, compression, renegotiation; downgrade protection sentinel in ServerHello.random.
**0-RTT** resumption is optional and **replayable** — only for idempotent requests. SNI is still plaintext unless
Encrypted Client Hello is used. TLS 1.0/1.1 are deprecated (RFC 8996).

```bash
openssl s_client -connect example.com:443 -servername example.com -tls1_3 </dev/null 2>/dev/null | grep -E "Protocol|Cipher|Verify"
openssl s_client -connect localhost:8443 -tls1_1 </dev/null    # should FAIL on a hardened server you own
```

## HTTP/1.1 vs HTTP/2 vs HTTP/3

| | HTTP/1.1 (RFC 9112) | HTTP/2 (RFC 9113) | HTTP/3 (RFC 9114) |
|---|---|---|---|
| Transport | TCP (+TLS) | TCP + TLS (h2 in practice) | **QUIC** over UDP (RFC 9000), TLS 1.3 built in |
| Format | text | binary frames | binary frames |
| Concurrency | one request at a time per connection (pipelining unused) → many connections | multiplexed streams on one connection | multiplexed streams, independent |
| Head-of-line blocking | per connection | at the TCP layer (one lost packet stalls all streams) | removed (per-stream loss recovery) |
| Header compression | none | HPACK (RFC 7541) | QPACK (RFC 9204) |
| Other | keep-alive | server push (deprecated by browsers) | 0-RTT/1-RTT setup, connection migration (Wi-Fi→cellular) |

Semantics (methods, status codes, headers) are the same in all three — RFC 9110. Discovery of h3: `Alt-Svc` header or HTTPS DNS record.
`curl -v --http2 https://…`, `curl --http3 https://…` (if built with HTTP/3).
Security notes: HTTP/2 Rapid Reset (CVE-2023-44487) was a stream-cancellation DoS — keep proxies patched;
request smuggling arises from front-end/back-end disagreement on message length (`Content-Length` vs `Transfer-Encoding`).
