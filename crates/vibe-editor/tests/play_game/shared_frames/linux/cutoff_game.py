# The test game execs this script after the types run, retaining the PID spawned by Play.
# It deliberately stops at an atomic descriptor-transfer boundary, before Frames.
import array
import json
import os
import socket
import sys
import time

phase, version = sys.argv[1:]
address, key = os.environ["VIBE_EDITOR_CHANNEL"].split(" ", 1)
host, port = address.rsplit(":", 1)
with socket.create_connection((host, int(port))) as tcp:
    tcp.sendall(json.dumps({"Hello": {"version": int(version), "key": key}}).encode() + b"\n")
    messages = tcp.makefile("rb")
    while True:
        data = messages.readline()
        if not data:
            raise RuntimeError("editor ended before Stores")
        message = json.loads(data)
        if "Stores" in message:
            offers = message["Stores"]
            break
    path = next(kind["Vulkan"]["socket"] for kind in offers if isinstance(kind, dict) and "Vulkan" in kind)
    with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as connection:
        connection.connect(path)
        if phase == "sent":
            descriptors = [os.open("/dev/null", os.O_RDONLY | os.O_CLOEXEC) for _ in range(5)]
            try:
                record = {"key": key, "set": 1, "width": 64, "height": 32,
                          "allocations": [{"size": 8192, "memory_type": 0}] * 5}
                connection.sendmsg([json.dumps(record).encode()],
                                   [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", descriptors))])
            finally:
                for fd in descriptors:
                    os.close(fd)
        print("TRANSFER_READY", flush=True)
        time.sleep(60)
