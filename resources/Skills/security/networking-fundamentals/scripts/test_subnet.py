#!/usr/bin/env python3
"""Tests for subnet.py. Run: python3 test_subnet.py"""
import io
import json
import os
import sys
import unittest
from contextlib import redirect_stdout, redirect_stderr

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import subnet as s  # noqa: E402


class InfoTests(unittest.TestCase):
    def test_slash26_worked_example(self):
        d = s.info("192.168.10.77/26")
        self.assertEqual(d["network"], "192.168.10.64")
        self.assertEqual(d["broadcast"], "192.168.10.127")
        self.assertEqual(d["netmask"], "255.255.255.192")
        self.assertEqual(d["wildcard"], "0.0.0.63")
        self.assertEqual((d["first_host"], d["last_host"]), ("192.168.10.65", "192.168.10.126"))
        self.assertEqual((d["total_addresses"], d["usable_hosts"]), (64, 62))
        self.assertEqual(d["scope"], "private")
        self.assertEqual(d["reference"], "RFC 1918")
        self.assertEqual(d["historical_class"]["class"], "C")
        self.assertEqual(d["netmask_binary"], "11111111.11111111.11111111.11000000")

    def test_slash20(self):
        d = s.info("172.16.35.10/20")
        self.assertEqual((d["network"], d["broadcast"]), ("172.16.32.0", "172.16.47.255"))
        self.assertEqual(d["usable_hosts"], 4094)
        self.assertEqual(d["historical_class"]["class"], "B")

    def test_netmask_notation_and_bare_ip(self):
        self.assertEqual(s.info("10.1.2.3/255.255.255.0")["cidr"], "10.1.2.0/24")
        d = s.info("8.8.8.8")
        self.assertEqual((d["prefix"], d["usable_hosts"], d["scope"]), (32, 1, "public"))

    def test_slash31_and_slash32(self):
        d = s.info("10.0.0.0/31")
        self.assertEqual((d["usable_hosts"], d["broadcast"], d["first_host"], d["last_host"]), (2, None, "10.0.0.0", "10.0.0.1"))
        self.assertEqual(s.info("10.0.0.9/32")["usable_hosts"], 1)

    def test_special_ranges(self):
        cases = {
            "127.0.0.1/8": "loopback", "169.254.169.254/32": "link-local", "100.64.1.1/10": "shared CGNAT",
            "192.0.2.10/24": "documentation (TEST-NET-1)", "198.51.100.1/24": "documentation (TEST-NET-2)",
            "203.0.113.5/24": "documentation (TEST-NET-3)", "224.0.0.251/32": "multicast",
            "255.255.255.255/32": "limited broadcast", "240.0.0.1/4": "reserved (former class E)",
            "198.18.0.1/15": "benchmarking", "0.0.0.0/8": "this-network", "172.31.255.1/12": "private",
        }
        for cidr, label in cases.items():
            self.assertEqual(s.info(cidr)["type"], label, cidr)
        self.assertEqual(s.info("172.32.0.1/16")["scope"], "public", "just outside 172.16/12")
        self.assertEqual(s.info("0.0.0.0/0")["scope"], "mixed")

    def test_historical_classes(self):
        for ip, cls in {"10.0.0.0": "A", "126.1.1.1": "A", "128.0.0.0": "B", "191.255.0.0": "B",
                        "192.0.0.0": "C", "223.1.1.1": "C", "224.0.0.1": "D (multicast)", "250.0.0.1": "E (reserved)"}.items():
            self.assertEqual(s.historical_class(s.parse(ip)[0].network_address)["class"], cls, ip)

    def test_ipv6(self):
        d = s.info("2001:db8:abcd:0012:0000:0000:0000:0001/64")
        self.assertEqual(d["network"], "2001:db8:abcd:12::")
        self.assertEqual(d["compressed"], "2001:db8:abcd:12::1")
        self.assertEqual(d["type"], "documentation")
        self.assertIsNone(d["broadcast"])
        self.assertEqual(d["total_addresses"], 2 ** 64)
        for cidr, label in {"::1/128": "loopback", "fe80::1/64": "link-local", "fd12:3456::1/48": "unique local (ULA, private)",
                            "ff02::1/128": "multicast", "2606:4700::1111/128": "global unicast (public)",
                            "::ffff:192.0.2.1/128": "IPv4-mapped", "64:ff9b::1/96": "NAT64 well-known prefix"}.items():
            self.assertEqual(s.info(cidr)["type"], label, cidr)

    def test_invalid(self):
        with self.assertRaises(ValueError):
            s.info("300.1.1.1/24")
        err = io.StringIO()
        with redirect_stderr(err):
            self.assertEqual(s.main(["info", "10.0.0.0/33"]), 2)


