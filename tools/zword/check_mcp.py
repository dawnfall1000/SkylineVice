"""Smoke-test the registered Codex stdio server with a known named retail call."""
import json
import subprocess
import sys
import threading

from retail import ID, code_bytes


def main():
    config = json.load(sys.stdin)
    transport = config["transport"]
    if not config["enabled"] or transport["type"] != "stdio":
        raise RuntimeError("expected an enabled stdio server")
    with subprocess.Popen([transport["command"], *transport["args"]], text=True,
                          encoding="utf-8", stdin=subprocess.PIPE, stdout=subprocess.PIPE) as p:
        timer = threading.Timer(60, p.kill)
        timer.start()

        def request(n, method, params):
            message = dict(jsonrpc="2.0", method=method, params=params)
            if n is not None:
                message["id"] = n
            print(json.dumps(message), file=p.stdin, flush=True)
            if n is not None:
                for line in p.stdout:
                    reply = json.loads(line)
                    if reply.get("id") != n:
                        continue
                    if "error" in reply or reply["result"].get("isError"):
                        raise RuntimeError(str(reply)[:500])
                    return reply["result"]
                raise RuntimeError("MCP server exited or timed out")

        def invoke(n, tool, **args):
            result = request(n, "tools/call", dict(name=tool, arguments=args))
            return result.get("structuredContent") or json.loads(result["content"][0]["text"])

        try:
            init = request(1, "initialize", dict(protocolVersion="2025-06-18", capabilities={},
                                                 clientInfo=dict(name="skyline-smoke", version="1")))
            request(None, "notifications/initialized", {})
            catalog = request(2, "tools/list", {})["tools"]
            tools = {t["name"] for t in catalog}
            if not {"decompile", "read_decompilation", "discover_tools", "invoke_read_tool"} <= tools:
                raise RuntimeError("missing compact analysis tools")
            args = dict(binary_id=ID, address="0x31cb40", assume_entry=True, max_bytes=1400)
            page = invoke(3, "decompile", **args)
            name = page["annotations"]["function"]["name"]
            if (page["binary_id"] != ID or name != "DrawModelGeometryByMaterialSelection"
                    or not page["pseudocode"] or page["complete_text"]):
                raise RuntimeError("expected annotated first page of PS5 0031CB40")
            cursor = page["next_offset"]
            if not isinstance(cursor, int) or cursor < 1:
                raise RuntimeError("missing next page")
            pin = dict(binary_id=ID, address=args["address"],
                       artifact_id=page["decompilation"]["artifact_id"])
            more = invoke(4, "read_decompilation", **pin, offset=cursor, limit=8)
            if (any(more[k] != v for k, v in pin.items()) or more["offset"] != cursor
                    or more["graph_artifact_id"] != page["decompilation"]["graph_artifact_id"]
                    or not more["lines"]):
                raise RuntimeError("second page was stale or changed artifact")
            source = next((line["source"] for line in more["lines"] if line.get("source")), None)
            if not source or code_bytes(int(source["address"], 16), source["size"])[1].hex() != source["bytes"]:
                raise RuntimeError("missing or mismatched ELF source bytes")
            diagnostic = "read_decompilation_diagnostics"
            schema = invoke(5, "discover_tools", name=diagnostic)
            if schema["tool"]["name"] != diagnostic:
                raise RuntimeError("missing pinned diagnostics")
            reasons = invoke(6, "invoke_read_tool", name=diagnostic, arguments=dict(pin, limit=2))
            if any(reasons[k] != v for k, v in pin.items()):
                raise RuntimeError("diagnostics changed artifact")
            size = len(json.dumps(catalog, separators=(",", ":")).encode())
            print(init["serverInfo"], len(tools), "tools", size, "bytes")
            print(name, page["analysis_status"], "two pages verified", "cursor", cursor)
            print("ELF verified", source["address"], "unknowns", reasons["unknown_count"])
        finally:
            p.stdin.close()
            try:
                p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                p.kill()
            timer.cancel()


if __name__ == "__main__":
    main()
