# Network Infrastructure — routing, switching, firewalls, VPNs, proxies, load balancers, CDNs

---

## Routing

A router forwards each packet by **longest-prefix match** against its routing table
(`netstat -rn` on macOS). Most specific route wins; `0.0.0.0/0` (`default`) is the last resort.
Route preference when several sources offer the same prefix: administrative distance / protocol preference, then metric.

- **Static routes:** configured by hand. Predictable, no protocol overhead, no automatic failover. Good for stubs and default routes.
- **Distance-vector** (RIP RFC 2453, EIGRP): routers share their tables with neighbours ("I can reach X in N hops"); Bellman-Ford.
  Simple, slow convergence, count-to-infinity mitigated by split horizon, route poisoning, hold-down. RIP max 15 hops.
- **Link-state** (OSPF RFC 2328 / OSPFv3 RFC 5340, IS-IS): every router floods link-state advertisements, builds the full topology map,
  runs Dijkstra (SPF) for shortest paths. Fast convergence, scales with **areas** (area 0 backbone). Metric = cost (based on bandwidth).
- **Path-vector — BGP-4** (RFC 4271): the Internet's inter-domain protocol between **autonomous systems** (ASNs). Runs over TCP 179.
  eBGP between ASes, iBGP inside one. Chooses paths by policy and attributes (local-pref, AS_PATH length, MED…), not just distance.
  No built-in origin validation → **hijacks and route leaks**. Defences: prefix filters/IRR, max-prefix limits, **RPKI ROV**
  (RFC 6480, RFC 6811), BGP session authentication (TCP-AO RFC 5925), monitoring (BGP alerting services).
- **Interior vs exterior:** IGPs (OSPF, IS-IS, RIP, EIGRP) inside an organisation; EGP (BGP) between organisations.

## Switching and VLANs

- A **switch** learns source MACs per port into its MAC (CAM) table and forwards frames only to the right port; unknown/broadcast frames are flooded within the VLAN.
- **Hub** = repeats everything to every port (L1, collision domain); **switch** = each port its own collision domain; **router** separates broadcast domains.
- **VLANs** (IEEE 802.1Q) split one physical switch into separate broadcast domains; a 4-byte tag carries a 12-bit VLAN ID (1–4094 usable).
  **Access ports** carry one untagged VLAN; **trunk ports** carry many tagged VLANs (one native/untagged). Inter-VLAN traffic needs a router or L3 switch ("router on a stick").
- **STP/RSTP** (802.1D/802.1w) prevents loops by blocking redundant links.
- Security: disable DTP, explicit access ports, unused ports shut down in a dead VLAN, BPDU Guard, port security, DHCP snooping, DAI, 802.1X — see `osi-model.md` L2.
- **Segmentation** is a security control: put guests, IoT, servers, management on different VLANs and filter between them.

## Firewalls

| Type | Inspects | Notes |
|---|---|---|
| **Stateless packet filter** (ACL) | each packet's L3/L4 headers (src/dst IP, port, protocol) | fast, no memory of connections; return traffic needs explicit rules |
| **Stateful firewall** | tracks connections (5-tuple, TCP state) | allows replies to permitted outbound flows automatically; default-deny inbound. macOS: `pf` (`/etc/pf.conf`, `sudo pfctl -sr`), Application Firewall |
| **NGFW** | + application identification, user identity, IPS, TLS inspection | |
| **WAF** (L7) | HTTP requests (SQLi/XSS signatures, rate limits, bot rules) | defence in depth — not a substitute for fixing code. ModSecurity + OWASP CRS, cloud WAFs |
| **Host firewall** | per-host | macOS `pf`/socketfilterfw, Linux nftables/iptables, ufw; cloud **security groups** are stateful, **NACLs** are stateless |

Rule hygiene: default deny, least privilege (specific source + port), egress filtering too, log denies, review rules regularly.

## VPNs

- **IPsec** (architecture RFC 4301): **ESP** (RFC 4303) encrypts+authenticates; **AH** (RFC 4302) authenticates only (rare).
  **IKEv2** (RFC 7296) negotiates keys on UDP 500, **NAT-T** UDP 4500 (RFC 3948). Modes: **tunnel** (whole packet, site-to-site) vs **transport** (payload, host-to-host).
- **WireGuard**: modern, small codebase, fixed crypto (Noise framework, Curve25519, ChaCha20-Poly1305, BLAKE2s), UDP (51820 default),
  public-key identities per peer, `AllowedIPs` acts as routing + ACL ("cryptokey routing"). Specified in Donenfeld's NDSS 2017 paper, in the Linux kernel since 5.6 (not an IETF RFC).
- **TLS/SSL VPNs** (OpenVPN, vendor SSL VPNs): over TLS, often TCP/UDP 1194 or 443.
- Split tunnel (only corporate prefixes through VPN) vs full tunnel. VPN gateways are high-value targets — patch quickly, require MFA.
- **Zero-trust / identity-aware proxies** increasingly replace "inside the VPN = trusted".

## Proxies

- **Forward proxy**: clients → proxy → Internet (egress control, caching, filtering). Clients configured explicitly (`HTTP(S)_PROXY`) or transparently.
  `CONNECT` method tunnels TLS through an HTTP proxy.
- **Reverse proxy**: Internet → proxy → your servers (nginx, Caddy, HAProxy, Envoy, Cloudflare). TLS termination, routing, caching, rate limiting, WAF.
- **SOCKS5** (RFC 1928): generic TCP/UDP relay (`ssh -D 1080` creates one).
- Security: trust `X-Forwarded-For`/`Forwarded` (RFC 7239) only from your own proxy hops (otherwise clients spoof their IP and bypass rate limits);
  front-end/back-end parsing disagreements cause request smuggling; an open proxy will be abused.

## Load balancers

- **L4**: balances TCP/UDP connections by IP/port (fast, protocol-agnostic, can pass TLS through).
- **L7**: understands HTTP — routes by host/path/header, terminates TLS, sticky sessions via cookies, retries, health checks.
- Algorithms: round robin, weighted, least connections, least response time, IP/consistent hashing.
- Health checks remove failed backends; preserve client IP via PROXY protocol or `X-Forwarded-For`.
- Also: DNS load balancing / GSLB, anycast.

## CDNs

- Distributed edge servers cache static (and some dynamic) content close to users; usually **anycast** routing so the nearest PoP answers.
- Benefits: latency, offload, absorbing volumetric DDoS, edge TLS, WAF/bot management at the edge.
- Pitfalls: **cache poisoning / web cache deception** (caching personalised responses — set `Cache-Control: private, no-store` on user-specific pages; normalise cache keys);
  origin IP exposure (attackers bypass the CDN — allow only CDN IPs at the origin firewall or use authenticated origin pulls);
  dangling CDN hostnames → subdomain takeover.
