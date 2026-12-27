"""Discover and call a tool on the kit's local, stateless JSON HTTP server."""

import argparse
import http.client
import ipaddress
import json
import sys
from contextlib import closing
from urllib.parse import urlsplit

PROTOCOL_VERSION = "2025-11-25"


def smoke(url, tool, arguments):
    endpoint = urlsplit(url)
    if (endpoint.scheme != "http" or not endpoint.hostname or not endpoint.port
            or not ipaddress.ip_address(endpoint.hostname).is_loopback
            or endpoint.username is not None or endpoint.path != "/mcp"
            or endpoint.query or endpoint.fragment):
        raise ValueError("use the printed loopback URL, e.g. http://127.0.0.1:8081/mcp")
    if not isinstance(arguments, dict):
        raise ValueError("tool arguments must be a JSON object")

    headers = {"Accept": "application/json, text/event-stream", "Content-Type": "application/json"}

    def post(method, params, request_id=None):
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if request_id is not None:
            message["id"] = request_id
        # Connect directly: no proxy, redirects, or automatic retries of tool calls.
        with closing(http.client.HTTPConnection(endpoint.hostname, endpoint.port, timeout=20)) as conn:
            conn.request("POST", endpoint.path, json.dumps(message, allow_nan=False), headers)
            with conn.getresponse() as response:
                if request_id is None and response.status == 202:
                    return
                if response.status != 200 or request_id is None:
                    raise ValueError(f"{method}: unexpected HTTP {response.status}")
                if response.headers.get_content_type() != "application/json":
                    raise ValueError(f"{method}: expected JSON; use an MCP client for SSE")
                reply = json.load(response)
        if reply.get("jsonrpc") != "2.0" or reply.get("id") != request_id:
            raise ValueError(f"{method}: invalid JSON-RPC response")
        if "error" in reply:
            raise ValueError(f"{method}: {reply['error']}")
        return reply["result"]

    hello = post("initialize", {
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": {},
        "clientInfo": {"name": "laravel-mcp-kit-smoke", "version": "1"},
    }, 1)
    version = hello["protocolVersion"]
    if version != PROTOCOL_VERSION:
        raise ValueError(f"initialize: unsupported MCP protocol version {version!r}")
    headers["MCP-Protocol-Version"] = version
    post("notifications/initialized", {})
    tools = [entry["name"] for entry in post("tools/list", {}, 2)["tools"]]
    if tool not in tools:
        raise ValueError(f"{tool!r} not listed; discovered {tools}")
    result = post("tools/call", {"name": tool, "arguments": arguments}, 3)
    if not isinstance(result.get("content"), list):
        raise ValueError("tools/call: missing content list")
    print(json.dumps({"tools": tools, "result": result}))
    return 1 if result.get("isError") else 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("url")
    parser.add_argument("tool")
    parser.add_argument("arguments", type=json.loads, help="JSON object")
    args = parser.parse_args()
    try:
        sys.exit(smoke(args.url, args.tool, args.arguments))
    except (ValueError, KeyError, TypeError, AttributeError, OSError, http.client.HTTPException) as exc:
        sys.exit(f"MCP smoke check failed: {exc}")
