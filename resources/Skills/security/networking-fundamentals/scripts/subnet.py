#!/usr/bin/env python3
"""subnet.py — IPv4/IPv6 subnet calculator (stdlib `ipaddress` only).

  python3 subnet.py info 192.168.10.77/26          # network, broadcast, mask, wildcard, hosts, class, type
  python3 subnet.py info 2001:db8:abcd:12::1/64
  python3 subnet.py split 10.0.0.0/24 --count 6    # N equal subnets (rounded up to a power of two)
  python3 subnet.py split 10.0.0.0/24 --prefix 27  # every /27 inside the /24
  python3 subnet.py vlsm 192.168.1.0/24 --hosts Sales=100 Eng=50 Ops=20 WAN=2
  python3 subnet.py supernet 192.168.0.0/24 192.168.1.0/24 192.168.2.0/24 192.168.3.0/24
Add --json to any command for machine-readable output.

Usable hosts follow RFC 1122 (network + broadcast reserved) except /31 (RFC 3021,
2 usable on point-to-point links) and /32 (single host). IPv6 has no broadcast.
"""
from __future__ import annotations

import argparse
import ipaddress
import json
import math
import sys
from typing import Union

Net = Union[ipaddress.IPv4Network, ipaddress.IPv6Network]

# (network, label, reference) — checked in order; first containing range wins.
SPECIAL_V4 = [
    ("0.0.0.0/8", "this-network", "RFC 791/1122"),
    ("10.0.0.0/8", "private", "RFC 1918"),
    ("100.64.0.0/10", "shared CGNAT", "RFC 6598"),
    ("127.0.0.0/8", "loopback", "RFC 1122"),
    ("169.254.0.0/16", "link-local", "RFC 3927"),
    ("172.16.0.0/12", "private", "RFC 1918"),
    ("192.0.0.0/24", "IETF protocol assignments", "RFC 6890"),
    ("192.0.2.0/24", "documentation (TEST-NET-1)", "RFC 5737"),
    ("192.88.99.0/24", "deprecated 6to4 relay anycast", "RFC 7526"),
    ("192.168.0.0/16", "private", "RFC 1918"),
    ("198.18.0.0/15", "benchmarking", "RFC 2544"),
    ("198.51.100.0/24", "documentation (TEST-NET-2)", "RFC 5737"),
    ("203.0.113.0/24", "documentation (TEST-NET-3)", "RFC 5737"),
    ("224.0.0.0/4", "multicast", "RFC 5771"),
    ("255.255.255.255/32", "limited broadcast", "RFC 919/8190"),
    ("240.0.0.0/4", "reserved (former class E)", "RFC 1112"),
]
SPECIAL_V6 = [
    ("::/128", "unspecified", "RFC 4291"),
    ("::1/128", "loopback", "RFC 4291"),
    ("::ffff:0:0/96", "IPv4-mapped", "RFC 4291"),
    ("64:ff9b::/96", "NAT64 well-known prefix", "RFC 6052"),
    ("2001:db8::/32", "documentation", "RFC 3849"),
    ("2001::/32", "Teredo", "RFC 4380"),
    ("2002::/16", "6to4", "RFC 3056"),
    ("fc00::/7", "unique local (ULA, private)", "RFC 4193"),
    ("fe80::/10", "link-local", "RFC 4291"),
    ("ff00::/8", "multicast", "RFC 4291"),
    ("2000::/3", "global unicast (public)", "RFC 4291"),
]
_V4 = [(ipaddress.ip_network(n), l, r) for n, l, r in SPECIAL_V4]
_V6 = [(ipaddress.ip_network(n), l, r) for n, l, r in SPECIAL_V6]


def parse(cidr: str) -> tuple[Net, ipaddress._BaseAddress]:
    """Accepts '10.1.2.3/24', '10.1.2.0/255.255.255.0', '10.1.2.3' (=/32), IPv6 likewise."""
    cidr = cidr.strip()
    iface = ipaddress.ip_interface(cidr)
    return iface.network, iface.ip


def classify(net: Net) -> dict:
    table = _V4 if net.version == 4 else _V6
    for rng, label, ref in table:
        if net.subnet_of(rng):  # type: ignore[arg-type]
            scope = "public" if label.startswith("global unicast") else (
                "private" if label.startswith(("private", "unique local")) else "special")
            return {"type": label, "scope": scope, "reference": ref}
    for rng, label, ref in table:
        if net.overlaps(rng) and not label.startswith("global unicast"):
            return {"type": "mixed (contains special-purpose ranges)", "scope": "mixed", "reference": "RFC 6890"}
    if net.version == 6:
        return {"type": "reserved/unassigned", "scope": "special", "reference": "RFC 4291"}
    return {"type": "public", "scope": "public", "reference": "IANA"}


