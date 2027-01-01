import assert from "node:assert/strict";
import { test } from "node:test";
import { EVERY_MS, liveFeed, LONGEST_RETRY_MS, retryDelay, RETRY_MS } from "../src/app/live-feed.ts";

function setup() {
  let now = 0;
  let waiting = [];
  const streams = [];
  let reads = 0;
  const timers = {
    now: () => now,
    set: (run, ms) => {
      const timer = { run, at: now + ms };
      waiting.push(timer);
      return timer;
    },
    clear: (timer) => (waiting = waiting.filter((t) => t !== timer)),
  };
  const pass = (ms) => {
    now += ms;
    for (const timer of waiting.filter((t) => t.at <= now)) {
      waiting = waiting.filter((t) => t !== timer);
      timer.run();
    }
  };
  const open = () => {
    const on = {};
    const stream = { closed: false, on, addEventListener: (type, run) => (on[type] = run), close: () => (stream.closed = true) };
    streams.push(stream);
    return stream;
  };
  const feed = liveFeed(open, () => reads++, timers);
  return { feed, streams, pass, reads: () => reads, waiting: () => waiting.length };
}

test("the first snapshot is not read again, later ones are, at most once in a while", () => {
  const { feed, streams, pass, reads } = setup();
  feed.show(true);
  streams[0].on.snapshot();
  assert.equal(reads(), 0);
  streams[0].on.snapshot();
  assert.equal(reads(), 1);
  streams[0].on.snapshot();
  streams[0].on.snapshot();
  assert.equal(reads(), 1);
  pass(EVERY_MS);
  assert.equal(reads(), 2);
});

test("a hidden page holds no stream, and reads what it missed on return", () => {
  const { feed, streams, reads, waiting } = setup();
  feed.show(true);
  feed.show(true);
  assert.equal(streams.length, 1);
  streams[0].on.snapshot();
  feed.show(false);
  assert(streams[0].closed);
  assert.equal(waiting(), 0);
  feed.show(true);
  streams[1].on.snapshot();
  assert.equal(reads(), 1);
});

test("errors back off and a working stream starts over", () => {
  const { feed, streams, pass } = setup();
  feed.show(true);
  streams[0].on.error();
  assert(streams[0].closed);
  pass(RETRY_MS);
  assert.equal(streams.length, 2);
  streams[1].on.error();
  pass(RETRY_MS);
  assert.equal(streams.length, 2);
  pass(RETRY_MS);
  assert.equal(streams.length, 3);
  streams[2].on.snapshot();
  streams[2].on.error();
  pass(RETRY_MS);
  assert.equal(streams.length, 4);
  assert.equal(retryDelay(30), LONGEST_RETRY_MS);
});

test("a page read a while ago is read again on connect", () => {
  let reads = 0;
  const on = {};
  const timers = { now: () => 0, set: () => 0, clear: () => {} };
  liveFeed(() => ({ addEventListener: (type, run) => (on[type] = run), close() {} }), () => reads++, timers, false).show(true);
  on.snapshot();
  assert.equal(reads, 1);
});

test("stopping cancels the retry", () => {
  const { feed, streams, pass } = setup();
  feed.show(true);
  streams[0].on.error();
  feed.stop();
  pass(LONGEST_RETRY_MS);
  assert.equal(streams.length, 1);
});
