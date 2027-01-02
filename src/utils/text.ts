export const plural = (n: number, word: string) => `${n} ${word}${n > 1 ? "s" : ""}`;

export const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** French puts a space before these signs: a line must not start with one of them. */
export const keepPunctuation = (text: string) => text.replace(/ (?=[:;?!»])/g, "\u00a0").replace(/« /g, "«\u00a0");
