import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";
import { messagesFromTimeline } from "./history-messages.js";

// Run the actual hook with controlled HTTP completion order. Hook refs, state,
// callback dependencies and effect cleanup persist across simulated renders.
function harness() {
  const slots = [], requests = [], effects = [], errors = [];
  let index = 0;
  const same = (a, b) => a && b && a.length === b.length && a.every((v, i) => Object.is(v, b[i]));
  const React = {
    useState(initial) {
      const slot = index++;
      if (!(slot in slots)) slots[slot] = initial;
      return [slots[slot], next => { slots[slot] = typeof next === "function" ? next(slots[slot]) : next; }];
    },
    useRef(initial) {
      const slot = index++;
      return slots[slot] ||= { current: initial };
    },
    useCallback(fn, deps) {
      const slot = index++;
      if (!same(slots[slot]?.deps, deps)) slots[slot] = { fn, deps };
      return slots[slot].fn;
    },
    useEffect(fn, deps) {
      const slot = index++;
      if (!same(slots[slot]?.deps, deps)) effects.push(() => {
        slots[slot]?.cleanup?.();
        slots[slot] = { deps, cleanup: fn() };
      });
    },
  };
  const context = {
    React, messagesFromTimeline, console: { error: (...args) => errors.push(args) },
    fetchTimeline(params) {
      return new Promise((resolve, reject) => requests.push({ ...params, resolve, reject }));
    },
  };
  const source = readFileSync(new URL("../hooks/useHistory.js", import.meta.url), "utf8")
    .replace(/^import .*;\n/gm, "").replace("export function useHistory", "function useHistory");
  vm.runInNewContext(source + "\nglobalThis.hook = useHistory;", context);
  return {
    requests, errors,
    render(thread) {
      index = 0;
      const hook = context.hook(thread);
      while (effects.length) effects.shift()();
      return hook;
    },
    unmount() { for (const slot of slots) slot?.cleanup?.(); },
  };
}
const tick = () => new Promise(resolve => setImmediate(resolve));
const page = (id, cursor = null) => ({ messages: [{ message_id: id, kind: "assistant", content: id }], next_cursor: cursor });
const ids = hook => Array.from(hook.messages, m => m.id);

test("late previous-thread responses never overwrite current history or suppress its load", async () => {
  const h = harness();
  h.render("A");
  h.render("B");
  assert.deepEqual(h.requests.map(r => r.threadId), ["A", "B"]);
  h.requests[1].resolve(page("B")); await tick();
  assert.deepEqual(ids(h.render("B")), ["msg-B"]);
  h.requests[0].resolve(page("A")); await tick();
  assert.deepEqual(ids(h.render("B")), ["msg-B"]);
});

test("returning to the same thread still fences the earlier selection", async () => {
  const h = harness();
  h.render("A"); h.render("B"); h.render("A");
  assert.equal(h.requests.length, 3);
  h.requests[2].resolve(page("A-new")); await tick();
  h.requests[0].resolve(page("A-old"));
  h.requests[1].reject(new Error("old request failed")); await tick();
  assert.deepEqual(ids(h.render("A")), ["msg-A-new"]);
  assert.equal(h.errors.length, 0);
});

test("terminal refresh during an older page load is coalesced and runs afterward", async () => {
  const h = harness();
  h.render("A"); h.requests[0].resolve(page("recent", "older")); await tick();
  const hook = h.render("A");
  const loading = hook.loadHistory("older");
  await hook.loadHistory(); await hook.loadHistory();
  assert.equal(h.requests.length, 2);
  h.requests[1].resolve(page("older")); await tick();
  assert.deepEqual(h.requests.map(r => r.cursor), [undefined, "older", undefined]);
  h.requests[2].resolve(page("final")); await loading;
  assert.deepEqual(ids(h.render("A")), ["msg-final"]);
});

test("old finally cannot release the current request guard and unmount ignores late responses", async () => {
  const h = harness();
  h.render("A"); const current = h.render("B");
  h.requests[0].resolve(page("A")); await tick();
  await current.loadHistory("older");
  assert.equal(h.requests.length, 2);
  h.unmount(); h.requests[1].resolve(page("B")); await tick();
  assert.deepEqual(ids(h.render("B")), []);
});

test("a failed current request releases the guard for an explicit retry", async () => {
  const h = harness();
  h.render("A"); h.requests[0].reject(new Error("offline")); await tick();
  const retry = h.render("A").loadHistory();
  h.requests[1].resolve(page("retried")); await retry;
  assert.deepEqual(ids(h.render("A")), ["msg-retried"]);
  assert.equal(h.errors.length, 1);
});
