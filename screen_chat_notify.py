"""One native completion message; Screen monitoring stays local. No queue/replay."""
import argparse
import datetime
import json
import math
import os
from pathlib import Path
import stat
import tempfile
import threading
import time
import uuid

from screen_daemon_rpc import RPC, default_socket

TRANSPORT = 'app-server-websocket-unix'


class StateUnavailable(RuntimeError):
    pass


def stamp():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def read_thread(rpc, thread):
    # Never resume a saved copy into another server to manufacture readiness.
    cursor, seen = None, set()
    for _ in range(100):
        page = rpc.request('thread/loaded/list', dict(cursor=cursor, limit=100))
        if not isinstance(page, dict) or not isinstance(page.get('data'), list):
            raise StateUnavailable('Invalid loaded-thread response')
        if thread in page['data']:
            break
        cursor = page.get('nextCursor')
        if cursor is None:
            raise StateUnavailable('Chat is not loaded on this daemon; connect Desktop to the same daemon first')
        if not isinstance(cursor, str) or cursor in seen:
            raise StateUnavailable('Invalid loaded-thread cursor')
        seen.add(cursor)
    else:
        raise StateUnavailable('Loaded-thread discovery limit exceeded')
    response = rpc.request('thread/read', dict(threadId=thread, includeTurns=False))
    state = response.get('thread') if isinstance(response, dict) else None
    if not isinstance(state, dict) or state.get('id') != thread:
        raise StateUnavailable('Invalid target thread identity')
    if state.get('canAcceptDirectInput') is not True:
        raise StateUnavailable('Target chat cannot accept direct input')
    status = state.get('status')
    if not isinstance(status, dict) or status.get('type') not in ('idle', 'active'):
        raise StateUnavailable('Target chat runtime is unavailable')
    return state


def check_channel(endpoint, thread, timeout):
    rpc = RPC(endpoint, timeout)
    try:
        state = read_thread(rpc, thread)
        return dict(ready=True, transport=TRANSPORT, thread=thread, runtime=state['status']['type'])
    finally:
        rpc.close()


def tool_state(items):
    """Inspect one item page; only the paging caller can conclude turn idleness."""
    if not isinstance(items, list):
        raise StateUnavailable('Invalid active-turn item page')
    busy = []
    for item in items:
        if not isinstance(item, dict):
            raise StateUnavailable('Invalid tool item')
        if item.get('type') in ('reasoning', 'agentMessage', 'userMessage', 'steeringUserMessage', 'steered', 'plan'):
            continue
        completion = item.get('completedAtMs')
        if completion is not None and (type(completion) not in (int,float) or not math.isfinite(completion) or completion<0):
            raise StateUnavailable('Invalid completion timestamp')
        status = item.get('status')
        if status in ('inProgress','running','pending'):
            if completion is not None:
                raise StateUnavailable('Contradictory tool status')
            busy.append(item.get('id'))
        elif status in ('completed','failed','declined','interrupted','cancelled'):
            continue
        elif status is not None:
            raise StateUnavailable('Unknown tool status')
        elif 'completedAtMs' in item:
            if completion is None:
                busy.append(item.get('id'))
        else:
            raise StateUnavailable('Unrecognized tool lifecycle: '+str(item.get('type')))
    return busy


def paged_tool_state(rpc, thread, turn_id):
    cursor, cursors, identifiers = None, set(), set()
    while True:
        page = rpc.request('thread/items/list', dict(threadId=thread, turnId=turn_id,
                            cursor=cursor, limit=100, sortDirection='desc'))
        if not isinstance(page,dict) or not isinstance(page.get('data'),list):
            raise StateUnavailable('Invalid active-turn item page')
        lifecycle = []
        for entry in page['data']:
            if not isinstance(entry,dict) or entry.get('turnId') != turn_id or not isinstance(entry.get('item'),dict):
                raise StateUnavailable('Item page belongs to another or invalid turn')
            item = entry['item']
            identity = item.get('id')
            if not isinstance(identity,str) or not identity or identity in identifiers:
                raise StateUnavailable('Missing or repeated active-turn item identity')
            identifiers.add(identity)
            # Keep only lifecycle facts, not old tool outputs/message bodies.
            observed = {key:item[key] for key in ('id','type','status','completedAtMs') if key in item}
            if 'completedAtMs' in entry:
                if 'completedAtMs' in observed and observed['completedAtMs'] != entry['completedAtMs']:
                    raise StateUnavailable('Conflicting item completion metadata')
                observed['completedAtMs'] = entry['completedAtMs']
            lifecycle.append(observed)
        busy = tool_state(lifecycle)
        if busy:
            return busy  # Deferral needs no claim that other pages were idle.
        following = page.get('nextCursor')
        if following is None:
            return []  # Only complete pagination establishes idleness.
        if not isinstance(following,str) or not following or following in cursors or not page['data']:
            raise StateUnavailable('Invalid or non-progressing active-turn cursor')
        cursors.add(following)
        cursor = following


