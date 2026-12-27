"""Runs in a cell: what scripts there expect of Python."""

import datetime
import importlib
import json
import math
import os
import pathlib
import shutil
import sys
import tempfile
import time
import unittest

import cellsh

MODULES = """argparse ast asyncio base64 bisect cmath collections configparser contextlib csv dataclasses decimal
enum fractions functools glob gzip hashlib heapq html inspect io itertools logging operator pickle queue random re
signal statistics string struct textwrap timeit tomllib traceback typing uuid xml.etree.ElementTree zlib"""


class Library(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = pathlib.Path(folder.name)

    def test_the_modules_are_there(self):
        for name in MODULES.split():
            with self.subTest(name):
                importlib.import_module(name)

    def test_files(self):
        one, two = self.folder / "one", self.folder / "two"
        one.write_text(json.dumps({"celsius": 21.5}))
        os.replace(one, two)
        self.assertEqual((json.loads(two.read_text()), one.exists()), ({"celsius": 21.5}, False))
        with open(two, "r+") as file:
            file.truncate(2)
            os.fsync(file.fileno())
        self.assertEqual(two.read_text(), '{"')
        with open(two, "a") as file:
            file.write("x")
        shutil.copy2(two, one)
        shutil.copytree(self.folder, self.folder / "a" / "b", ignore=lambda *_: ["a"])
        shutil.move(self.folder / "a", self.folder / "c")
        self.assertEqual((self.folder / "c" / "b" / "one").read_text(), '{"x')
        self.assertRaises(FileNotFoundError, shutil.copymode, self.folder / "none", one)

    def test_time(self):
        start = time.monotonic()
        time.sleep(0.2)
        self.assertGreaterEqual(time.monotonic() - start, 0.2)
        self.assertGreater(datetime.datetime.now().year, 2025)
        self.assertEqual(round(math.sin(1), 6), 0.841471)

    def test_nothing_leads_out(self):
        import socket
        import subprocess

        self.assertRaises(OSError, socket.create_connection, ("127.0.0.1", 1))
        self.assertRaises(OSError, subprocess.run, ["ls"])
        self.assertFalse(os.path.exists("/etc/passwd"))

    def test_requests_need_a_rule(self):
        self.assertRaises(PermissionError, cellsh.get, "https://example.com/")
        self.assertRaises(PermissionError, cellsh.put, "https://example.com/", {"percent": 1})
        self.assertRaises(ValueError, cellsh.put, "https://example.com/", float("nan"))
        self.assertRaises(ValueError, cellsh.request, "PUT", "https://example.com/", 1, body="1")

    def test_commands(self):
        self.assertEqual(cellsh.run("echo åäö; exit 4"), (4, "åäö\n"))


if __name__ == "__main__":
    unittest.main(argv=sys.argv[:1])
