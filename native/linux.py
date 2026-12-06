#!/usr/bin/env python3
"""Linux-only experimental system WebView transport for one bundled compute action."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import tempfile
import time
import uuid

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

RUNTIME_SHA256 = "961b37bd4adb06e9dc855b21e5877a08151d10a5fa292b727a14bbb24c4cd0b4"
ORIGIN = "about:blank"
MAX_REQUEST = 4096
MAX_REPLY = 16384

# Static, hash-allowlisted script; never interpolate user data into HTML.
# This deliberately supports only the fixture's known nodes and patch operations.
SCRIPT = r"""
"use strict";
let session = null, revision = null;
const label = document.getElementById("value");
const button = document.getElementById("button");
function requireCondition(ok) { if (!ok) throw Error("unsupported desktop proof message"); }
function property(node, name, type) {
  const item = node.properties[name];
  requireCondition(item && item.type === type);
  return item.value;
}
function deliver(message) {
  requireCondition(message.protocol === "nulang-ui-msg/1");
  if (message.type === "snapshot") {
    const doc = message.document;
    requireCondition(session === null && doc.protocol === "nulang-ui/1"
      && doc.revision === "1" && doc.root === "root" && doc.nodes.length === 3);
    const value = doc.nodes.find(n => n.id === "value" && n.kind === "text");
    const action = doc.nodes.find(n => n.id === "button" && n.kind === "button");
    requireCondition(value && action && action.actions.length === 1
      && action.actions[0].action_id === "compute" && action.actions[0].event === "click"
      && action.actions[0].placement === "server");
    const initialValue = property(value, "text", "string");
    const initialLabel = property(action, "text", "string");
    const disabled = property(action, "disabled", "bool");
    requireCondition(typeof initialValue === "string" && typeof initialLabel === "string"
      && typeof disabled === "boolean");
    session = doc.document_id; revision = doc.revision;
    label.textContent = initialValue;
    button.textContent = initialLabel;
    button.disabled = disabled;
  } else if (message.type === "patch") {
    const p = message.patch;
    requireCondition(p.protocol === "nulang-ui/1" && p.document_id === session
      && p.base_revision === revision && p.revision === "2" && p.operations.length === 3);
    const [v, b, a] = p.operations;
    requireCondition(v.op === "set_property" && v.node_id === "value" && v.name === "text"
      && v.value.type === "string" && typeof v.value.value === "string"
      && b.op === "set_property" && b.node_id === "button" && b.name === "disabled"
      && b.value.type === "bool" && b.value.value === true
      && a.op === "replace_actions" && a.node_id === "button" && a.actions.length === 0);
    label.textContent = v.value.value; button.disabled = true; revision = p.revision;
  } else { throw Error("unsupported message"); }
  document.body.dataset.revision = revision;
  return true;
}
function action(actionId) {
  return JSON.stringify({type:"invoke_action", protocol:"nulang-ui-msg/1", request:{
    document_id:session, revision, action_id:actionId, placement:"server",
    correlation_id:"corr-1", idempotency_key:"once-1", payload:{type:"null"}}});
}
button.addEventListener("click", () => {
  if (!button.disabled && session !== null) window.webkit.messageHandlers.desktop.postMessage(action("compute"));
});
"""
HASH = base64.b64encode(hashlib.sha256(SCRIPT.encode()).digest()).decode()
HTML = ('<!doctype html><html><head><meta charset="utf-8">'
        '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; '
        'script-src \'sha256-' + HASH + '\'; base-uri \'none\'; form-action \'none\'; '
        'frame-src \'none\'; connect-src \'none\'; object-src \'none\'">'
        '<title>NuLang Desktop Proof</title></head><body><h1>NuLang Desktop</h1>'
        '<p id="value"></p><button id="button" disabled>Compute</button>'
        '<script>' + SCRIPT + '</script></body></html>')

class Worker:
    def __init__(self, host, runtime):
        host = Path(host).resolve(strict=True)
        runtime = Path(runtime).resolve(strict=True)
        with runtime.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != RUNTIME_SHA256:
                raise RuntimeError("runtime does not match admitted artifact")
        self.work = tempfile.TemporaryDirectory(prefix="nulang-desktop-proof-")
        self.proc = None
        try:
            self.proc = subprocess.Popen(
                [str(host), str(runtime), uuid.uuid4().hex],
                cwd=self.work.name, env={}, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE, start_new_session=True, bufsize=0)
            self.snapshot = self.read_snapshot()
        except BaseException:
            self.close()
            raise

    def read_snapshot(self):
        deadline = time.monotonic() + 10
        data = bytearray()
        while len(data) <= MAX_REPLY:
            wait = max(0, deadline - time.monotonic())
            if not select.select([self.proc.stdout], [], [], wait)[0]:
                raise RuntimeError("snapshot timeout")
            chunk = os.read(self.proc.stdout.fileno(), 4096)
            if not chunk:
                raise RuntimeError("missing snapshot")
            data.extend(chunk)
            if b"\n" in data:
                if len(data) > MAX_REPLY or data.count(b"\n") != 1 or not data.endswith(b"\n"):
                    raise RuntimeError("invalid snapshot framing")
                return json.loads(data)
        raise RuntimeError("oversized snapshot")

    def invoke(self, message):
        data = message.encode("utf-8")
        if len(data) > MAX_REQUEST or b"\n" in data or b"\r" in data:
            raise RuntimeError("invalid request framing")
        try:
            stdout, _stderr = self.proc.communicate(data + b"\n", timeout=10)
        except subprocess.TimeoutExpired:
            self.close()
            raise RuntimeError("runtime deadline exceeded") from None
        if self.proc.returncode != 0:
            if stdout:
                raise RuntimeError("unexpected output on denied request")
            return None
        if len(stdout) > MAX_REPLY or stdout.count(b"\n") != 1 or not stdout.endswith(b"\n"):
            raise RuntimeError("invalid patch framing")
        return json.loads(stdout)

    def close(self):
        proc = self.proc
        if proc is not None:
            if proc.poll() is None:
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                proc.wait(timeout=5)
            for stream in (proc.stdin, proc.stdout, proc.stderr):
                if stream is not None:
                    stream.close()
        self.work.cleanup()

class Desktop:
    def __init__(self, worker, mode):
        self.worker = worker
        self.mode = mode
        self.loaded = False
        self.initial_allowed = False
        self.consumed = False
        self.blocked = 0
        self.result = 1
        self.manager = WebKit2.UserContentManager()
        if not self.manager.register_script_message_handler("desktop"):
            raise RuntimeError("IPC registration failed")
        self.manager.connect("script-message-received::desktop", self.message)
        self.context = WebKit2.WebContext.new_ephemeral()
        self.context.set_sandbox_enabled(True)
        self.view = WebKit2.WebView(web_context=self.context, user_content_manager=self.manager)
        settings = self.view.get_settings()
        settings.set_javascript_can_open_windows_automatically(False)
        settings.set_enable_developer_extras(False)
        settings.set_allow_file_access_from_file_urls(False)
        settings.set_allow_universal_access_from_file_urls(False)
        settings.set_enable_html5_local_storage(False)
        settings.set_enable_html5_database(False)
        self.view.connect("decide-policy", self.policy)
        self.view.connect("load-changed", self.load_changed)
        self.view.connect("load-failed", self.load_failed)
        self.view.connect("create", lambda *_: None)
        self.window = Gtk.Window(title="NuLang Desktop Proof")
        self.window.set_default_size(500, 300)
        self.window.add(self.view)
        self.window.connect("destroy", self.closed)
        self.window.show_all()
        self.view.load_html(HTML, ORIGIN)
        if mode:
            GLib.timeout_add_seconds(25, self.timeout)

    def closed(self, *_):
        if not self.mode:
            self.result = 0
        Gtk.main_quit()

    def finish(self, ok, message):
        self.result = 0 if ok else 1
        print(message, flush=True)
        Gtk.main_quit()

    def timeout(self):
        self.finish(False, "FAIL native deadline")
        return False

    def policy(self, _view, decision, kind):
        if kind == WebKit2.PolicyDecisionType.NAVIGATION_ACTION:
            uri = decision.get_navigation_action().get_request().get_uri()
            if not self.loaded and not self.initial_allowed and uri == ORIGIN:
                self.initial_allowed = True
                decision.use()
                return True
        self.blocked += 1
        decision.ignore()
        return True

    def load_failed(self, _view, _event, uri, error):
        self.finish(False, f"FAIL load {uri}: {error}")
        return True

    def js(self, code, done=None):
        def callback(view, result, _data):
            try:
                value = view.evaluate_javascript_finish(result)
                if done:
                    done(value)
            except Exception as error:
                self.finish(False, f"FAIL JS: {error}")
        self.view.evaluate_javascript(code, -1, None, None, None, callback, None)

    def deliver(self, message, done):
        # Serialize as a JS string argument, not executable data/HTML.
        self.js("deliver(JSON.parse(" + json.dumps(json.dumps(message, ensure_ascii=True)) + "))",
                lambda v: done() if v.is_boolean() and v.to_boolean()
                else self.finish(False, "FAIL document delivery"))

    def load_changed(self, view, event):
        if event != WebKit2.LoadEvent.FINISHED:
            return
        if self.loaded or view.get_uri() != ORIGIN:
            self.finish(False, "FAIL unexpected document")
            return
        self.loaded = True
        self.deliver(self.worker.snapshot, self.after_snapshot)

    def after_snapshot(self):
        if self.mode == "click":
            self.js("document.getElementById('button').click()")
        elif self.mode == "denied":
            self.js("window.webkit.messageHandlers.desktop.postMessage(action('filesystem')); true")
        elif self.mode == "navigation":
            self.js("location.href='data:text/html,<script>window.hostile=true</script>'")
            GLib.timeout_add(600, self.check_navigation)

        elif self.mode == "frame":
            self.js("window.frameDenied=false;"
                    "document.addEventListener('securitypolicyviolation', e => {"
                    "if(e.effectiveDirective==='frame-src')window.frameDenied=true;});"
                    "const frame=document.createElement('iframe');"
                    "frame.src='data:text/html,<script>window.webkit.messageHandlers.desktop.postMessage(1)</script>';"
                    "document.body.appendChild(frame);true")
            GLib.timeout_add(600, self.check_frame)

    def check_frame(self):
        def done(value):
            if self.consumed or not value.is_boolean() or not value.to_boolean():
                self.finish(False, "FAIL untrusted frame was not denied")
            else:
                self.check_state("frame", "1", "0")
        self.js("window.frameDenied===true", done)
        return False

    def check_navigation(self):
        if self.blocked < 1 or self.view.get_uri() != ORIGIN or self.consumed:
            self.finish(False, "FAIL untrusted navigation was not denied")
        else:
            self.check_state("navigation", "1", "0")
        return False

    def message(self, _manager, result):
        # WebKitGTK 4.1 script-message signals lack a trustworthy frame-origin
        # field. Authority comes ONLY from the isolated, immutable document,
        # denied navigation/frames, and single private worker/session.
        if not self.loaded or self.view.get_uri() != ORIGIN or self.consumed:
            self.finish(False, "FAIL unauthorized IPC source or replay")
            return
        self.consumed = True
        try:
            value = result.get_js_value()
            if not value.is_string():
                raise RuntimeError("non-string request")
            patch = self.worker.invoke(value.to_string())
            if patch is None:
                if self.mode == "denied":
                    self.check_state("denied", "1", "0")
                else:
                    self.finish(False, "FAIL action denied")
            else:
                self.deliver(patch, self.after_patch)
        except Exception as error:
            self.finish(False, f"FAIL IPC: {error}")

    def after_patch(self):
        if self.mode == "click":
            self.check_state("click", "2", "42")
        elif self.mode:
            self.finish(False, "FAIL unexpected patch")

    def check_state(self, name, revision, value):
        def done(result):
            state = json.loads(result.to_string())
            good = (state["revision"] == revision and state["value"] == value
                    and state["uri"] == ORIGIN and not state["hostile"]
                    and (name != "click" or state["disabled"]))
            self.finish(good, f"{'PASS' if good else 'FAIL'} native {name}: "
                        f"revision={state['revision']} value={state['value']}")
        self.js("JSON.stringify({revision:document.body.dataset.revision,"
                "value:document.getElementById('value').textContent,"
                "disabled:document.getElementById('button').disabled,"
                "uri:location.href,hostile:window.hostile===true})", done)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", required=True)
    parser.add_argument("--runtime", required=True)
    parser.add_argument("--self-test", choices=["click", "denied", "navigation", "frame"])
    args = parser.parse_args()
    worker = Worker(args.host, args.runtime)
    try:
        desktop = Desktop(worker, args.self_test)
        Gtk.main()
        return desktop.result
    finally:
        worker.close()

if __name__ == "__main__":
    raise SystemExit(main())
