"""In-memory endpoints shared by the Python unit tests and the Rust pipe test."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pc_transport


class Response:
    def __init__(self):
        self.status = 200
        self.headers = {
            "Content-Length": "4",
            "Content-Type": "image/jpeg",
            "X-Frame-Age-Ms": "15",
        }
        self.data = b"\xff\xd8\xff\xd9"

    def getheader(self, name, default=None):
        return self.headers.get(name, default)

    def read(self, length):
        return self.data[:length]


class Connection:
    def __init__(self, reply):
        self.reply = reply
        self.requests = []
        self.closed = False

    def request(self, method, path):
        self.requests.append((method, path))

    def getresponse(self):
        return self.reply

    def close(self):
        self.closed = True


class Board:
    def __init__(self):
        self.before_open = None
        self.lines = [b"boot\r\n", b"OK connected=1 encrypted=1 hidsub=1 down=0\r\n", b"OK\n"]
        self.writes = []
        self.closed = False

    def open(self):
        self.before_open = (self.rts, self.dtr, self.baudrate, self.port, getattr(self, "exclusive", None))

    def reset_input_buffer(self):
        pass

    def write(self, payload):
        self.writes.append(payload)
        return len(payload)

    def readline(self, size):
        return self.lines.pop(0)[:size]

    def close(self):
        self.closed = True


def serve_fakes():
    """Exercise both sides of the pipe with no possible device factory."""
    board = Board()
    board.lines.extend([b"OK\n", b"OK\n"])
    pc_transport.serve(sys.stdin.buffer, sys.stdout.buffer,
                       lambda *args, **kwargs: Connection(Response()),
                       lambda: board, lambda _: None)


if __name__ == "__main__":
    serve_fakes()
