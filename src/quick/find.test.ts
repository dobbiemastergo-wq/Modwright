import { expect, test } from "vitest";
import { find, isCollection, startsWords } from "./find";

const all = ["Far horizons", "Cosy Valley", "Valley of Tom", "Mod Menu", "Evalley"];
const search = (text: string) => find(all, text, (one) => one);

test("puts what starts with the search first", () => {
  expect(search("val")).toEqual(["Valley of Tom", "Cosy Valley", "Evalley"]);
});

test("needs every word, in any order", () => {
  expect(search("tom  valley")).toEqual(["Valley of Tom"]);
  expect(search("valley tim")).toEqual([]);
});

test("gives everything when there is no search", () => {
  expect(search(" ")).toEqual(all);
});

test("tells the start of a word from the middle of one", () => {
  expect(startsWords("RAM memory gb", "mem ram")).toBe(true);
  expect(startsWords("Framed blocks", "ram")).toBe(false);
});

test("knows a link to a collection", () => {
  expect(isCollection(" https://modrinth.com/collection/JSXAlxBY")).toBe(true);
  expect(isCollection("modrinth.com/collection/JSXAlxBY")).toBe(true);
  expect(isCollection("https://modrinth.com/mod/sodium")).toBe(false);
  expect(isCollection("collection")).toBe(false);
});
