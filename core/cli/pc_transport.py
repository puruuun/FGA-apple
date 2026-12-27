"""Byte transport for the Rust PC runner. Only the runner decides what to press."""

import json
import re
import sys
import time
from urllib.parse import urlsplit

MAX_FRAME = 16 * 1024 * 1024
PORT = re.compile(r"COM[1-9][0-9]*|/dev/(?:tty[A-Za-z0-9._-]+|cu\.[A-Za-z0-9._-]+)")


def endpoint(url):
    parsed = urlsplit(url)
    if (parsed.scheme != "http" or not parsed.hostname or parsed.username is not None
            or parsed.port == 0 or parsed.path not in ("", "/") or parsed.query
            or parsed.fragment or any(c.isspace() for c in url)):
        raise ValueError
    return parsed.hostname, parsed.port or 80


def frame(connect, address):
    conn = connect(*address, timeout=5)
    try:
        conn.request("GET", "/frame")
        response = conn.getresponse()
        if response.status != 200 or response.getheader("Content-Type") != "image/jpeg":
            raise ValueError
        size = int(response.getheader("Content-Length"))
        age = int(response.getheader("X-Frame-Age-Ms"))
        if not 0 < size <= MAX_FRAME or age < 0:
            raise ValueError
        data = response.read(size)
        if len(data) != size:
            raise EOFError
        return f"FRAME {age} {size}\n".encode() + data
    finally:
        conn.close()


def validate_command(line):
    if line == b"STAT":
        return
    name, *fields = line.split(b" ")
    if not fields or not all(f.isdigit() and len(f) <= 5 for f in fields):
        raise ValueError
    values = [int(f) for f in fields]
    if name == b"AVOID" and len(values) == 2 and 0 <= values[0] < values[1] <= 32767:
        return
    if name == b"TAP" and len(values) == 3 and max(values[:2]) <= 32767 and values[2] < 5000:
        return
    if (name == b"SWIPE" and len(values) == 5 and max(values[:4]) <= 32767
            and 0 < values[4] <= 60000):
        return
    raise ValueError


def open_board(create, name, sleep):
    port = create()
    try:
        port.port = name
        port.exclusive = True
        port.baudrate = 115200
        port.timeout = 0.2
        port.write_timeout = 1
        # The ESP32-C3 treats RTS as reset. Set both lines before open (Board.kt).
        port.rts = False
        port.dtr = True
        port.open()
        sleep(0.3)
        port.reset_input_buffer()
        return port
    except Exception:
        port.close()
        raise


def send(port, line, timeout_ms):
    deadline = time.monotonic() + timeout_ms / 1000
    if port.write(line + b"\n") != len(line) + 1:
        raise OSError
    while time.monotonic() < deadline:
        raw = port.readline(513)
        if not raw:
            continue
        if len(raw) > 512 or not raw.endswith(b"\n"):
            raise ValueError
        reply = raw.rstrip(b"\r\n")
        if reply == b"OK" or reply.startswith(b"OK "):
            if not reply.isascii() or b"\r" in reply or time.monotonic() > deadline:
                raise ValueError
            return b"ACK " + reply + b"\n"
        if reply.startswith(b"ERR"):
            raise OSError
    raise TimeoutError


def serve(source, target, http_factory, serial_factory, sleep):
    board = None
    try:
        config = json.loads(source.readline(4097))
        address = endpoint(config["frameUrl"])
        name = config["serialPort"]
        if name is not None and not PORT.fullmatch(name):
            raise ValueError
        target.write(b"READY\n")
        target.flush()
        while request := source.readline(129):
            if len(request) > 128 or not request.endswith(b"\n"):
                raise ValueError
            if request == b"FRAME\n":
                response = frame(http_factory, address)
            else:
                verb, timeout, line = request[:-1].split(b" ", 2)
                if (verb != b"BOARD" or name is None or not timeout.isdigit()
                        or not 0 < int(timeout) <= 65000):
                    raise ValueError
                validate_command(line)
                if board is None:
                    if line != b"STAT":
                        raise ValueError
                    board = open_board(serial_factory, name, sleep)
                response = send(board, line, int(timeout))
            target.write(response)
            target.flush()
    except Exception:
        target.write(b"ERROR\n")
        target.flush()
    finally:
        if board is not None:
            board.close()


def serial_port():
    import serial
    return serial.Serial()


if __name__ == "__main__":
    from http.client import HTTPConnection
    serve(sys.stdin.buffer, sys.stdout.buffer, HTTPConnection, serial_port, time.sleep)