def historical_class(addr: ipaddress.IPv4Address) -> dict:
    """Classful addressing (pre-1993, replaced by CIDR in RFC 4632) — first-octet rule."""
    o = int(str(addr).split(".")[0])
    if o < 128:
        return {"class": "A", "default_prefix": 8, "leading_bits": "0"}
    if o < 192:
        return {"class": "B", "default_prefix": 16, "leading_bits": "10"}
    if o < 224:
        return {"class": "C", "default_prefix": 24, "leading_bits": "110"}
    if o < 240:
        return {"class": "D (multicast)", "default_prefix": None, "leading_bits": "1110"}
    return {"class": "E (reserved)", "default_prefix": None, "leading_bits": "1111"}


def host_range(net: Net) -> tuple[str | None, str | None, int]:
    total = net.num_addresses
    if net.version == 6:
        if net.prefixlen == 128:
            return str(net.network_address), str(net.network_address), 1
        # Subnet-router anycast (RFC 4291) is the all-zeros address; report the rest as usable.
        return str(net.network_address + 1), str(net.network_address + total - 1), total - 1
    if net.prefixlen == 32:
        return str(net.network_address), str(net.network_address), 1
    if net.prefixlen == 31:
        return str(net.network_address), str(net.broadcast_address), 2
    return str(net.network_address + 1), str(net.broadcast_address - 1), total - 2


def to_binary(addr) -> str:
    if addr.version == 4:
        return ".".join(f"{int(o):08b}" for o in str(addr).split("."))
    return ":".join(f"{int(h, 16):016b}" for h in addr.exploded.split(":"))


def info(cidr: str) -> dict:
    net, ip = parse(cidr)
    first, last, usable = host_range(net)
    d = {
        "input": cidr,
        "address": str(ip),
        "version": net.version,
        "network": str(net.network_address),
        "cidr": str(net),
        "prefix": net.prefixlen,
        "netmask": str(net.netmask),
        "wildcard": str(net.hostmask),
        "first_host": first,
        "last_host": last,
        "total_addresses": net.num_addresses,
        "usable_hosts": usable,
        **classify(net),
    }
    if net.version == 4:
        d["broadcast"] = None if net.prefixlen >= 31 else str(net.broadcast_address)
        d["netmask_binary"] = to_binary(net.netmask)
        d["historical_class"] = historical_class(net.network_address)
    else:
        d["broadcast"] = None
        d["compressed"] = ip.compressed
        d["exploded"] = ip.exploded
    return d


def split_count(cidr: str, count: int) -> dict:
    net, _ = parse(cidr)
    if count < 1:
        raise ValueError("count must be >= 1")
    bits = math.ceil(math.log2(count)) if count > 1 else 0
    new_prefix = net.prefixlen + bits
    if new_prefix > net.max_prefixlen:
        raise ValueError(f"{net} cannot be split into {count} subnets")
    subs = list(net.subnets(new_prefix=new_prefix))
    return {"parent": str(net), "requested": count, "new_prefix": new_prefix, "borrowed_bits": bits,
            "subnets_created": len(subs), "unused_subnets": len(subs) - count,
            "subnets": [_row(s) for s in subs[:count]]}


def split_prefix(cidr: str, prefix: int, limit: int = 1024) -> dict:
    net, _ = parse(cidr)
    if prefix < net.prefixlen or prefix > net.max_prefixlen:
        raise ValueError(f"/{prefix} must be between /{net.prefixlen} and /{net.max_prefixlen}")
    n = 2 ** (prefix - net.prefixlen)
    rows = []
    for i, s in enumerate(net.subnets(new_prefix=prefix)):
        if i >= limit:
            break
        rows.append(_row(s))
    return {"parent": str(net), "new_prefix": prefix, "subnets_total": n, "shown": len(rows), "subnets": rows}


def _row(s: Net) -> dict:
    first, last, usable = host_range(s)
    return {"cidr": str(s), "network": str(s.network_address),
            "broadcast": (str(s.broadcast_address) if s.version == 4 and s.prefixlen < 31 else None),
            "first_host": first, "last_host": last, "usable_hosts": usable, "netmask": str(s.netmask)}


def prefix_for_hosts(hosts: int, version: int = 4) -> int:
    """Smallest block (largest prefix) with at least `hosts` usable addresses."""
    if hosts < 1:
        raise ValueError("hosts must be >= 1")
    maxp = 32 if version == 4 else 128
    if version == 4:
        if hosts == 1:
            return 32
        need = hosts + 2
    else:
        need = hosts + 1
    return maxp - math.ceil(math.log2(need))


