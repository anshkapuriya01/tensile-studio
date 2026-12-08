---
name: networking-fundamentals
description: "Use for networking questions: OSI/TCP-IP, subnetting, DNS, TCP, TLS, debugging."
category: security
version: 1.0.0
author: Tensile
license: MIT
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: security
    tags: [networking, osi, tcp-ip, subnetting, cidr, ipv4, ipv6, dns, tcp, tls, http, firewall, vpn, diagnostics]
    related_skills: [attacker-mindset-web-security, vibe-coded-app-audit, systematic-debugging]
---

# Networking Fundamentals (for engineers and defenders)

Most "the app is broken" bugs that aren't code are network bugs: DNS, TLS,
ports, NAT, firewalls, proxies. Most infrastructure attacks abuse a specific
layer. This skill gives the model to reason layer by layer, a tested subnet
calculator, and the macOS commands to prove what is actually happening.

## Rules

- **Diagnose bottom-up and prove each layer** with a command before blaming the next one
  (link → IP → route → DNS → TCP port → TLS → HTTP). Guessing wastes hours.
- **Scan and capture only hosts and networks the user owns or is authorised to test.** `nmap`,
  `tcpdump` and packet tools against third-party networks can be illegal. Default to `localhost`,
  the user's own LAN devices, or their own servers.
- **When you find a weakness in the user's own setup** (open port, weak TLS, open resolver, missing
  firewall rule, exposed admin service), **fix it** (config change, firewall rule, bind to localhost),
  **prove the fix** (the scan / `openssl s_client` / `curl` that succeeded now fails), and **list what
  was fixed**. Don't just report.
- **Cite RFCs** for protocol facts (index in `references/rfc-index.md`). Don't invent numbers.
- Do subnet math with `scripts/subnet.py`, not in your head.

## Quick tools

```bash
python3 scripts/subnet.py info 192.168.10.77/26        # network, broadcast, mask, wildcard, hosts, class, RFC type
python3 scripts/subnet.py split 10.0.0.0/24 --count 6  # equal subnets
python3 scripts/subnet.py split 10.0.0.0/16 --prefix 20
python3 scripts/subnet.py vlsm 192.168.1.0/24 --hosts Sales=100 Eng=50 Ops=20 WAN=2
python3 scripts/subnet.py supernet 192.168.0.0/24 192.168.1.0/24   # route summarisation
python3 scripts/subnet.py info fd12:3456:789a::1/48    # IPv6 too; add --json for machine output
```

## References

| File | Contents |
|---|---|
| `references/osi-model.md` | All 7 OSI layers: purpose, PDU, protocols, devices, addressing, attacks + defences; TCP/IP mapping |
| `references/ip-addressing.md` | IPv4 structure, classes (historical), CIDR, masks, worked subnetting, VLSM, supernetting, special ranges, NAT/PAT, IPv6 |
| `references/core-protocols.md` | ARP/NDP, DHCP (DORA), DNS, TCP (handshake, flags, states, windows, teardown), UDP, ports, TLS 1.3, HTTP/1.1 vs 2 vs 3/QUIC |
| `references/infrastructure.md` | Routing (static, DV vs LS, OSPF, BGP), switching/VLANs, firewalls/WAF, VPNs (IPsec, WireGuard), proxies, load balancers, CDNs |
| `references/diagnostics-macos.md` | ping, traceroute, dig, nslookup, netstat, lsof -i, curl -v, openssl s_client, tcpdump, nmap (own hosts) — with a layer-by-layer runbook |
| `references/rfc-index.md` | RFC numbers behind every claim |

## Procedure: "it can't connect"

1. **Name the exact failing thing**: source host, destination name/IP, port, protocol, error text.
2. **L1/L2** — is there a link and an address? `ifconfig en0`, `ipconfig getifaddr en0`, `networksetup -getinfo Wi-Fi`.
   A `169.254.x.x` address means DHCP failed (RFC 3927 link-local fallback).
3. **L3** — route and reachability: `route -n get <ip>`, `ping -c 3 <gateway>`, `ping -c 3 <ip>`, `traceroute -n <ip>`.
   ICMP may be filtered; absence of ping replies is not proof the host is down.
4. **DNS** — `dig +short name`, `dig name @1.1.1.1`, `scutil --dns`. Compare answers from different resolvers; check TTL and CNAME chain.
5. **L4** — is the port open? `nc -vz host 443`; on the server `lsof -nP -iTCP:443 -sTCP:LISTEN`.
   "Connection refused" = host reachable, nothing listening (RST). "Timed out" = filtered/dropped or no route.
   Listening on `127.0.0.1` only = unreachable from other hosts (often intended; for admin services it's the fix).
6. **TLS** — `openssl s_client -connect host:443 -servername host -showcerts </dev/null`: chain, expiry, SAN match, protocol.
7. **HTTP** — `curl -v https://host/path`; `curl --resolve host:443:<ip>` to bypass DNS; check redirects, `Host`/SNI, proxy env vars (`env | grep -i proxy`).
8. **Write down the layer that failed and the evidence**, fix it, rerun the same command to show it now passes.

## Procedure: defensive review of the user's own network/service

1. Inventory listening services: `sudo lsof -nP -iTCP -sTCP:LISTEN` and `-iUDP` on each host the user owns.
2. From another machine the user owns: `nmap -sV -Pn <their-host>` (TCP) — anything unexpected is exposed.
3. For each exposure, apply the layer defences from `osi-model.md`: bind to localhost / private interface,
   firewall allow-list, require auth, upgrade TLS (1.2+ only, TLS 1.3 preferred; RFC 8996 deprecated 1.0/1.1), add HSTS.
4. Prove: rerun the scan / `openssl s_client -tls1_1` and show the exposure is gone. Report a table:
   service, port, before, fix, after.

## Common Pitfalls

- **Assuming DNS is fine because a browser works** — browsers may use DoH or a cache; test with `dig` against the same resolver the app uses.
- **Forgetting SNI** — `openssl s_client` without `-servername` can show the wrong certificate.
- **Off-by-two host counts** — /31 has 2 usable (RFC 3021), /32 has 1, IPv6 has no broadcast.
- **Treating `0.0.0.0` bind as safe** — it listens on every interface.
- **Blocking all ICMP** — breaks Path MTU Discovery (and ICMPv6 is required for NDP). Rate-limit instead.
- **Scanning what you don't own** — never, even "just to check".
