import { Header, HeaderGlobalAction, HeaderGlobalBar } from "@carbon/react";
import { GearIcon, MoonIcon, SunIcon } from "@phosphor-icons/react";
import { useColorMode } from "../hooks/useColorMode";

/** `onOpenSettings` is missing until the settings are loaded. */
export function AppHeader({ onOpenSettings }: { onOpenSettings?: () => void }) {
  const { mode, toggle } = useColorMode();
  const dark = mode === "dark";

  return (
    <Header aria-label="scand">
      <span className="app-name">scand</span>
      <HeaderGlobalBar>
        <HeaderGlobalAction
          aria-label={dark ? "Passer en mode clair" : "Passer en mode sombre"}
          tooltipAlignment="end"
          onClick={toggle}
        >
          {dark ? <SunIcon size={20} /> : <MoonIcon size={20} />}
        </HeaderGlobalAction>
        {onOpenSettings && (
          <HeaderGlobalAction aria-label="Réglages" tooltipAlignment="end" onClick={onOpenSettings}>
            <GearIcon size={20} />
          </HeaderGlobalAction>
        )}
      </HeaderGlobalBar>
    </Header>
  );
}
