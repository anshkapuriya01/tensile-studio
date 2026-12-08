# RFC & Standards Index

Look up any RFC at `https://www.rfc-editor.org/rfc/rfcNNNN` (e.g. https://www.rfc-editor.org/rfc/rfc9293).
IANA registries: special-purpose addresses https://www.iana.org/assignments/iana-ipv4-special-registry/ and
https://www.iana.org/assignments/iana-ipv6-special-registry/ ; ports https://www.iana.org/assignments/service-names-port-numbers/

## Models
- OSI reference model — ISO/IEC 7498-1
- Internet host requirements (TCP/IP layers, loopback) — RFC 1122 (communication layers), RFC 1123 (application)

## Addressing
| Topic | RFC |
|---|---|
| IPv4 | 791 |
| CIDR | 4632 |
| Private addresses | 1918 |
| Shared CGNAT space 100.64/10 | 6598 |
| IPv4 link-local 169.254/16 | 3927 |
| Documentation ranges (TEST-NET-1/2/3) | 5737 |
| Benchmarking 198.18/15 | 2544 |
| Multicast address assignments | 5771 |
| Class E / host extensions for multicast | 1112 |
| Limited broadcast | 919, 8190 |
| Special-purpose address registries | 6890 |
| /31 point-to-point | 3021 |
| Deprecated 6to4 anycast relay | 7526 |
| Traditional NAT | 3022 |
| NAT UDP behavioural requirements | 4787 |
| IPv6 | 8200 |
| IPv6 addressing architecture | 4291 |
| IPv6 text representation | 5952 |
| IPv6 documentation prefix 2001:db8::/32 | 3849 |
| Unique local addresses fc00::/7 | 4193 |
| NAT64 well-known prefix | 6052 |
| Teredo / 6to4 | 4380 / 3056 |
| SLAAC | 4862 |
| IPv6 temporary addresses | 8981 |
| DHCPv6 | 8415 |

## Link / neighbour discovery
| ARP | 826 | NDP | 4861 | SEND | 3971 | RA Guard | 6105 | PPP | 1661 |
|---|---|---|---|---|---|---|---|---|---|

IEEE: 802.3 Ethernet, 802.11 Wi-Fi (802.11w protected management frames), 802.1Q VLANs, 802.1D/802.1w STP/RSTP, 802.1X port access control, 802.1AX link aggregation.

## Network / transport
| Topic | RFC |
|---|---|
| ICMP / ICMPv6 | 792 / 4443 |
| TCP | 9293 |
| TCP extensions (window scaling, timestamps) | 7323 |
| TCP congestion control / CUBIC | 5681 / 9438 |
| ECN | 3168 |
| SYN flooding mitigations | 4987 |
| UDP | 768 |
| QUIC | 9000 |
| SCTP | 9260 |
| Port number procedures (ranges) | 6335 |
| Ingress filtering BCP 38 / uRPF BCP 84 | 2827 / 3704 |
| Directed broadcast default off | 2644 |

## Routing
| RIPv2 | 2453 | OSPFv2 | 2328 | OSPFv3 | 5340 | BGP-4 | 4271 | RPKI | 6480 | Origin validation | 6811 | TCP-AO | 5925 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|

## Application / security
| Topic | RFC |
|---|---|
| DHCP | 2131 |
| DNS concepts / spec | 1034 / 1035 |
| AAAA | 3596 |
| Negative caching | 2308 |
| DNS over TCP | 7766 |
| DNSSEC | 4033, 4034, 4035 |
| DNS over TLS / HTTPS | 7858 / 8484 |
| SRV / CAA / SVCB+HTTPS | 2782 / 8659 / 9460 |
| SPF | 7208 |
| TLS 1.3 | 8446 |
| Deprecating TLS 1.0/1.1 | 8996 |
| HSTS | 6797 |
| HTTP semantics / 1.1 / 2 / 3 | 9110 / 9112 / 9113 / 9114 |
| HPACK / QPACK | 7541 / 9204 |
| URI | 3986 |
| Forwarded header | 7239 |
| SOCKS5 | 1928 |
| IPsec architecture / ESP / AH / IKEv2 / NAT-T | 4301 / 4303 / 4302 / 7296 / 3948 |
| JWT / JWT BCP | 7519 / 8725 |
| SMTP / IMAP4rev2 / SSH / FTP / NTPv4 / LDAP / SIP | 5321 / 9051 / 4251 / 959 / 5905 / 4511 / 3261 |
| UTF-8 / JSON / MIME / gzip | 3629 / 8259 / 2045 / 1952 |

## Not RFCs
- WireGuard — J. A. Donenfeld, "WireGuard: Next Generation Kernel Network Tunnel", NDSS 2017: https://www.wireguard.com/papers/wireguard.pdf
- HTTP/2 Rapid Reset — CVE-2023-44487: https://nvd.nist.gov/vuln/detail/CVE-2023-44487
