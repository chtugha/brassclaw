"""Private WebSocket/Screen regressions; app responses are fixtures, never live sends."""
import base64
import hashlib
import json
import os
from pathlib import Path
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT))
sys.dont_write_bytecode = True
import screen_chat_notify as notify


class FakeDaemon:
    def __init__(self, root, fault=None, busy=False, idle=False):
        self.path = str(root/'daemon.sock')
        self.fault, self.busy, self.idle = fault, busy, idle
        self.stop, self.observed = threading.Event(), threading.Event()
        self.messages, self.methods, self.clients, self.workers = [], [], [], []
        self.server = socket.socket(socket.AF_UNIX)
        self.server.bind(self.path)
        self.server.listen()
        self.server.settimeout(.05)
        self.thread = threading.Thread(target=self.accept)
        self.thread.start()

    def accept(self):
        while not self.stop.is_set():
            try:
                client,_ = self.server.accept()
            except (socket.timeout,OSError):
                continue
            client.settimeout(2)
            self.clients.append(client)
            worker = threading.Thread(target=self.client,args=(client,))
            self.workers.append(worker)
            worker.start()

    @staticmethod
    def take(client, size):
        data = bytearray()
        while len(data)<size:
            chunk = client.recv(size-len(data))
            if not chunk:
                raise ConnectionError('closed')
            data.extend(chunk)
        return bytes(data)

    def receive(self,client):
        a,b = self.take(client,2)
        size = b&127
        if size==126:
            size = struct.unpack('!H',self.take(client,2))[0]
        elif size==127:
            size = struct.unpack('!Q',self.take(client,8))[0]
        if not b&128:
            raise ValueError('Client frames must be masked')
        mask = self.take(client,4)
        raw = self.take(client,size)
        return a&15, bytes(v^mask[i%4] for i,v in enumerate(raw))

    @staticmethod
    def frame(client,payload,opcode=1,final=True):
        size = len(payload)
        head = bytes([(128 if final else 0)|opcode])
        head += bytes([size]) if size<126 else bytes([126])+struct.pack('!H',size) if size<65536 else bytes([127])+struct.pack('!Q',size)
        client.sendall(head+payload)

    def client(self,client):
        try:
            header = bytearray()
            while not header.endswith(b'\r\n\r\n'):
                header.extend(self.take(client,1))
            fields = dict(line.split(':',1) for line in header.decode().split('\r\n')[1:] if ':' in line)
            key = fields['Sec-WebSocket-Key'].strip()
            accept = base64.b64encode(hashlib.sha1((key+'258EAFA5-E914-47DA-95CA-C5AB0DC85B11').encode()).digest()).decode()
            client.sendall(('HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: '+accept+'\r\n\r\n').encode())
            while not self.stop.is_set():
                opcode,raw = self.receive(client)
                if opcode==10:
                    continue
                message = json.loads(raw)
                if 'id' not in message:
                    continue
                method = message['method']
                self.methods.append(method)
                response = dict(id=message['id'],result={})
                if method=='initialize' and self.fault in ('boolean_id','floating_id','foreign_id'):
                    response['id'] = {'boolean_id':True,'floating_id':1.0,
                                      'foreign_id':message['id']+1}[self.fault]
                if method=='thread/loaded/list':
                    if self.fault=='no_observation_reply':
                        continue
                    response['result'] = dict(data=[] if self.fault=='unloaded' else ['fixture-thread'])
                elif method=='thread/read':
                    response['result'] = dict(thread=dict(id='fixture-thread',canAcceptDirectInput=True,
                        status=dict(type='idle' if self.idle else 'active',activeFlags=[])))
                elif method=='thread/turns/list':
                    turn = dict(id='fixture-turn',status='completed' if self.idle else 'inProgress',
                                itemsView='summary' if self.fault=='summary' else 'notLoaded',items=[])
                    response['result'] = dict(data=[turn])
                    self.observed.set()
                elif method=='thread/items/list':
                    item = dict(type='commandExecution',id='tool',status='inProgress' if self.busy else 'completed')
                    if self.fault=='invalid_tool':
                        item['completedAtMs'] = False
                    response['result'] = dict(data=[dict(turnId='fixture-turn',item=item)])
                elif method in ('turn/steer','turn/start'):
                    self.messages.append(message)
                    if self.fault=='mutation_id':
                        response['id'] = message['id']+1
                    if self.fault=='drop_after_send':
                        return
                    if self.fault=='rejected':
                        response = dict(id=message['id'],error=dict(code=-32600,message='inactive turn'))
                    elif self.fault=='bad_ack':
                        response['result'] = dict(unrelated=True)
                    elif self.fault=='conflict':
                        response.update(error=dict(code=-32600,message='error'),result=dict(turnId='fixture-turn'))
                    else:
                        response['result'] = dict(turnId='fixture-turn') if method=='turn/steer' else dict(turn=dict(id='new-turn'))
                payload = json.dumps(response).encode()
                if self.fault=='fragmented_ping':
                    self.frame(client,b'ping',9)
                    self.frame(client,payload[:5],final=False)
                    self.frame(client,payload[5:],opcode=0)
                else:
                    self.frame(client,payload)
        except (OSError,ConnectionError,ValueError):
            pass
        finally:
            client.close()

    def close(self):
        self.stop.set()
        self.server.close()
        for client in self.clients:
            try:
                client.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
        self.thread.join(2)
        for worker in self.workers:
            worker.join(2)
            if worker.is_alive():
                raise AssertionError('Fixture worker leaked')


