"""What a relay carries (#14): full five-seat games, 9 connections each, from as many addresses.

    cargo build --release -p l2-relay
    ulimit -n 20000
    target/release/l2-relay --listen 127.0.0.1:4790 --proxy-protocol --connections 9000 &
    python3 tools/relay/load.py 127.0.0.1:4790 <pid of l2-relay> [games]

Never against a relay people play on. Linux only: it reads /proc/<pid>/status.
"""
import socket
import sys
import time


def dial(at, ip, line):
    s = socket.create_connection(at, 5)
    s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    s.sendall(f"PROXY TCP4 {ip} 127.0.0.1 50000 4714\r\n{line}\n".encode())
    return s


def line(s):
    got = b""
    while not got.endswith(b"\n"):
        byte = s.recv(1)
        if not byte:
            raise EOFError("closed")
        got += byte
    return got.decode().split()


def status(pid):
    with open(f"/proc/{pid}/status") as f:
        keys = dict(l.split(":", 1) for l in f)
    return f"{keys['Threads'].strip()} threads, {keys['VmRSS'].strip()} resident"


def main():
    host, port = sys.argv[1].rsplit(":", 1)
    at, pid = (host, int(port)), sys.argv[2]
    games = int(sys.argv[3]) if len(sys.argv) > 3 else 1000
    print("idle:", status(pid))
    held, pairs = [], []
    for g in range(games):
        ip = f"10.{g >> 16}.{g >> 8 & 255}.{g & 255}"
        try:
            ctl = dial(at, ip, "HOST 1")
            code = line(ctl)
            held.append(ctl)
            for _ in range(4):
                joiner = dial(at, ip, f"JOIN 1 {code[1]}")
                held.append(joiner)
                host_side = dial(at, ip, f"ACCEPT 1 {line(ctl)[1]}")
                held.append(host_side)
                if line(joiner) != ["OK"] or line(host_side) != ["OK"]:
                    raise EOFError("not paired")
                pairs.append((joiner, host_side))
        except (OSError, EOFError) as e:
            print(f"game {g + 1} refused: {e}")
            break
    print(f"{len(pairs)} pairs, {len(held)} connections:", status(pid))
    block, trips = b"x" * 1024, []
    for _ in range(20):
        for a, b in pairs:
            t = time.perf_counter()
            a.sendall(block)
            b.recv(1024, socket.MSG_WAITALL)
            b.sendall(block)
            a.recv(1024, socket.MSG_WAITALL)
            trips.append(time.perf_counter() - t)
    trips.sort()
    print(f"after {len(trips)} round trips of 1 KiB, median {trips[len(trips) // 2] * 1e6:.0f} us:", status(pid))


main()
