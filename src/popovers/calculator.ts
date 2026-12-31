/**
 * A conta do lançador: `+ - * / ^ %` (resto), parênteses e decimais com ponto ou vírgula. Um
 * parser descendente, sem `eval`.
 */

type Token = number | "+" | "-" | "*" | "/" | "^" | "%" | "(" | ")";

function tokenize(text: string): Token[] | null {
  const tokens: Token[] = [];
  const pattern = /\s*(?:(\d+(?:[.,]\d*)?|[.,]\d+)|([-+*/^%()]))\s*/y;
  while (pattern.lastIndex < text.length) {
    const match = pattern.exec(text);
    if (!match) return null;
    tokens.push(match[1] ? Number(match[1].replace(",", ".")) : (match[2] as Token));
  }
  return tokens;
}

class NotAnExpression extends Error {}

function evaluate(tokens: Token[]): { value: number; operations: number } {
  let at = 0;
  let operations = 0;
  let depth = 0;
  const take = <T extends Token>(...expected: T[]): T | undefined => {
    const token = tokens[at] as T;
    if (!expected.includes(token)) return undefined;
    at++;
    return token;
  };
  const sum = (): number => {
    let value = product();
    for (let op = take("+", "-"); op; op = take("+", "-")) {
      operations++;
      const right = product();
      value = op === "+" ? value + right : value - right;
    }
    return value;
  };
  const product = (): number => {
    let value = signed();
    for (let op = take("*", "/", "%"); op; op = take("*", "/", "%")) {
      operations++;
      const right = signed();
      value = op === "*" ? value * right : op === "/" ? value / right : value % right;
    }
    return value;
  };
  // O sinal vale menos que a potência (`-2^2` é -4), e o expoente pode ter o seu (`2^-1`).
  const signed = (): number => {
    // Um limite para uma fileira de sinais ou parênteses não estourar a pilha.
    if (++depth > 100) throw new NotAnExpression();
    const sign = take("+", "-");
    let value: number;
    if (sign) value = sign === "-" ? -signed() : signed();
    else {
      value = primary();
      if (take("^")) {
        operations++;
        value = value ** signed();
      }
    }
    depth--;
    return value;
  };
  const primary = (): number => {
    const token = tokens[at++];
    if (typeof token === "number") return token;
    if (token !== "(") throw new NotAnExpression();
    const value = sum();
    if (!take(")")) throw new NotAnExpression();
    return value;
  };
  const value = sum();
  if (at !== tokens.length) throw new NotAnExpression();
  return { value, operations };
}

/** O resultado, se o texto for mesmo uma conta (um número sozinho não é). */
export function calculate(text: string): string | null {
  const tokens = tokenize(text.trim());
  if (!tokens) return null;
  try {
    const { value, operations } = evaluate(tokens);
    if (!operations || !Number.isFinite(value)) return null;
    // 12 algarismos escondem o resto binário (0.1 + 0.2); `+ 0` tira o "-0".
    const result = String(Number(value.toPrecision(12)) + 0);
    return text.includes(",") ? result.replace(".", ",") : result;
  } catch (error) {
    if (error instanceof NotAnExpression) return null;
    throw error;
  }
}