class PaginationTests(unittest.TestCase):
    @staticmethod
    def entry(identity, status='completed', turn='turn'):
        return dict(turnId=turn,completedAtMs=None if status=='inProgress' else 5,
                    item=dict(id=identity,type='commandExecution',status=status))

    def inspect(self,pages):
        calls = []
        class Reader:
            def request(inner,method,params):
                self.assertEqual(method,'thread/items/list')
                self.assertEqual(params['threadId'],'thread')
                self.assertEqual(params['turnId'],'turn')
                calls.append(params)
                return pages[len(calls)-1]
        return notify.paged_tool_state(Reader(),'thread','turn'), calls

    def test_older_busy_item_defers_after_completed_first_page(self):
        busy,calls = self.inspect([
            dict(data=[self.entry('new')],nextCursor='older'),
            dict(data=[self.entry('old','inProgress')]),
        ])
        self.assertEqual(busy,['old'])
        self.assertEqual([c['cursor'] for c in calls],[None,'older'])

    def test_idle_requires_every_page_and_uses_entry_completion(self):
        old = self.entry('old')
        del old['item']['status']
        busy,calls = self.inspect([
            dict(data=[self.entry('new')],nextCursor='older'),dict(data=[old]),
        ])
        self.assertEqual(busy,[])
        self.assertEqual(len(calls),2)
        self.assertEqual(self.inspect([dict(data=[])])[0],[])

    def test_known_busy_item_does_not_require_reading_older_pages(self):
        busy,calls = self.inspect([dict(data=[self.entry('new','inProgress')],nextCursor='older')])
        self.assertEqual(busy,['new'])
        self.assertEqual(len(calls),1)

    def test_invalid_page_membership_lifecycle_and_cursor_never_imply_idle(self):
        contradictory = self.entry('wrong')
        contradictory['item']['completedAtMs'] = 7
        for pages in [
            [dict(data=None)], [dict(data=[self.entry('foreign',turn='other')])],
            [dict(data=[dict(turnId='turn',item=dict(type='unknown'))])],
            [dict(data=[contradictory])],
            [dict(data=[],nextCursor='more')],
            [dict(data=[self.entry('same')],nextCursor='more'),dict(data=[self.entry('same')])],
            [dict(data=[self.entry('a')],nextCursor='loop'),dict(data=[self.entry('b')],nextCursor='loop')],
        ]:
            with self.subTest(pages=pages), self.assertRaises(notify.StateUnavailable):
                self.inspect(pages)


class NativeTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='native-screen-',dir='/tmp')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def app(self,**options):
        app = FakeDaemon(self.root,**options)
        self.addCleanup(app.close)
        return app

    def dispatcher(self,app,**options):
        config = dict(socket=app.path,thread='fixture-thread',timeout=.3,quiet=.03,final_wait=.8)
        config.update(options)
        dispatcher = notify.Dispatcher(config,self.root)
        self.addCleanup(dispatcher.close)
        return dispatcher

    def complete(self,dispatcher):
        self.assertTrue(dispatcher.done.wait(3))
        dispatcher.close()
        self.assertFalse(dispatcher.thread.is_alive())
        return dispatcher.snapshot()

    def test_steer_is_single_and_fenced_to_observed_turn(self):
        app = self.app(fault='fragmented_ping')
        d = self.dispatcher(app)
        d.submit('final',final=True)
        self.assertTrue(self.complete(d)['accepted'])
        self.assertEqual(len(app.messages),1)
        self.assertEqual(app.messages[0]['method'],'turn/steer')
        self.assertEqual(app.messages[0]['params']['expectedTurnId'],'fixture-turn')
        self.assertNotIn('thread/resume',app.methods)
        self.assertFalse(any('queue' in m for m in app.methods))

    def test_busy_tool_waits_without_heartbeat_sends(self):
        app = self.app(busy=True)
        d = self.dispatcher(app)
        with self.assertRaises(ValueError):
            d.submit('alive')
        d.submit('final',final=True)
        self.assertTrue(app.observed.wait(1))
        self.assertEqual(app.messages,[])
        app.busy = False
        self.assertTrue(self.complete(d)['accepted'])
        self.assertEqual(len(app.messages),1)
        with self.assertRaises(RuntimeError):
            d.submit('duplicate',final=True)

    def test_idle_chat_starts_once_without_model_overrides(self):
        app = self.app(idle=True)
        d = self.dispatcher(app)
        d.submit('final',final=True)
        self.assertEqual(self.complete(d)['delivery'],'start')
        self.assertEqual(app.messages[0]['method'],'turn/start')
        self.assertEqual(set(app.messages[0]['params']),{'threadId','input'})

    def test_unloaded_chat_is_never_resumed_or_sent(self):
        app = self.app(fault='unloaded')
        d = self.dispatcher(app,final_wait=.2)
        d.submit('final',final=True)
        self.assertFalse(self.complete(d)['accepted'])
        self.assertEqual(app.messages,[])
        self.assertNotIn('thread/read',app.methods)
        with self.assertRaises(notify.StateUnavailable):
            notify.check_channel(app.path,'fixture-thread',.2)

    def test_unknown_dispatch_is_not_replayed_or_replaced_by_start(self):
        # Separate real fixture sockets for independent failure modes.
        for fault in ['drop_after_send','rejected','bad_ack','conflict','mutation_id']:
            with self.subTest(fault=fault), tempfile.TemporaryDirectory(dir='/tmp') as path:
                app = FakeDaemon(Path(path),fault=fault)
                try:
                    d = self.dispatcher(app)
                    d.submit('final',final=True)
                    result = self.complete(d)
                    self.assertEqual(result['state'],'unknown')
                    self.assertIsNone(result['accepted'])
                    self.assertEqual([m['method'] for m in app.messages],['turn/steer'])
                finally:
                    app.close()

    def test_rpc_response_requires_the_exact_integer_request_identity(self):
        for fault in ['boolean_id','floating_id','foreign_id']:
            with self.subTest(fault=fault), tempfile.TemporaryDirectory(dir='/tmp') as path:
                app = FakeDaemon(Path(path),fault=fault)
                try:
                    with self.assertRaisesRegex(RuntimeError,'Unexpected daemon response identity'):
                        notify.check_channel(app.path,'fixture-thread',.3)
                    self.assertEqual(app.messages,[])
                    self.assertEqual(app.methods,['initialize'])
                finally:
                    app.close()

    def test_invalid_or_incomplete_tools_never_grant_readiness(self):
        for fault in ['invalid_tool','summary']:
            with self.subTest(fault=fault), tempfile.TemporaryDirectory(dir='/tmp') as path:
                app = FakeDaemon(Path(path),fault=fault)
                try:
                    d = self.dispatcher(app,final_wait=.15)
                    d.submit('final',final=True)
                    self.assertFalse(self.complete(d)['accepted'])
                    self.assertEqual(app.messages,[])
                finally:
                    app.close()

    def test_observation_timeout_respects_final_budget(self):
        app = self.app(fault='no_observation_reply')
        d = self.dispatcher(app,timeout=2,final_wait=.15)
        start = time.monotonic()
        d.submit('final',final=True)
        self.assertFalse(self.complete(d)['accepted'])
        self.assertLess(time.monotonic()-start,.7)
        self.assertEqual(app.messages,[])

    def test_symlinked_daemon_socket_and_unsafe_log(self):
        app = self.app()
        link = self.root/'daemon-link.sock'
        link.symlink_to(app.path)
        self.assertTrue(notify.check_channel(str(link),'fixture-thread',.3)['ready'])
        target = self.root/'evidence'
        target.write_text('unchanged')
        (self.root/'notifications.jsonl').symlink_to(target)
        d = self.dispatcher(app)
        d.submit('final',final=True)
        result = self.complete(d)
        self.assertTrue(result['accepted'])
        self.assertIn('logging_error',result)
        self.assertEqual(target.read_text(),'unchanged')

    def test_invalid_tool_status_and_completion_are_rejected(self):
        for item in [dict(type='sleep',completedAtMs=False),dict(type='commandExecution',status='unknown',completedAtMs=5),dict(type='commandExecution',status='inProgress',completedAtMs=5)]:
            with self.subTest(item=item), self.assertRaises(notify.StateUnavailable):
                notify.tool_state([item])

    def test_missing_endpoint_check_is_failed_json(self):
        p = subprocess.run([sys.executable,'-B',str(ROOT/'screen_chat_notify.py'),'--check','--thread','fixture-thread','--daemon-socket',str(self.root/'missing.sock')],capture_output=True,text=True,timeout=2)
        self.assertEqual(p.returncode,1)
        self.assertFalse(json.loads(p.stdout)['ready'])
        self.assertEqual(p.stderr,'')

    def screen_start(self,app,exit_code=0,busy=False,use_default_socket=False,observe_heartbeats=False):
        name = 'native-fixture-'+str(time.time_ns())
        sockdir = self.root/'screen'
        sockdir.mkdir(mode=0o700)
        env = dict(os.environ,SCREENDIR=str(sockdir))
        if use_default_socket:
            env.pop('SCREENDIR',None)
            long_tmp = self.root/('long-temporary-root-'+'x'*60)
            long_tmp.mkdir(mode=0o700)
            env['TMPDIR'] = str(long_tmp)
        release = self.root/'release-build'
        command = [sys.executable,'-c',
                   'import time;time.sleep(.6);print("BUILD_DONE");raise SystemExit('+str(exit_code)+')']
        if observe_heartbeats:
            # Keep the actual build alive until the parent observes the helper's
            # local heartbeats. Fixed wall-clock sleeps race a loaded CI runner.
            script = """from pathlib import Path
import sys,time
release = Path(sys.argv[1])
deadline = time.monotonic()+10
while not release.exists():
    if time.monotonic() >= deadline:
        raise SystemExit('Fixture did not release the build after local heartbeats')
    time.sleep(.02)
print('BUILD_DONE')
raise SystemExit(int(sys.argv[2]))
"""
            command = [sys.executable,'-c',script,str(release),str(exit_code)]
        args = [str(ROOT/'screen-startscript.sh'),'--thread','fixture-thread','--name',name,
                '--build-path',str(ROOT),'--state-root',str(self.root),'--daemon-socket',app.path,
                '--notify-timeout','.3','--notify-quiet-seconds','.03','--notify-final-wait-seconds','.5',
                '--heartbeat-seconds','.1','--',*command]
        try:
            p = subprocess.run(args,env=env,capture_output=True,text=True,timeout=5)
            self.assertEqual(p.returncode,0,p.stderr)
            launch = json.loads(p.stdout)
            self.addCleanup(self.screen_end,launch,name,env)
            if use_default_socket:
                self.assertEqual(launch['screen_dir'],str((Path('/tmp')/('screen-sockets-'+str(os.getuid()))).resolve()))
                env['SCREENDIR'] = launch['screen_dir']
            else:
                self.assertEqual(launch['screen_dir'],str(sockdir.resolve()))
            if observe_heartbeats:
                deadline = time.monotonic()+5
                while time.monotonic()<deadline:
                    status = json.loads(Path(launch['status']).read_text())
                    self.assertEqual(status['state'],'running')
                    if status['heartbeat_count']>=3:
                        # Real heartbeat progress must not send chat messages.
                        self.assertEqual(app.messages,[])
                        break
                    time.sleep(.02)
                else:
                    self.fail('Owned helper did not persist three local heartbeats')
            return launch,name,env
        finally:
            if observe_heartbeats:
                # Also release on assertion/start failure so cleanup can observe
                # the child and Screen end rather than leave a gated process.
                release.touch()

    def screen_end(self,launch,name,env):
        deadline = time.monotonic()+4
        while time.monotonic()<deadline:
            p = subprocess.run(['screen','-ls'],env=env,capture_output=True,text=True,timeout=1)
            if name not in p.stdout+p.stderr:
                result = json.loads(Path(launch['status']).read_text())
                self.assertIn('notification_finished_at',result)
                return result
            time.sleep(.03)
        self.fail('Owned Screen session did not end: '+name)

    def test_real_screen_local_heartbeats_and_one_completion(self):
        app = self.app()
        launch,name,env = self.screen_start(app,observe_heartbeats=True)
        status = self.screen_end(launch,name,env)
        self.assertEqual(status['exit_code'],0)
        self.assertTrue(status['notification_accepted'])
        self.assertGreaterEqual(status['heartbeat_count'],3)
        self.assertIn('BUILD_DONE',Path(launch['log']).read_text())
        self.assertEqual(len(app.messages),1)
        events = [json.loads(x) for x in (Path(launch['state_dir'])/'notifications.jsonl').read_text().splitlines()]
        self.assertTrue(all(x['kind']=='final' for x in events))

    def test_real_screen_default_socket_survives_long_tmpdir(self):
        app = self.app()
        launch,name,env = self.screen_start(app,use_default_socket=True)
        status = self.screen_end(launch,name,env)
        self.assertEqual(status['exit_code'],0)
        self.assertTrue(status['notification_accepted'])
        self.assertEqual(len(app.messages),1)

    def test_real_screen_build_failure_is_separate_from_delivery(self):
        app = self.app()
        launch,name,env = self.screen_start(app,exit_code=7)
        status = self.screen_end(launch,name,env)
        self.assertEqual(status['exit_code'],7)
        self.assertTrue(status['notification_accepted'])
        self.assertEqual(status['message'],'Build fehlgeschlagen')

    def test_real_screen_signal_and_notification_deadline(self):
        app = self.app(busy=True)
        launch,name,env = self.screen_start(app)
        status = json.loads(Path(launch['status']).read_text())
        os.kill(status['helper_pid'],signal.SIGTERM)
        result = self.screen_end(launch,name,env)
        self.assertEqual(result['signal'],signal.SIGTERM)
        self.assertEqual(result['exit_code'],-signal.SIGTERM)
        self.assertFalse(result['notification_accepted'])
        self.assertEqual(app.messages,[])
        with self.assertRaises(ProcessLookupError):
            os.kill(status['pid'],0)


if __name__=='__main__':
    unittest.main(verbosity=2)
