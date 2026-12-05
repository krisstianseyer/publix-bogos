const STOP_WORDS = new Set([
  "and",
  "the",
  "with",
  "for",
  "of",
  "or",
  "a",
  "an",
  "to",
]);

function singular(token: string): string {
  return token.length > 3 && token.endsWith("s") && !token.endsWith("ss")
    ? token.slice(0, -1)
    : token;
}

/** Same word rules as the backend: lowercase, no punctuation, no plurals. */
export function watchTokens(text: string): string[] {
  return text
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter((token) => token.length >= 2)
    .map(singular)
    .filter((token) => !STOP_WORDS.has(token));
}

/** The archive key of a product title. */
export function productKey(title: string): string {
  return watchTokens(title).join(" ");
}