class SplitTests(unittest.TestCase):
    def test_split_count_rounds_up(self):
        d = s.split_count("10.0.0.0/24", 6)
        self.assertEqual((d["new_prefix"], d["borrowed_bits"], d["subnets_created"], d["unused_subnets"]), (27, 3, 8, 2))
        self.assertEqual([r["cidr"] for r in d["subnets"]],
                         ["10.0.0.0/27", "10.0.0.32/27", "10.0.0.64/27", "10.0.0.96/27", "10.0.0.128/27", "10.0.0.160/27"])
        self.assertEqual(d["subnets"][0]["usable_hosts"], 30)

    def test_split_prefix(self):
        d = s.split_prefix("192.168.0.0/22", 24)
        self.assertEqual(d["subnets_total"], 4)
        self.assertEqual(d["subnets"][-1]["cidr"], "192.168.3.0/24")
        self.assertEqual(d["subnets"][-1]["broadcast"], "192.168.3.255")

    def test_split_limits(self):
        with self.assertRaises(ValueError):
            s.split_prefix("10.0.0.0/24", 23)
        with self.assertRaises(ValueError):
            s.split_count("10.0.0.0/31", 4)
        self.assertEqual(s.split_prefix("10.0.0.0/8", 24, limit=5)["shown"], 5)


class VlsmTests(unittest.TestCase):
    def test_prefix_for_hosts(self):
        self.assertEqual(s.prefix_for_hosts(100), 25)   # 128-2 = 126 >= 100
        self.assertEqual(s.prefix_for_hosts(126), 25)
        self.assertEqual(s.prefix_for_hosts(127), 24)
        self.assertEqual(s.prefix_for_hosts(2), 30)
        self.assertEqual(s.prefix_for_hosts(1), 32)
        self.assertEqual(s.prefix_for_hosts(60), 26)

    def test_classic_vlsm(self):
        d = s.vlsm("192.168.1.0/24", [("WAN", 2), ("Sales", 100), ("Ops", 20), ("Eng", 50)])
        got = [(r["name"], r["cidr"]) for r in d["allocations"]]
        self.assertEqual(got, [("Sales", "192.168.1.0/25"), ("Eng", "192.168.1.128/26"),
                               ("Ops", "192.168.1.192/27"), ("WAN", "192.168.1.224/30")])
        self.assertEqual(d["addresses_used"], 128 + 64 + 32 + 4)
        self.assertEqual(d["addresses_free"], 256 - 228)
        self.assertEqual(d["allocations"][0]["wasted"], 26)

    def test_vlsm_overflow(self):
        with self.assertRaises(ValueError):
            s.vlsm("192.168.1.0/24", [("A", 200), ("B", 100)])

    def test_vlsm_cli(self):
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(s.main(["vlsm", "10.10.0.0/23", "--hosts", "LAN=200", "Guests=60", "--json"]), 0)
        d = json.loads(out.getvalue())
        self.assertEqual([(a["name"], a["cidr"]) for a in d["allocations"]],
                         [("LAN", "10.10.0.0/24"), ("Guests", "10.10.1.0/26")])
        err = io.StringIO()
        with redirect_stderr(err), redirect_stdout(io.StringIO()):
            self.assertEqual(s.main(["vlsm", "10.10.0.0/23", "--hosts", "300", "60"]), 2)
        self.assertIn("not enough space", err.getvalue())


class SupernetTests(unittest.TestCase):
    def test_exact_aggregate(self):
        d = s.supernet(["192.168.0.0/24", "192.168.1.0/24", "192.168.2.0/24", "192.168.3.0/24"])
        self.assertEqual(d["collapsed"], ["192.168.0.0/22"])
        self.assertTrue(d["exact"])

    def test_non_contiguous(self):
        d = s.supernet(["10.0.1.0/24", "10.0.3.0/24"])
        self.assertEqual(d["smallest_covering"], "10.0.0.0/22")
        self.assertFalse(d["exact"])


class CliTests(unittest.TestCase):
    def test_info_text_and_json(self):
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(s.main(["info", "10.0.0.130/25"]), 0)
        self.assertIn("10.0.0.255", out.getvalue())
        out = io.StringIO()
        with redirect_stdout(out):
            s.main(["info", "10.0.0.130/25", "--json"])
        self.assertEqual(json.loads(out.getvalue())["first_host"], "10.0.0.129")


if __name__ == "__main__":
    unittest.main(verbosity=2)
