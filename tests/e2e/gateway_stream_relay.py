"""Owned transparent loopback TCP relay for real EventSource disconnects.

No response fabrication, frame injection or gateway state changes. Chromium's
offline emulation can leave an established loopback SSE socket open; this relay
closes that actual test transport and temporarily rejects its reconnections.
"""

import asyncio
from contextlib import asynccontextmanager
from urllib.parse import urlsplit


class StreamRelay:
    def __init__(self, base):
        url = urlsplit(base)
        assert url.scheme == "http" and url.hostname == "127.0.0.1" and url.port
        self.upstream = (url.hostname, url.port)
        self.blocked = False
        self.streams = set()
        self.writers = set()
        self.tasks = set()
        self.errors = []

    async def handle(self, reader, writer):
        task = asyncio.current_task()
        self.tasks.add(task)
        self.writers.add(writer)
        upstream = None
        pair = None
        try:
            async with asyncio.timeout(15):
                header = await reader.readuntil(b"\r\n\r\n")
            request_line = header.split(b"\r\n", 1)[0].split(b" ")
            path = request_line[1].split(b"?", 1)[0] if len(request_line) == 3 else b""
            is_stream = (request_line[0] == b"GET" and path.startswith(b"/api/webchat/v2/threads/")
                         and path.endswith(b"/events"))
            if is_stream and self.blocked:
                return
            remote, upstream = await asyncio.open_connection(*self.upstream)
            self.writers.add(upstream)
            pair = (writer, upstream)
            if is_stream:
                self.streams.add(pair)
            # One request per TCP connection makes stream ownership explicit;
            # HTTP keep-alive reuse could otherwise turn an asset connection
            # into an untracked SSE connection later. Only the hop-by-hop
            # Connection header changes; payloads and responses pass through.
            lines = header.split(b"\r\n")
            lines = [line for line in lines if line and not line.lower().startswith(b"connection:")]
            upstream.write(b"\r\n".join(lines) + b"\r\nConnection: close\r\n\r\n")
            await upstream.drain()

            async def pump(source, destination):
                try:
                    while data := await source.read(65536):
                        destination.write(data)
                        await destination.drain()
                except (ConnectionError, BrokenPipeError):
                    pass  # Expected while deliberately closing an owned socket.
                finally:
                    destination.close()

            await asyncio.gather(pump(reader, upstream), pump(remote, writer))
        except (asyncio.IncompleteReadError, ConnectionError, BrokenPipeError):
            pass
        except Exception as error:
            self.errors.append(type(error).__name__)
        finally:
            if pair:
                self.streams.discard(pair)
            for connection in (writer, upstream):
                if connection:
                    connection.close()
                    try:
                        await connection.wait_closed()
                    except (ConnectionError, BrokenPipeError):
                        pass
                    self.writers.discard(connection)
            self.tasks.discard(task)

    async def disconnect_streams(self):
        assert self.streams, "No real EventSource transport was established"
        self.blocked = True
        for pair in list(self.streams):
            for writer in pair:
                writer.close()
        await asyncio.sleep(0)


@asynccontextmanager
async def gateway_stream_relay(base):
    relay = StreamRelay(base)
    server = await asyncio.start_server(relay.handle, "127.0.0.1", 0)
    relay.base_url = f"http://127.0.0.1:{server.sockets[0].getsockname()[1]}"
    try:
        yield relay
    finally:
        server.close()
        await server.wait_closed()
        for writer in list(relay.writers):
            writer.close()
        async with asyncio.timeout(10):
            if relay.tasks:
                await asyncio.gather(*list(relay.tasks))
        assert not relay.tasks and not relay.writers and not relay.streams
        assert not relay.errors, relay.errors
