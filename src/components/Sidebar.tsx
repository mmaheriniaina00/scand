import { Button } from "@carbon/react";
import { GearIcon, MagnifyingGlassIcon, MoonIcon, SunIcon } from "@phosphor-icons/react";
import type { Book } from "../api";
import { useColorMode } from "../hooks/useColorMode";
import { BookList } from "./BookList";

interface Props {
  books: Book[];
  /** URL of the open book, none while searching. */
  current: string | undefined;
  onSearch: () => void;
  onOpen: (url: string) => void;
  /** Missing until the settings are loaded. */
  onOpenSettings?: () => void;
}

export function Sidebar({ books, current, onSearch, onOpen, onOpenSettings }: Props) {
  const { mode, toggle } = useColorMode();
  const dark = mode === "dark";

  return (
    <aside className="sidebar">
      <div className="sidebar__search">
        <Button kind="tertiary" size="md" renderIcon={MagnifyingGlassIcon} title="Ctrl + K" onClick={onSearch}>
          Chercher un manga
        </Button>
      </div>

      <nav className="sidebar__books" aria-label="Bibliothèque">
        {books.length > 0 && <BookList books={books} current={current} onOpen={onOpen} />}
      </nav>

      <div className="sidebar__footer">
        <Button kind="ghost" size="md" renderIcon={GearIcon} disabled={!onOpenSettings} onClick={onOpenSettings}>
          Réglages
        </Button>
        <Button
          kind="ghost"
          size="md"
          hasIconOnly
          renderIcon={dark ? SunIcon : MoonIcon}
          iconDescription={dark ? "Passer en mode clair" : "Passer en mode sombre"}
          tooltipAlignment="end"
          onClick={toggle}
        />
      </div>
    </aside>
  );
}
