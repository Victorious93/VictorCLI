"""Exercise the compiled Linux CLI against a disposable Ollama stand-in."""
import json
import os
import pty
import subprocess
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, body):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(body).encode())

    def do_GET(self):
        if self.path != "/api/tags":
            return self.send_error(404)
        if self.server.redirect:
            self.send_response(307)
            self.send_header("Location", "/destination")
            self.end_headers()
            return
        self.reply({"models": self.server.models})

    def do_POST(self):
        if self.path != "/api/chat":
            return self.send_error(404)
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.calls.append(data)
        ok = data["messages"][-1]["content"] != "fail"
        self.reply({"done": ok, "message": {"role": "assistant", "content": "ok"}})


class Cli(unittest.TestCase):
    def setUp(self):
        self.server = HTTPServer(("127.0.0.1", 0), Handler)
        self.server.models = [{"name": "test:latest"}, {"name": "big:cloud"},
                              {"name": "alias", "remote_host": "https://example.org"}]
        self.server.calls = []
        self.server.redirect = False
        threading.Thread(target=self.server.serve_forever, args=(0.01,), daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def cli(self, *args, **kwargs):
        return subprocess.run(["target/debug/victor", *args], capture_output=True,
                              text=True, timeout=5, env={"VICTOR_PORT": str(self.server.server_port),
                              "HTTP_PROXY": "http://127.0.0.1:1"}, **kwargs)

    def test_models(self):
        self.assertEqual(self.cli("models", "list").stdout, "test:latest\n")
        self.assertNotEqual(self.cli("--model", "alias", "hello").returncode, 0)
        self.assertFalse(self.server.calls)

    def test_pipe(self):
        result = self.cli("--model", "test", "--stdin", "review", input="diff")
        self.assertEqual(result.stdout, "ok\n", result.stderr)
        self.assertEqual(self.server.calls, [{"model": "test:latest", "stream": False,
                         "messages": [{"role": "user", "content": "review\n\ndiff"}]}])

    def test_history_and_recovery(self):
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        self.addCleanup(os.close, slave)
        os.write(master, b"first\nfail\nsecond\n/clear\nthird\n/exit\n")
        result = self.cli(stdin=slave)
        self.assertEqual(result.stdout, "ok\nok\nok\n", result.stderr)
        self.assertEqual([[m["content"] for m in c["messages"]] for c in self.server.calls],
                         [["first"], ["first", "ok", "fail"], ["first", "ok", "second"], ["third"]])

    def test_redirect(self):
        self.server.redirect = True
        self.assertIn("Unexpected model catalog status", self.cli("hello").stderr)
        self.assertFalse(self.server.calls)

    def test_ambiguous(self):
        self.server.models.append({"name": "other"})
        self.assertIn("Multiple models", self.cli("hello").stderr)
        self.assertEqual(self.cli("--model", "other", "hello").stdout, "ok\n")

    def test_limits(self):
        self.assertNotEqual(self.cli("--stdin", "review", input="x"*65536).returncode, 0)
        self.assertFalse(self.server.calls)


if __name__ == "__main__":
    unittest.main()
