"""Bounded stdlib WebSocket client for the local app-server daemon."""
import base64
import hashlib
import json
import os
from pathlib import Path
import socket
import stat
import struct
import time

def default_socket():
    return str(Path(os.environ.get('CODEX_HOME', Path.home()/'.codex'))/'app-server-control/app-server-control.sock')


class Rejected(RuntimeError):
    """An RPC error is not a guarantee that a mutation had no effect."""


class ProtocolError(RuntimeError):
    pass


class RPC:
    def __init__(self, endpoint=None, timeout=10):
        self.deadline = time.monotonic()+timeout
        source = Path(endpoint or default_socket())
        source_parent, source_entry = source.parent.stat(), source.lstat()
        if source_parent.st_uid != os.getuid() or source_parent.st_mode & 0o022 or source_entry.st_uid != os.getuid():
            raise RuntimeError('Daemon socket path must belong to the current user in a private directory')
        target = source.resolve(strict=True)
        entry, parent = target.stat(), target.parent.stat()
        if not stat.S_ISSOCK(entry.st_mode) or entry.st_uid != os.getuid() or parent.st_uid != os.getuid() or parent.st_mode & 0o022:
            raise RuntimeError('Daemon endpoint must be user-owned in a private directory')
        self.sock = socket.socket(socket.AF_UNIX)
        self.buffer = bytearray()
        self.next_id = 0
        self.on_event = lambda message: None
        try:
            self.sock.settimeout(self.remaining())
            self.sock.connect(str(target))
            key = base64.b64encode(os.urandom(16)).decode()
            self.sock.sendall(('GET /rpc HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: '+key+'\r\n\r\n').encode())
            while b'\r\n\r\n' not in self.buffer:
                self.read_more()
                if len(self.buffer)>65536:
                    raise RuntimeError('Oversized handshake')
            header, rest = bytes(self.buffer).split(b'\r\n\r\n',1)
            self.buffer = bytearray(rest)
            lines = header.decode().split('\r\n')
            headers = {name.lower(): value for name,value in (line.split(':',1) for line in lines[1:])}
            accept = base64.b64encode(hashlib.sha1((key+'258EAFA5-E914-47DA-95CA-C5AB0DC85B11').encode()).digest()).decode()
            if not lines[0].startswith('HTTP/1.1 101 ') or headers.get('sec-websocket-accept','').strip()!=accept:
                raise RuntimeError('Daemon WebSocket handshake rejected: '+lines[0])
            self.request('initialize', {'clientInfo': {'name':'screen-build-notify','version':'2.0'}, 'capabilities': {'experimentalApi':True}})
            self.send({'method':'initialized'})
        except BaseException:
            self.close()
            raise

    def remaining(self):
        value = self.deadline-time.monotonic()
        if value<=0:
            raise TimeoutError('Daemon RPC deadline expired')
        return value

    def read_more(self):
        self.sock.settimeout(self.remaining())
        data = self.sock.recv(65536)
        if not data:
            raise ConnectionError('Daemon disconnected')
        self.buffer.extend(data)

    def take(self, size):
        while len(self.buffer)<size:
            self.read_more()
        data = bytes(self.buffer[:size])
        del self.buffer[:size]
        return data

    def frame(self, payload, opcode=1):
        size = len(payload)
        if size>16*1024*1024:
            raise ValueError('Oversized request')
        head = bytes([128|opcode])
        head += bytes([128|size]) if size<126 else bytes([128|126])+struct.pack('!H',size) if size<65536 else bytes([128|127])+struct.pack('!Q',size)
        mask = os.urandom(4)
        self.sock.settimeout(self.remaining())
        self.sock.sendall(head+mask+bytes(v^mask[i%4] for i,v in enumerate(payload)))

    def send(self, obj):
        self.frame(json.dumps(obj).encode())

    def receive(self):
        data = bytearray()
        begun = False
        while True:
            a,b = self.take(2)
            size = b&127
            if a&0x70 or b&128:
                raise RuntimeError('Unsupported WebSocket framing')
            if size==126:
                size = struct.unpack('!H',self.take(2))[0]
            elif size==127:
                size = struct.unpack('!Q',self.take(8))[0]
            if size>16*1024*1024 or len(data)+size>16*1024*1024:
                raise RuntimeError('Oversized response')
            payload = self.take(size)
            opcode = a&15
            if opcode==8:
                raise ConnectionError('Daemon closed WebSocket')
            if opcode in (9,10):
                if not a&128 or size>125:
                    raise RuntimeError('Invalid control frame')
                if opcode==9:
                    self.frame(payload,10)
                continue
            if opcode not in (0,1) or (opcode==0)!=begun:
                raise RuntimeError('Unexpected data frame')
            begun = True
            data.extend(payload)
            if a&128:
                return json.loads(data)

    def request(self, method, params):
        self.next_id += 1
        request_id = self.next_id
        self.send({'id':request_id,'method':method,'params':params})
        while True:
            response = self.receive()
            if not isinstance(response, dict):
                raise ProtocolError('Invalid daemon response')
            if 'method' in response:
                if 'id' in response:
                    raise ProtocolError('Notifier cannot handle app-server requests or approvals')
                self.on_event(response)
                continue
            # One request is outstanding on this connection. Python treats
            # True and 1.0 as equal to 1; neither is our integer request ID.
            if type(response.get('id')) is not int or response['id'] != request_id:
                raise ProtocolError('Unexpected daemon response identity')
            if 'error' in response:
                if 'result' in response:
                    raise ProtocolError('Conflicting RPC result/error')
                raise Rejected(json.dumps(response['error']))
            if 'result' not in response:
                raise ProtocolError('Missing RPC result')
            return response['result']

    def close(self):
        self.sock.close()
