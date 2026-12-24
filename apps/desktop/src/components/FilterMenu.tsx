import { Funnel } from "lucide-react";
import type { ReactNode } from "react";
import { useId } from "react";

import { cn } from "@/lib/utils";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import { Field, FieldGroup, FieldLabel, FieldTitle } from "./ui/field";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import { Switch } from "./ui/switch";

/**
 * A table's filters behind a funnel button, on the row of its search box.
 * The badge counts the filters that are on. Most only hide rows already
 * shown; a saved setting (the file's row filter) says so in its own words.
 */
export function FilterMenu({
  active,
  children,
  className,
  label: name,
}: {
  active: number;
  /** What the button and its dropdown are called, instead of "Bộ lọc". */
  label?: string;
  children: ReactNode;
  /** Width of the dropdown, for filters wider than a switch. */
  className?: string;
}) {
  const label = name ?? (active > 0 ? `Bộ lọc (${active} đang bật)` : "Bộ lọc");
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          variant="outline"
          size="icon"
          className={cn("relative data-[state=open]:border-primary", active > 0 && "border-primary text-primary")}
          aria-label={label}
          title={label}
        >
          <Funnel aria-hidden />
          {active > 0 && (
            <Badge className="absolute -top-1.5 -right-1.5 h-[18px] min-w-[18px] px-1 tabular-nums">{active}</Badge>
          )}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className={className ?? "w-[min(320px,calc(100vw-48px))]"}>
        <p className="eyebrow mb-2">{name ?? "Bộ lọc"}</p>
        <FieldGroup className="gap-3">{children}</FieldGroup>
      </PopoverContent>
    </Popover>
  );
}

/** One filter that is on or off. */
export function FilterSwitch({ label, checked, onChange }: { label: string; checked: boolean; onChange: (on: boolean) => void }) {
  const id = useId();
  return (
    <Field orientation="horizontal">
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Switch id={id} checked={checked} onCheckedChange={onChange} />
    </Field>
  );
}

/** One filter with a choice (a Select as its child, named by its own aria-label). */
export function FilterField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Field>
      <FieldTitle>{label}</FieldTitle>
      {children}
    </Field>
  );
}
