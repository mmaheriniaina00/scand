import type { Reader, Site, Unit } from "./types";

export const siteNames: Record<Site, string> = {
  "anime-sama": "anime-sama",
  "scan-vf": "scan-vf.net",
  "lel-scan": "lelscan.net",
  "sushi-scan": "sushiscan.net",
};

export const sites = Object.keys(siteNames) as Site[];

/** Both are masculine, so that sentences only change by this word. */
export const unitNames: Record<Unit, string> = {
  chapter: "chapitre",
  volume: "volume",
};

export const readerNames: Record<"Kobo" | "Kindle", [Reader, string][]> = {
  Kobo: [
    ["kobo-nia", "Kobo Nia"],
    ["kobo-clara", "Kobo Clara"],
    ["kobo-libra", "Kobo Libra"],
    ["kobo-elipsa", "Kobo Elipsa"],
    ["kobo-sage", "Kobo Sage, Forma"],
  ],
  Kindle: [
    ["kindle", "Kindle (2022, 2024), Paperwhite 3 et 4"],
    ["kindle-paperwhite11", "Kindle Paperwhite (2021)"],
    ["kindle-paperwhite12", "Kindle Paperwhite (2024), Colorsoft, Oasis"],
    ["kindle-scribe", "Kindle Scribe"],
  ],
};
