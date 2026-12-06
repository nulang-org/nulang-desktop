"""Bounded, private Linux worker transport. No renderer or protocol fork."""
import hashlib
import json
import os
from pathlib import Path
import selectors
import signal
import subprocess
import tempfile
import time
import uuid

RUNTIME_SHA256 = "961b37bd4adb06e9dc855b21e5877a08151d10a5fa292b727a14bbb24c4cd0b4"
MAX_REQUEST = 4096
MAX_REPLY = 16384
MAX_STDERR = 16384
DEADLINE_SECONDS = 10

def strict_json(data):
    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise RuntimeError("duplicate JSON key")
            result[key] = value
        return result
    def invalid_constant(_value):
        raise RuntimeError("nonfinite JSON value")
    try:
        value = json.loads(data.decode("utf-8"), object_pairs_hook=unique,
                           parse_constant=invalid_constant)
    except (UnicodeError, ValueError, RecursionError) as error:
        raise RuntimeError("invalid worker JSON") from error
    if not isinstance(value, dict):
        raise RuntimeError("worker reply must be an object")
    return value

class Worker:
    def __init__(self, host, runtime):
        host = Path(host).resolve(strict=True)
        args = [str(host)]
        if runtime is not None:
            runtime = Path(runtime).resolve(strict=True)
            with runtime.open("rb") as stream:
                if hashlib.file_digest(stream, "sha256").hexdigest() != RUNTIME_SHA256:
                    raise RuntimeError("runtime does not match admitted artifact")
            args.append(str(runtime))
        args.append(uuid.uuid4().hex)
        self.work = tempfile.TemporaryDirectory(prefix="nulang-desktop-proof-")
        self.proc = None
        self.closed = False
        self.finished = False
        self.invoked = False
        self.stderr_count = 0
        try:
            self.proc = subprocess.Popen(
                args,
                cwd=self.work.name, env={}, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE, start_new_session=True, bufsize=0)
            self.snapshot = self.exchange(None)
        except BaseException:
            self.close()
            raise

    def exchange(self, request):
        """Bound reads before allocation, drain both pipes, and close on any failure."""
        proc = self.proc
        deadline = time.monotonic() + DEADLINE_SECONDS
        output = bytearray()
        offset = 0
        with selectors.DefaultSelector() as sel:
            for stream, kind in ((proc.stdout, "stdout"), (proc.stderr, "stderr")):
                if not stream.closed:
                    os.set_blocking(stream.fileno(), False)
                    sel.register(stream, selectors.EVENT_READ, kind)
            if request is not None:
                os.set_blocking(proc.stdin.fileno(), False)
                sel.register(proc.stdin, selectors.EVENT_WRITE, "stdin")
            while sel.get_map():
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise RuntimeError("runtime deadline exceeded")
                ready = sel.select(remaining)
                if not ready:
                    raise RuntimeError("runtime deadline exceeded")
                for key, _mask in ready:
                    stream, kind = key.fileobj, key.data
                    if kind == "stdin":
                        try:
                            offset += os.write(stream.fileno(), request[offset:])
                        except BlockingIOError:
                            continue
                        except BrokenPipeError as error:
                            raise RuntimeError("worker closed request pipe") from error
                        if offset == len(request):
                            sel.unregister(stream)
                            stream.close()
                        continue
                    try:
                        chunk = os.read(stream.fileno(), 4096)
                    except BlockingIOError:
                        continue
                    if not chunk:
                        sel.unregister(stream)
                        stream.close()
                        if request is None and kind == "stdout":
                            raise RuntimeError("missing snapshot")
                        continue
                    if kind == "stderr":
                        self.stderr_count += len(chunk)
                        if self.stderr_count > MAX_STDERR:
                            raise RuntimeError("oversized stderr")
                        continue
                    if len(output) + len(chunk) > MAX_REPLY:
                        raise RuntimeError("oversized stdout")
                    output.extend(chunk)
                    if request is None and b"\n" in output:
                        return self.parse_line(output)
        if request is None:
            raise RuntimeError("missing snapshot")
        try:
            code = proc.wait(timeout=max(0, deadline - time.monotonic()))
        except subprocess.TimeoutExpired as error:
            raise RuntimeError("runtime deadline exceeded") from error
        self.finished = True
        if code != 0:
            if output:
                raise RuntimeError("unexpected output on denied request")
            return None
        return self.parse_line(output)

    @staticmethod
    def parse_line(data):
        if data.count(b"\n") != 1 or not data.endswith(b"\n"):
            raise RuntimeError("invalid worker reply framing")
        return strict_json(data[:-1])

    def invoke(self, message):
        if self.closed or self.invoked:
            raise RuntimeError("worker action already consumed")
        self.invoked = True
        try:
            data = message.encode("utf-8")
            if len(data) > MAX_REQUEST or b"\n" in data or b"\r" in data:
                raise RuntimeError("invalid request framing")
            return self.exchange(data + b"\n")
        except BaseException:
            self.close()
            raise

    def close(self):
        if self.closed:
            return
        self.closed = True
        try:
            proc = self.proc
            if proc is not None:
                # On failure the original group can still hold pipes even if its
                # leader already exited. Never leave owned descendants running.
                if not self.finished:
                    try:
                        os.killpg(proc.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                proc.wait(timeout=5)
                for stream in (proc.stdin, proc.stdout, proc.stderr):
                    if stream is not None:
                        stream.close()
        finally:
            self.work.cleanup()
