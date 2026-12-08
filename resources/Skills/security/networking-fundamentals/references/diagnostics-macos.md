# Practical Diagnostics on macOS

Run these against your own machines, `localhost`, and hosts you are authorised
to test. Passive lookups (DNS, a single `curl` to a public website you're
using) are normal client behaviour; **scanning (`nmap`) and packet capture
(`tcpdump`) are only for networks/hosts you own or have written permission for.**

---

## Interface and addressing (L1–L3)

```bash
ifconfig en0                          # status, inet (IPv4), inet6, ether (MAC)
ipconfig getifaddr en0                # just the IPv4 address
networksetup -listallhardwareports    # which enX is Wi-Fi / Ethernet
networksetup -getinfo Wi-Fi           # IP, mask, router, DHCP vs manual
ipconfig getpacket en0                # full DHCP lease (server, lease time, DNS)
arp -an                               # IPv4 neighbour cache
ndp -an                               # IPv6 neighbour cache
netstat -rn                           # routing tables (inet + inet6)
route -n get 8.8.8.8                  # which interface/gateway a destination uses
scutil --dns                          # resolvers per interface (incl. VPN split DNS)
scutil --nwi                          # network reachability summary
networkQuality                        # throughput / responsiveness test (macOS 12+)
```

## Reachability and path

```bash
ping -c 4 192.168.1.1                 # ICMP echo; RTT and loss. No reply ≠ down (ICMP may be filtered)
ping6 -c 4 fe80::1%en0                # IPv6 (link-local needs the %interface scope)
traceroute -n 1.1.1.1                 # UDP probes by default; -I for ICMP; -P tcp -p 443 for TCP
traceroute6 -n 2606:4700:4700::1111
mtr -rwc 50 example.com               # brew install mtr — continuous traceroute with loss per hop
```

Reading traceroute: `* * *` at one hop that later hops answer = that router just doesn't reply; loss that
starts at a hop and continues to the end = real problem there.

## DNS

```bash
dig example.com +short
dig example.com A +noall +answer      # with TTL
dig example.com +trace                # delegation path root → TLD → authoritative
dig @8.8.8.8 example.com MX
dig example.com +dnssec | grep -E "flags|RRSIG"
nslookup example.com                  # older tool; same idea
dscacheutil -q host -a name example.com   # what the macOS resolver (incl. /etc/hosts) returns
sudo dscacheutil -flushcache; sudo killall -HUP mDNSResponder   # flush macOS DNS cache
```

## Sockets, ports and processes (L4)

```bash
sudo lsof -nP -iTCP -sTCP:LISTEN      # who is listening on which TCP port (-n no DNS, -P numeric ports)
sudo lsof -nP -iUDP
lsof -nP -i :3000                     # what's using port 3000
netstat -an -p tcp | grep -E "LISTEN|ESTABLISHED|CLOSE_WAIT"
nc -vz localhost 5432                 # is a TCP port open? (-u for UDP, unreliable)
```

`*:5432` or `0.0.0.0:5432` = listening on all interfaces (reachable from the LAN) — bind to `127.0.0.1` if only local apps need it.

## HTTP and TLS (L5–L7)

```bash
curl -v https://example.com/                    # DNS, connect, TLS handshake, request/response headers
curl -sI https://example.com/                   # headers only
curl -w "dns:%{time_namelookup} connect:%{time_connect} tls:%{time_appconnect} ttfb:%{time_starttransfer} total:%{time_total}\n" -o /dev/null -s https://example.com/
curl --resolve example.com:443:127.0.0.1 https://example.com/   # test a host before DNS changes
curl -x http://proxy:8080 https://example.com/  # through a proxy; check env | grep -i proxy
openssl s_client -connect example.com:443 -servername example.com -showcerts </dev/null
echo | openssl s_client -connect example.com:443 -servername example.com 2>/dev/null | openssl x509 -noout -subject -issuer -dates -ext subjectAltName
openssl s_client -connect localhost:8443 -tls1_1 </dev/null     # hardened server you own should refuse
python3 ../../attacker-mindset-web-security/scripts/check_headers.py http://localhost:3000/
```

## Packet capture (own machine / own network only)

```bash
sudo tcpdump -i en0 -n port 53                         # DNS queries/answers
sudo tcpdump -i en0 -n 'tcp[tcpflags] & (tcp-syn|tcp-rst) != 0'   # handshakes and resets
sudo tcpdump -i lo0 -n -A port 3000                    # local plaintext HTTP to your dev server
sudo tcpdump -i en0 -w /tmp/cap.pcap host 192.168.1.50 # save for Wireshark
```

Captures can contain credentials and personal data — keep them local, delete after use.

## Port scanning — ethically, on your own hosts

```bash
brew install nmap
nmap -sT -p- 127.0.0.1                   # everything listening locally (connect scan, no root)
nmap -sV -Pn 192.168.1.20                # your own LAN server: services + versions
sudo nmap -sU --top-ports 50 192.168.1.20  # common UDP services
nmap --script ssl-enum-ciphers -p 443 staging.your-own-domain.com   # only with authorisation
```

Never scan hosts you don't own or have written permission to test. Cloud providers have their own
policies on scanning even your own instances — check them.

## Layer-by-layer runbook

| Symptom | Likely layer | Check |
|---|---|---|
| No IP / 169.254.x.x | L2/DHCP | `ipconfig getpacket en0`, cable/Wi-Fi, DHCP server |
| Can ping gateway, not Internet | L3 routing/NAT | `netstat -rn`, `traceroute -n 1.1.1.1` |
| Works by IP, not by name | DNS | `scutil --dns`, `dig name @1.1.1.1` vs default resolver |
| "Connection refused" | L4 — nothing listening | server: `lsof -nP -iTCP:PORT -sTCP:LISTEN` |
| "Operation timed out" | firewall/route | `nc -vz`, `traceroute -P tcp -p PORT`, firewall rules |
| Certificate error | L6 TLS | `openssl s_client -servername`, expiry, chain, SAN |
| 502/504 from proxy | L7 upstream | proxy logs, upstream health, timeouts |
| Slow first byte | DNS/TLS/app | the `curl -w` timing breakdown above |