def vlsm(cidr: str, demands: list[tuple[str, int]]) -> dict:
    """Allocate largest-first, each block aligned on its own size (standard VLSM)."""
    net, _ = parse(cidr)
    order = sorted(demands, key=lambda d: -d[1])
    cursor = int(net.network_address)
    end = int(net.broadcast_address) if net.version == 4 else int(net.network_address) + net.num_addresses - 1
    out = []
    for name, hosts in order:
        p = prefix_for_hosts(hosts, net.version)
        if p < net.prefixlen:
            raise ValueError(f"{name} needs /{p} ({hosts} hosts) — larger than {net}")
        size = 2 ** (net.max_prefixlen - p)
        start = (cursor + size - 1) // size * size
        if start + size - 1 > end:
            raise ValueError(f"not enough space in {net} for {name} ({hosts} hosts, /{p})")
        sub = ipaddress.ip_network((start, p))
        row = _row(sub)
        row.update({"name": name, "hosts_needed": hosts, "wasted": row["usable_hosts"] - hosts})
        out.append(row)
        cursor = start + size
    used = sum(2 ** (net.max_prefixlen - ipaddress.ip_network(r["cidr"]).prefixlen) for r in out)
    return {"parent": str(net), "allocations": out, "addresses_used": used,
            "addresses_free": net.num_addresses - used}


def supernet(cidrs: list[str]) -> dict:
    nets = [parse(c)[0] for c in cidrs]
    collapsed = [str(n) for n in ipaddress.collapse_addresses(nets)]
    lo = min(int(n.network_address) for n in nets)
    hi = max(int(n.network_address) + n.num_addresses - 1 for n in nets)
    v = nets[0].version
    maxp = 32 if v == 4 else 128
    p = maxp - (lo ^ hi).bit_length()
    cover = ipaddress.ip_network((lo >> (maxp - p) << (maxp - p), p))
    return {"inputs": [str(n) for n in nets], "collapsed": collapsed, "smallest_covering": str(cover),
            "exact": len(collapsed) == 1}


def _print_info(d: dict) -> None:
    keys = ["cidr", "address", "network", "broadcast", "netmask", "wildcard", "first_host", "last_host",
            "total_addresses", "usable_hosts", "type", "scope", "reference"]
    if d["version"] == 4:
        keys += ["netmask_binary"]
    else:
        keys += ["compressed", "exploded"]
    for k in keys:
        v = d.get(k)
        print(f"{k:16} {v if v is not None else '-'}")
    if d["version"] == 4:
        hc = d["historical_class"]
        print(f"{'class (hist.)':16} {hc['class']} (leading bits {hc['leading_bits']}, default /{hc['default_prefix']})"
              if hc["default_prefix"] else f"{'class (hist.)':16} {hc['class']}")


def _print_rows(rows: list[dict], with_name: bool = False) -> None:
    hdr = (["name", "hosts"] if with_name else []) + ["cidr", "first_host", "last_host", "broadcast", "usable"]
    print("  ".join(f"{h:18}" for h in hdr))
    for r in rows:
        vals = ([r["name"], r["hosts_needed"]] if with_name else []) + [r["cidr"], r["first_host"], r["last_host"], r["broadcast"] or "-", r["usable_hosts"]]
        print("  ".join(f"{str(v):18}" for v in vals))


def _demand(s: str, i: int) -> tuple[str, int]:
    if "=" in s:
        n, h = s.split("=", 1)
        return n, int(h)
    return f"net{i + 1}", int(s)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("info"); p.add_argument("cidr"); p.add_argument("--json", action="store_true")
    p = sub.add_parser("split"); p.add_argument("cidr")
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--count", type=int); g.add_argument("--prefix", type=int)
    p.add_argument("--limit", type=int, default=1024); p.add_argument("--json", action="store_true")
    p = sub.add_parser("vlsm"); p.add_argument("cidr"); p.add_argument("--hosts", nargs="+", required=True)
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("supernet"); p.add_argument("cidrs", nargs="+"); p.add_argument("--json", action="store_true")
    a = ap.parse_args(argv)
    try:
        if a.cmd == "info":
            d = info(a.cidr)
            print(json.dumps(d, indent=2)) if a.json else _print_info(d)
        elif a.cmd == "split":
            d = split_count(a.cidr, a.count) if a.count is not None else split_prefix(a.cidr, a.prefix, a.limit)
            if a.json:
                print(json.dumps(d, indent=2))
            else:
                if a.count is not None:
                    print(f"{d['parent']} -> {d['requested']} subnets: borrow {d['borrowed_bits']} bits -> /{d['new_prefix']} "
                          f"({d['subnets_created']} created, {d['unused_subnets']} spare)")
                else:
                    print(f"{d['parent']} -> /{d['new_prefix']}: {d['subnets_total']} subnets (showing {d['shown']})")
                _print_rows(d["subnets"])
        elif a.cmd == "vlsm":
            d = vlsm(a.cidr, [_demand(s, i) for i, s in enumerate(a.hosts)])
            if a.json:
                print(json.dumps(d, indent=2))
            else:
                print(f"VLSM in {d['parent']} (largest first); used {d['addresses_used']}, free {d['addresses_free']}")
                _print_rows(d["allocations"], with_name=True)
        elif a.cmd == "supernet":
            d = supernet(a.cidrs)
            if a.json:
                print(json.dumps(d, indent=2))
            else:
                print(f"collapsed: {', '.join(d['collapsed'])}")
                print(f"smallest covering prefix: {d['smallest_covering']}" + ("" if d["exact"] else "  (covers extra space)"))
    except ValueError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
