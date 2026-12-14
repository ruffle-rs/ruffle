from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import sys

TEST_DIRECTORIES = {
    "array_constructor_unavailable",
    "constructor_probe",
    "date_xml_edge_cases",
    "malformed_xml",
    "date_constructor_throws",
    "unsupported_value",
    "ecma_array_length",
}


def make_handler(fixture_root):
    fixture_root = fixture_root.resolve()

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):
            request = self.rfile.read(int(self.headers.get("Content-Length", "0")))

            print()
            print("Navigator::fetch:")
            print(f"  URL: http://localhost:8000{self.path}")
            print("  Method: POST")
            print(f"  Mime-Type: {self.headers.get('Content-Type')}")
            print("  Body: [" + ", ".join(f"{byte:02X}" for byte in request) + "]")

            fixture_name = self.path.split("?", 1)[0].lstrip("/")
            fixture = (fixture_root / fixture_name).resolve()
            if fixture_root not in fixture.parents or not fixture.is_file():
                self.send_error(404)
                return

            response = fixture.read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", "application/x-amf")
            self.send_header("Content-Length", str(len(response)))
            self.end_headers()
            self.wfile.write(response)

        def log_message(self, format, *args):
            print(format % args)

    return Handler


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in TEST_DIRECTORIES:
        print("Usage: python3 server.py <test-directory>")
        print("Available test directories: " + ", ".join(sorted(TEST_DIRECTORIES)))
        raise SystemExit(2)

    fixture_root = Path(__file__).parent / sys.argv[1] / "localhost"
    print(f"Serving {sys.argv[1]} AMF0 fixtures on http://localhost:8000/")
    HTTPServer(("", 8000), make_handler(fixture_root)).serve_forever()