def selection(rpc, thread):
    state = read_thread(rpc, thread)
    page = rpc.request('thread/turns/list', dict(threadId=thread, limit=1, sortDirection='desc', itemsView='notLoaded'))
    turns = page.get('data') if isinstance(page,dict) else None
    if not isinstance(turns,list) or len(turns)>1:
        raise StateUnavailable('Invalid newest-turn response')
    turn = turns[0] if turns else None
    if turn is not None and (not isinstance(turn,dict) or turn.get('status') not in ('inProgress','completed','interrupted','failed')):
        raise StateUnavailable('Unknown turn status')
    if turn is not None and (turn.get('itemsView') != 'notLoaded' or turn.get('items') != []):
        raise StateUnavailable('Newest-turn metadata must not hydrate item bodies')
    active = turn is not None and turn['status']=='inProgress'
    if active != (state['status']['type']=='active'):
        raise StateUnavailable('Thread/turn runtime changed during observation')
    if active:
        turn_id = turn.get('id')
        if not isinstance(turn_id,str) or not turn_id:
            raise StateUnavailable('Missing active turn identity')
        flags = state['status'].get('activeFlags')
        if not isinstance(flags,list):
            raise StateUnavailable('Missing active thread flags')
        return ('steer',turn_id), paged_tool_state(rpc,thread,turn_id)+flags
    return ('start',None), []


class Dispatcher:
    """One final slot and one sender thread; observations never execute a task."""
    def __init__(self, config, state_dir):
        self.config, self.state_dir = config, Path(state_dir)
        self.lock, self.done, self.stop = threading.Lock(), threading.Event(), threading.Event()
        self.view = dict(state='local_monitoring', accepted=None)
        self.thread = None
        self.logging_error = None

    def snapshot(self):
        with self.lock:
            view = dict(self.view)
            if self.logging_error:
                view['logging_error'] = self.logging_error
            return view

    def _publish(self, state, **details):
        with self.lock:
            self.view = dict(state=state, kind='final', transport=TRANSPORT, message_id=self.message_id, accepted=None)
            self.view.update(details)
        entry = dict(at=stamp(), at_unix=time.time(), event=state, kind='final',
                     transport=TRANSPORT, message_id=self.message_id, text=self.message, **details)
        fd = None
        try:
            fd = os.open(self.state_dir/'notifications.jsonl', os.O_WRONLY|os.O_APPEND|os.O_CREAT|os.O_NOFOLLOW|os.O_NONBLOCK, 0o600)
            info = os.fstat(fd)
            if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid():
                raise OSError('Notification log must be an owned regular file')
            data = (json.dumps(entry)+'\n').encode()
            while data:
                count = os.write(fd,data)
                if count<=0:
                    raise OSError('Notification log write failed')
                data = data[count:]
        except OSError as error:
            with self.lock:
                self.logging_error = str(error)
        finally:
            if fd is not None:
                os.close(fd)

    def submit(self, message, final=False, finished=None):
        if not final:
            raise ValueError('Heartbeats are local status updates, not chat messages')
        if self.thread is not None:
            raise RuntimeError('Final notification already submitted')
        self.message, self.message_id = message, str(uuid.uuid4())
        self.deadline = (time.monotonic() if finished is None else finished)+self.config.get('final_wait',600)
        self.thread = threading.Thread(target=self._run,name='screen-final-notify',daemon=False)
        self.thread.start()
        return True

    def _run(self):
        rpc, quiet_since, previous, last_view = None, None, None, None
        dispatched, backoff, activity = False, .2, 0

        def event(message):
            nonlocal activity
            params = message.get('params',{})
            if params.get('threadId')==self.config['thread'] and message.get('method') in ('item/started','turn/started'):
                activity += 1

        try:
            while not self.stop.is_set() and time.monotonic()<self.deadline:
                try:
                    budget = min(self.config.get('timeout',20),self.deadline-time.monotonic())
                    if rpc is None:
                        rpc = RPC(self.config['socket'],budget)
                        rpc.on_event = event
                    rpc.deadline = min(self.deadline,time.monotonic()+self.config.get('timeout',20))
                    before = activity
                    target, busy = selection(rpc,self.config['thread'])
                    signature = target, activity
                    if busy or signature != previous or activity != before:
                        quiet_since = None
                    previous = signature
                    if busy:
                        view = ('waiting_tool',len(busy))
                    else:
                        quiet_since = quiet_since or time.monotonic()
                        view = ('waiting_quiet',0)
                    if view != last_view:
                        self._publish(view[0],busy_count=view[1])
                        last_view = view
                    if quiet_since is None or time.monotonic()-quiet_since<self.config.get('quiet',.3):
                        self.stop.wait(.1)
                        continue
                    # Expected turn identity fences stale observations. Check/send
                    # is best effort, not an atomic exclusion of all future tools.
                    target2, busy = selection(rpc,self.config['thread'])
                    if target2 != target or busy or activity != before:
                        quiet_since = None
                        continue
                    if self.stop.is_set() or time.monotonic()>=self.deadline:
                        break
                    self._publish('sending',delivery=target[0],turn_id=target[1])
                    dispatched = True  # Never reconnect/replay after this boundary.
                    params = dict(threadId=self.config['thread'],input=[dict(type='text',text=self.message,text_elements=[])])
                    if target[0]=='steer':
                        params['expectedTurnId'] = target[1]
                        result = rpc.request('turn/steer',params)
                        turn_id = result.get('turnId') if isinstance(result,dict) else None
                        if turn_id != target[1]:
                            raise StateUnavailable('Unexpected acknowledged steer turn')
                    else:
                        result = rpc.request('turn/start',params)
                        turn = result.get('turn') if isinstance(result,dict) else None
                        turn_id = turn.get('id') if isinstance(turn,dict) else None
                        if not isinstance(turn_id,str) or not turn_id:
                            raise StateUnavailable('Missing acknowledged start turn')
                    self._publish('accepted',accepted=True,delivery=target[0],turn_id=turn_id,result=result)
                    return
                except Exception as error:
                    if dispatched:
                        self._publish('unknown',accepted=None,error=str(error))
                        return
                    quiet_since = previous = None
                    view = ('observation_error',str(error))
                    if view != last_view:
                        self._publish(view[0],error=str(error))
                        last_view = view
                    if rpc:
                        rpc.close()
                        rpc = None
                    self.stop.wait(min(backoff,max(0,self.deadline-time.monotonic())))
                    backoff = min(2,backoff*2)
            self._publish('not_delivered',accepted=False,error='Final notification stopped or deadline expired')
        except BaseException as error:
            self._publish('unknown' if dispatched else 'not_delivered',accepted=None if dispatched else False,worker_error=str(error))
        finally:
            if rpc:
                rpc.close()
            self.done.set()

    def close(self):
        self.stop.set()
        if self.thread:
            self.thread.join()  # Socket I/O has bounded deadlines.


