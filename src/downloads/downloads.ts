import { useSyncExternalStore } from "react";
import { stopReporting } from "../api";
import { isActive, type Job, Queue } from "./queue";

/** Everything that takes a while. It goes on whatever page is open. */
export const downloads = new Queue(stopReporting);

export const useJobs = () => useSyncExternalStore(downloads.subscribe, () => downloads.jobs);

/** The unfinished work that was started with this key, for one pack. */
export function useJob(key: string, pack: string) {
  const is = (job: Job) =>
    isActive(job) && job.task.key === key && job.task.pack?.id === pack;
  return useJobs().find(is) ?? null;
}

/** What a page shows while its work can't start yet. */
export const waitingFor = (job: Job | null) =>
  job?.state === "waiting" ? "Waiting for what the pack is busy with" : undefined;
