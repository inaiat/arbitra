import type { SearchEntry } from "./generated/site-data.ts";

export interface RankedSearchResult {
  readonly entry: SearchEntry;
  readonly score: number;
}

const normalize = (text: string): string =>
  text.toLowerCase().normalize("NFD").replaceAll(/\p{M}/gu, "");

export const searchDocs = (
  index: readonly SearchEntry[],
  rawQuery: string,
  limit = 16,
): readonly RankedSearchResult[] => {
  const query = normalize(rawQuery.trim());
  if (query.length === 0) {
    return index
      .filter((entry) => entry.kind === "guide")
      .slice(0, 12)
      .map((entry) => ({ entry, score: 1 }));
  }

  const terms = query.split(/\s+/u).filter((term) => term.length > 0);
  const scored: RankedSearchResult[] = [];

  for (const entry of index) {
    const titleLower = normalize(entry.title);
    const subtitleLower = normalize(entry.subtitle);
    const keywordsLower = normalize(entry.keywords);

    let matchesAll = true;
    let score = 0;

    for (const term of terms) {
      if (titleLower === term) {
        score += 140;
      } else if (titleLower.startsWith(term)) {
        score += 90;
      } else if (titleLower.includes(term)) {
        score += 55;
      } else if (subtitleLower.includes(term)) {
        score += 28;
      } else if (keywordsLower.includes(term)) {
        score += 12;
      } else {
        matchesAll = false;
        break;
      }
    }

    if (!matchesAll) continue;
    if (entry.kind === "guide") score += 16;
    else if (entry.kind === "cli") score += 14;
    else if (entry.kind === "config") score += 13;
    else if (entry.kind === "mcp") score += 12;

    scored.push({ entry, score });
  }

  return scored
    .toSorted(
      (left, right) =>
        right.score - left.score || left.entry.title.localeCompare(right.entry.title),
    )
    .slice(0, limit);
};
