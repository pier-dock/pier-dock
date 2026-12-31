import { test } from "node:test";
import assert from "node:assert/strict";
import { calculate } from "./calculator.ts";

test("arithmetic with precedence, parentheses and both decimal separators", () => {
  const cases: [string, string][] = [
    ["2+2", "4"],
    [" 2 + 3 * 4 ", "14"],
    ["(2+3)*4", "20"],
    ["10/4", "2.5"],
    ["10 % 4", "2"],
    ["2^3^2", "512"],
    ["-2^2", "-4"],
    ["2^-1", "0.5"],
    ["-(3-5)", "2"],
    ["0.1+0.2", "0.3"],
    ["1,5*2", "3"],
    ["7/2,0", "3,5"],
    [".5+.25", "0.75"],
    ["0*-1", "0"],
  ];
  for (const [input, result] of cases) assert.equal(calculate(input), result, input);
});

test("only real expressions get a result", () => {
  const not = ["", "42", "-5", "(5)", "firefox", "1-password", "3.2.1+1", "2+", "(2+3", "2+3)", "2 3", "1/0", "0/0", "2**3", "9^999999", "()", "-".repeat(5000) + "1", "(".repeat(5000)];
  for (const input of not) assert.equal(calculate(input), null, input.slice(0, 20));
});
