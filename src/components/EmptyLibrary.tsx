import {
  StructuredListBody,
  StructuredListCell,
  StructuredListHead,
  StructuredListRow,
  StructuredListWrapper,
} from "@carbon/react";
import { type Site, siteNames } from "../api";

const examples: [Site, string][] = [
  ["anime-sama", "https://anime-sama.tv/catalogue/berserk/scan/vf/"],
  ["scan-vf", "https://www.scan-vf.net/one_piece"],
  ["lel-scan", "https://lelscan.net/one-piece/"],
];

export function EmptyLibrary() {
  return (
    <section className="empty">
      <h1>Colle le lien d'un manga</h1>
      <p>scand affiche tous ses chapitres. Tu choisis, il télécharge et crée les fichiers CBZ.</p>
      <StructuredListWrapper isCondensed isFlush aria-label="Exemples de liens">
        <StructuredListHead>
          <StructuredListRow head>
            <StructuredListCell head>Site</StructuredListCell>
            <StructuredListCell head>Exemple de lien</StructuredListCell>
          </StructuredListRow>
        </StructuredListHead>
        <StructuredListBody>
          {examples.map(([site, url]) => (
            <StructuredListRow key={site}>
              <StructuredListCell noWrap>{siteNames[site]}</StructuredListCell>
              <StructuredListCell className="empty__link">{url}</StructuredListCell>
            </StructuredListRow>
          ))}
        </StructuredListBody>
      </StructuredListWrapper>
    </section>
  );
}
