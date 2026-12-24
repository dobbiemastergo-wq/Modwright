import { expect, test, vi } from "vitest";
import type { Pack } from "../api";
import { changing, Queue, stopsWhenClosed, type Task } from "./queue";

const pack = (id: string) => ({ id, name: id }) as Pack;
const settle = () => new Promise((resolve) => setTimeout(resolve));

/** A queue with work that only ends when the test says so. */
function setup() {
  const ends = new Map<string, { ok: (value?: unknown) => void; fail: (error: unknown) => void }>();
  const steps = new Map<unknown, string>();
  const queue = new Queue(async (onStep) => ends.get(steps.get(onStep)!)!.fail("stopped"));
  queue.onFailure = vi.fn();
  const run = (label: string, more: Partial<Task<unknown>> = {}) =>
    queue.run({
      label,
      work: (onStep) => {
        steps.set(onStep, label);
        return new Promise((ok, fail) => ends.set(label, { ok, fail }));
      },
      ...more,
    });
  const states = () => queue.jobs.map((job) => `${job.task.label} ${job.state}`);
  return { queue, run, states, end: (label: string) => ends.get(label)! };
}

test("changes a pack one thing at a time, and other packs at the same time", async () => {
  const { run, states, end } = setup();
  run("a1", { pack: pack("a") });
  run("a2", { pack: pack("a") });
  run("b1", { pack: pack("b") });
  expect(states()).toEqual(["a1 running", "a2 waiting", "b1 running"]);
  end("a1").ok();
  await settle();
  expect(states()).toEqual(["a1 done", "a2 running", "b1 running"]);
});

test("runs three at once, but doesn't keep Play waiting", async () => {
  const { run, states, end } = setup();
  for (const label of ["1", "2", "3", "4"]) run(label);
  run("play", { hide: "at first" });
  expect(states().slice(3)).toEqual(["4 waiting", "play running"]);
  end("play").ok();
  end("2").fail("no internet");
  await settle();
  expect(states()).toEqual(["1 running", "2 failed", "3 running", "4 running"]);
});

test("forgets what is cancelled, and goes on with the next", async () => {
  const { queue, run, states } = setup();
  const done = vi.fn();
  const first = run("first", { pack: pack("a"), done });
  const second = run("second", { pack: pack("a") });
  run("third", { pack: pack("a") });
  queue.cancel(second);
  expect(states()).toEqual(["first running", "third waiting"]);
  queue.cancel(first);
  expect(states()[0]).toBe("first stopping");
  await settle();
  expect(states()).toEqual(["third running"]);
  expect(done).not.toHaveBeenCalled();
  expect(queue.onFailure).not.toHaveBeenCalled();
  await queue.cancelAll("a");
  expect(states()).toEqual([]);
});

test("shows a failure, and can try again", async () => {
  const { queue, run, states, end } = setup();
  const done = vi.fn();
  const id = run("add", { done });
  end("add").fail("no internet");
  await settle();
  expect(queue.jobs[0].error).toBe("no internet");
  expect(queue.onFailure).toHaveBeenCalledWith("no internet");
  queue.retry(id);
  expect(states()).toEqual(["add running"]);
  end("add").ok({ id: "new pack" });
  await settle();
  expect(done).toHaveBeenCalledOnce();
  expect(queue.jobs[0].packId).toBe("new pack");
  queue.clearFinished();
  expect(states()).toEqual([]);
});

test("only lists an import once a file was chosen", async () => {
  const { queue, run, states, end } = setup();
  run("import", { hide: "until step" });
  expect(queue.jobs[0].hidden).toBe(true);
  end("import").ok(null);
  await settle();
  expect(states()).toEqual([]);
});

test("knows the difference between a check and a change", () => {
  const { queue, run } = setup();
  run("check", { pack: pack("a"), check: true });
  expect(changing(queue.jobs, "a")).toBeUndefined();
  run("update", { pack: pack("a") });
  expect(changing(queue.jobs, "a")?.task.label).toBe("update");
});

test("only warns about closing when something would be lost", async () => {
  const { queue, run, end } = setup();
  run("a", { pack: pack("a") });
  run("checking", { check: true });
  run("choosing a file", { hide: "until step" });
  const lost = () => queue.jobs.filter(stopsWhenClosed).map((job) => job.task.label);
  expect(lost()).toEqual(["a"]);
  end("a").ok();
  await settle();
  expect(lost()).toEqual([]);
});
