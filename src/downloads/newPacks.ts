import type * as api from "../api";
import type { ExpectPack } from "../App";
import { downloads, useJobs } from "./downloads";
import { isActive } from "./queue";

/** Starts something that ends in a new pack. */
export type Run = (task: {
  label: string;
  key: string;
  icon?: string | null;
  work: (onStep: (step: api.Step) => void) => Promise<api.Pack>;
}) => void;

export const runWith =
  (expectPack: ExpectPack): Run =>
  (task) => {
    const arrived = expectPack();
    downloads.run({
      ...task,
      done: (pack) => arrived(pack, { text: `${pack.name} was added to your packs` }),
    });
  };

/** The unfinished install with this key. */
export function useInstalls() {
  const jobs = useJobs().filter((job) => isActive(job) && !job.task.pack);
  return (key: string) => jobs.find((job) => job.task.key === key);
}
