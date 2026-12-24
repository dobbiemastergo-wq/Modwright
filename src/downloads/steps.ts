import type { Step } from "../api";

/** Whether every file is done, and only the last part of the work is left. */
export const isFinishing = ({ done, total }: Step) => done >= total;

/** Only for steps with a total. */
export const stepText = (step: Step) =>
  isFinishing(step) ? "finishing up" : `${step.done} of ${step.total}`;
