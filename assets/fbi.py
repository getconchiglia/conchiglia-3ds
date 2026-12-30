"""Has FBI, waiting for URLs on a 3DS, install files from this computer."""

from __future__ import annotations

import socket
import struct
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PORT = 5000


def main(console: str, files: list[Path]) -> str | None:
    contents = {f"/{file.name}": file.read_bytes() for file in files}
    sent = set()

    class OnlyTheseFiles(BaseHTTPRequestHandler):
        def do_HEAD(self) -> bool:
            found = self.client_address[0] == address and self.path in contents
            data = contents[self.path] if found else b""
            self.send_response(200 if found else 404)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            return found

        def do_GET(self) -> None:
            if self.do_HEAD():
                print(f"Sending {self.path[1:]}...")
                self.wfile.write(contents[self.path])
                sent.add(self.path)

        def log_message(self, *_) -> None:
            pass

    try:
        fbi = socket.create_connection((console, PORT), timeout=10)
    except OSError as error:
        return (
            f"Cannot reach FBI at {console}: {error}.\n"
            "It must be waiting in Remote Install > Receive URLs over the network.\n"
            "On macOS, the terminal also needs permission for the local network."
        )
    with fbi:
        address = fbi.getpeername()[0]
        # The address of this computer that the console can reach.
        here = fbi.getsockname()[0]
        with ThreadingHTTPServer((here, 0), OnlyTheseFiles) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            base = f"http://{here}:{server.server_port}"
            urls = "\n".join(base + path for path in contents).encode()
            fbi.sendall(struct.pack("!L", len(urls)) + urls)
            print("FBI has the address: confirm on the 3DS. Ctrl+C to give up.")
            fbi.settimeout(None)
            # FBI answers when it has finished, or closes the connection.
            try:
                fbi.recv(1)
            except ConnectionError:
                pass
            server.shutdown()
    if missing := contents.keys() - sent:
        return f"FBI did not take {', '.join(sorted(missing))}."
    print("Sent. FBI tells whether it was installed.")
    return None


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1], [Path(file) for file in sys.argv[2:]]))
    except KeyboardInterrupt:
        sys.exit("Stopped.")
