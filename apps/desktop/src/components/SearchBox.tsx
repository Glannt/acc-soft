import { Search } from "lucide-react";
import { cn } from "../lib/utils";
import { InputGroup, InputGroupAddon, InputGroupInput } from "./ui/input-group";

/** The search box over a table (same look as the workflow list's). */
export function SearchBox({
  value,
  onChange,
  label,
  placeholder,
  className,
}: {
  value: string;
  onChange: (value: string) => void;
  label: string;
  placeholder: string;
  className?: string;
}) {
  return (
    <InputGroup className={cn("wf-search bg-surface px-0", className)}>
      <InputGroupInput
        type="search"
        value={value}
        placeholder={placeholder}
        aria-label={label}
        onChange={(event) => onChange(event.target.value)}
      />
      <InputGroupAddon>
        <Search aria-hidden />
      </InputGroupAddon>
    </InputGroup>
  );
}
