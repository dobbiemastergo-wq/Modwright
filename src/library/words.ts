/** What deleting a pack takes along. The number of worlds is missing until it is known. */
export function whatGoes(worlds: number | undefined): string {
  const pack = "The whole pack moves to the Recycle Bin";
  if (worlds === 0) return `${pack}.`;
  if (worlds === undefined) return `${pack}, with any worlds in it.`;
  return `${pack}, with the ${worlds === 1 ? "world" : `${worlds} worlds`} in it.`;
}