def main():
    parser = argparse.ArgumentParser(description='One direct daemon notification; run message mode inside Screen')
    parser.add_argument('--thread',default=os.environ.get('CODEX_THREAD_ID'))
    parser.add_argument('--ipc-socket','--daemon-socket',default=default_socket())
    parser.add_argument('--timeout',type=float,default=20)
    parser.add_argument('--quiet-seconds',type=float,default=.3)
    parser.add_argument('--final-wait-seconds',type=float,default=600)
    parser.add_argument('--check',action='store_true')
    parser.add_argument('--message')
    parser.add_argument('--state-dir')
    parser.add_argument('--cwd',default=os.getcwd())
    args = parser.parse_args()
    if not args.thread or (not args.check and not args.message):
        parser.error('--thread and --message (or --check) are required')
    for name in ('timeout','quiet_seconds','final_wait_seconds'):
        if not math.isfinite(getattr(args,name)) or getattr(args,name)<=0:
            parser.error(name+' must be finite and positive')
    if args.check:
        try:
            output = check_channel(args.ipc_socket,args.thread,args.timeout)
        except Exception as error:
            print(json.dumps(dict(ready=False,transport=TRANSPORT,socket=args.ipc_socket,error=str(error))))
            return 1
        print(json.dumps(output))
        return 0
    state_dir = args.state_dir or tempfile.mkdtemp(prefix='screen-chat-notify-')
    if not Path(state_dir).is_dir():
        parser.error('--state-dir must be an existing directory')
    dispatcher = Dispatcher(dict(socket=args.ipc_socket,thread=args.thread,cwd=args.cwd,
                                 timeout=args.timeout,quiet=args.quiet_seconds,final_wait=args.final_wait_seconds),state_dir)
    try:
        dispatcher.submit(args.message,final=True)
        dispatcher.done.wait()
    finally:
        dispatcher.close()
    output = dispatcher.snapshot()
    print(json.dumps(dict(output,state_dir=str(state_dir))))
    return 0 if output.get('accepted') is True else 1


if __name__=='__main__':
    raise SystemExit(main())
