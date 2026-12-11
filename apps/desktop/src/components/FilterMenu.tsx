import { Funnel } from "lucide-react";
import { Switch } from "radix-ui";
import type { ReactNode } from "react";
import { useId } from "react";

import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";

/**
 * A table's filters behind a funnel button, on the row of its search box.
 * The badge counts the filters that are on. Most only hide rows already
 * shown; a saved setting (the file's row filter) says so in its own words.
 */
export function FilterMenu({
  active,
  children,
  className,
}: {
  active: number;
  children: ReactNode;
  /** Width of the dropdown, for filters wider than a switch. */
  className?: string;
}) {
  const label = active > 0 ? `Bộ lọc (${active} đang bật)` : "Bộ lọc";
  return (
    <Popover>
      <PopoverTrigger asChild>
        <button type="button" className={active > 0 ? "filter-trigger is-active" : "filter-trigger"} aria-label={label} title={label}>
          <Funnel size={16} aria-hidden />
          {active > 0 && <span className="filter-count">{active}</span>}
        </button>
      </PopoverTrigger>
      <PopoverContent align="end" className={className ?? "w-[min(320px,calc(100vw-48px))]"}>
        <p className="eyebrow mb-2">Bộ lọc</p>
        <div className="filter-menu">{children}</div>
      </PopoverContent>
    </Popover>
  );
}

/** One filter that is on or off. */
export function FilterSwitch({ label, checked, onChange }: { label: string; checked: boolean; onChange: (on: boolean) => void }) {
  const id = useId();
  return (
    <div className="filter-row">
      <label htmlFor={id}>{label}</label>
      <Switch.Root id={id} className="switch" checked={checked} onCheckedChange={onChange}>
        <Switch.Thumb className="switch-thumb" />
      </Switch.Root>
    </div>
  );
}

/** One filter with a choice (a Select as its child). */
export function FilterField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="filter-field">
      <span className="aside-label">{label}</span>
      {children}
    </div>
  );
}
