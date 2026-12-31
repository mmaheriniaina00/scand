export const plural = (n: number, word: string) => `${n} ${word}${n > 1 ? "s" : ""}`;

export const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
