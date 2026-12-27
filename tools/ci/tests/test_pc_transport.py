import io
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "core" / "cli" / "tests"))
from fake_transport import Board, Connection, Response, pc_transport


class TransportTest(unittest.TestCase):
    def setUp(self):
        self.board = Board()
        self.connection = Connection(Response())
        self.opens = 0
        self.http_calls = 0

    def http(self, host, port, timeout):
        self.assertEqual((host, port), ("frames.invalid", 8766))
        self.assertGreater(timeout, 0)
        self.http_calls += 1
        return self.connection

    def serial(self):
        self.opens += 1
        return self.board

    def exchange(self, requests, serial_port=None, url="http://frames.invalid:8766"):
        settings = {"frameUrl": url, "serialPort": serial_port}
        source = io.BytesIO(json.dumps(settings).encode() + b"\n" + requests)
        target = io.BytesIO()
        pc_transport.serve(source, target, self.http, self.serial, lambda _: None)
        return target.getvalue()

    def test_frame_reads_exact_bytes_and_closes_connection(self):
        data = self.exchange(b"FRAME\n")
        header, frame = data.removeprefix(b"READY\n").split(b"\n", 1)
        tag, age, length = header.split()
        self.assertEqual((tag, length, frame), (b"FRAME", b"4", self.connection.reply.data))
        self.assertGreaterEqual(int(age), 15)
        self.assertEqual(self.connection.requests, [("GET", "/frame")])
        self.assertTrue(self.connection.closed)
        self.assertEqual(self.opens, 0)

    def test_dry_run_cannot_open_a_board_even_on_a_bad_request(self):
        self.assertEqual(self.exchange(b"BOARD 5000 STAT\n"), b"READY\nERROR\n")
        self.assertEqual((self.opens, self.http_calls), (0, 0))

    def test_control_lines_are_set_before_open_and_replies_are_framed(self):
        response = self.exchange(b"BOARD 5000 STAT\nBOARD 5000 AVOID 120 150\n", "COM9999")
        self.assertEqual(self.board.before_open, (False, True, 115200, "COM9999", True))
        self.assertEqual(response, b"READY\nACK OK connected=1 encrypted=1 hidsub=1 down=0\nACK OK\n")
        self.assertEqual(self.board.writes, [b"STAT\n", b"AVOID 120 150\n"])
        self.assertEqual(self.opens, 1)
        self.assertTrue(self.board.closed)

    def test_bad_endpoint_or_path_never_reaches_the_factories(self):
        for url in ["file:///local", "http://a:b@frames.invalid/", "http://frames.invalid/frame",
                    "http://frames.invalid:0", "http://frames.invalid?query", "invalid"]:
            self.assertEqual(self.exchange(b"FRAME\n", url=url), b"ERROR\n")
        self.assertEqual(self.exchange(b"BOARD 5000 STAT\n", "ordinary.txt"), b"ERROR\n")
        self.assertEqual((self.opens, self.http_calls), (0, 0))

    def test_no_redirect_missing_age_oversize_bad_content_or_short_read(self):
        for status, key, value in [
            (302, "Content-Length", "4"),
            (200, "X-Frame-Age-Ms", None),
            (200, "X-Frame-Age-Ms", "-1"),
            (200, "Content-Length", "5"),
            (200, "Content-Length", "999999999"),
            (200, "Content-Type", "text/html"),
        ]:
            reply = Response()
            reply.status = status
            reply.headers[key] = value
            self.connection = Connection(reply)
            self.assertEqual(self.exchange(b"FRAME\nFRAME\n"), b"READY\nERROR\n")
            self.assertTrue(self.connection.closed)
            self.assertEqual(len(self.connection.requests), 1)

    def test_short_write_or_truncated_reply_fails_closed(self):
        self.board.lines = [b"OK"]
        self.assertEqual(self.exchange(b"BOARD 5000 STAT\n", "COM9999"), b"READY\nERROR\n")
        self.assertTrue(self.board.closed)
        self.board = Board()
        self.board.write = lambda _: 1
        self.assertEqual(self.exchange(b"BOARD 5000 STAT\n", "COM9999"), b"READY\nERROR\n")
        self.assertTrue(self.board.closed)

    def test_no_arbitrary_board_lines_or_out_of_range_coordinates(self):
        for command in [b"MOVE 1 2", b"SET hold 10", b"TAP -1 0 50", b"SWIPE 1 2 3 32768 100",
                        b"AVOID 0 0", b"STAT\rTAP 1 2 3", b"SWIPE 0 1 2 3 0", b"TAP 0 1 5000"]:
            with self.subTest(command=command):
                self.board = Board()
                requests = b"BOARD 5000 STAT\nBOARD 5000 " + command + b"\n"
                self.assertEqual(self.exchange(requests, "COM9999"), b"READY\nACK OK connected=1 encrypted=1 hidsub=1 down=0\nERROR\n")
                self.assertEqual(self.board.writes, [b"STAT\n"])
                self.assertTrue(self.board.closed)

    def test_drop_on_board_error_without_repeating_a_tap(self):
        self.board.lines += [b"ERR failed\n", b"OK\n"]
        request = (b"BOARD 5000 STAT\nBOARD 5000 AVOID 120 150\n"
                   b"BOARD 5000 TAP 45 27 50\nBOARD 5300 SWIPE 2 3 4 5 300\n")
        self.assertEqual(self.exchange(request, "COM9999"), b"READY\nACK OK connected=1 encrypted=1 hidsub=1 down=0\nACK OK\nERROR\n")
        self.assertEqual(self.board.writes, [b"STAT\n", b"AVOID 120 150\n", b"TAP 45 27 50\n"])
        self.assertTrue(self.board.closed)

    def test_initial_request_cannot_be_a_gesture(self):
        self.assertEqual(self.exchange(b"BOARD 5000 TAP 0 0 50\n", "COM9999"), b"READY\nERROR\n")
        self.assertEqual(self.opens, 0)

    def test_errors_are_redacted_and_stop_the_stream(self):
        def fail(*args, **kwargs):
            raise OSError("sensitive address")

        self.http = fail
        self.assertEqual(self.exchange(b"FRAME\nBOARD 5000 STAT\n", "COM9999"), b"READY\nERROR\n")
        self.assertEqual(self.opens, 0)


if __name__ == "__main__":
    unittest.main()
