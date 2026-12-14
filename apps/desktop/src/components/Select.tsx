import { Children, isValidElement, useState } from "react";
import type { ComponentProps, ReactNode } from "react";
import { cn } from "../lib/utils";
import { Button } from "./ui/button";
import { CheckIcon, ChevronDownIcon } from "lucide-react";
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from "./ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";

/** Options visible at once; the list scrolls past this (owner, 06/12/2026). */
export const VISIBLE_OPTIONS = 5;
const ROW_PX = 32;
const LIST_PAD_PX = 8;

export interface SelectOption {
  value: string;
  label: string;
  disabled: boolean;
}

const textOf = (node: ReactNode): string =>
  Children.toArray(node)
    .map((child) =>
      typeof child === "string" || typeof child === "number"
        ? String(child)
        : isValidElement<{ children?: ReactNode }>(child)
          ? textOf(child.props.children)
          : "",
    )
    .join("");

/** The `<option>` children of a select, through fragments and mapped arrays. */
export function optionsFrom(children: ReactNode): SelectOption[] {
  return Children.toArray(children).flatMap((child): SelectOption[] => {
    if (!isValidElement<{ value?: unknown; disabled?: boolean; children?: ReactNode }>(child)) {
      return [];
    }
    if (child.type === "option") {
      return [
        {
          value: String(child.props.value ?? textOf(child.props.children)),
          label: textOf(child.props.children),
          disabled: Boolean(child.props.disabled),
        },
      ];
    }
    return optionsFrom(child.props.children);
  });
}

/** Lower case without Vietnamese marks, so "hoa don" finds "Hóa đơn". */
export const fold = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .replace(/đ/g, "d")
    .replace(/Đ/g, "D")
    .toLowerCase();

/** Options whose label holds every word of `query`, marks and case ignored. */
export function filterOptions(options: SelectOption[], query: string): SelectOption[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  return words.length === 0 ? options : options.filter((o) => words.every((w) => fold(o.label).includes(w)));
}

/** Index of the first enabled option at or after `from` (or before, going up); -1 when none. */
export function nextEnabled(options: SelectOption[], from: number, step: 1 | -1): number {
  for (let i = from; i >= 0 && i < options.length; i += step) {
    if (!options[i].disabled) {
      return i;
    }
  }
  return -1;
}

type SelectProps = Omit<ComponentProps<"button">, "onChange" | "value" | "children"> & {
  value: string | number;
  /** Same shape as a native change event, so call sites read `event.target.value`. */
  onChange: (event: { target: { value: string } }) => void;
  /** `<option>` elements, as for a native `<select>`. */
  children: ReactNode;
};

/**
 * A drop-in for `<select>` (CR-012, WF-119), searchable since CR-023, composed
 * as the stock shadcn Combobox (Popover + Command) since CR-032: same props and
 * `<option>` children. The trigger is a `combobox`; the open list is a
 * `listbox` under a search box that keeps the options holding every typed
 * word (marks and case ignored). Arrows move, Enter picks, Esc closes. The list
 * shows at most {@link VISIBLE_OPTIONS} options and scrolls. The current value
 * is on `data-value` for tests.
 */
export function Select({ value, onChange, children, disabled, className, ...rest }: SelectProps) {
  const options = optionsFrom(children);
  const current = String(value);
  const [open, setOpen] = useState(false);
  const selected = options.findIndex((o) => o.value === current);
  const label = options[selected]?.label ?? "";

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          variant="outline"
          role="combobox"
          aria-expanded={open}
          {...rest}
          disabled={disabled}
          data-value={current}
          className={cn("w-full min-w-0 justify-between font-normal", className)}
          onKeyDown={(event) => {
            rest.onKeyDown?.(event);
            // As a native select: ↓ / ↑ on the closed control opens the list.
            if (!open && !disabled && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
              event.preventDefault();
              setOpen(true);
            }
          }}
        >
          <span className="truncate">{label}</span>
          <ChevronDownIcon className="opacity-50" />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-auto min-w-(--radix-popover-trigger-width) p-0 data-[state=closed]:animate-none!">
        <Command
          defaultValue={`o${Math.max(0, selected)}`}
          filter={(_value, search, keywords) => (filterOptions([{ value: "", label: keywords?.[0] ?? "", disabled: false }], search).length > 0 ? 1 : 0)}
        >
          <CommandInput autoFocus placeholder="Tìm…" aria-label="Tìm trong danh sách" />
          <CommandList style={{ maxHeight: VISIBLE_OPTIONS * ROW_PX + LIST_PAD_PX }}>
            <CommandEmpty>Không có lựa chọn khớp</CommandEmpty>
            <CommandGroup>
              {options.map((option, index) => (
                <CommandItem
                  key={`${option.value}-${index}`}
                  value={`o${index}`}
                  keywords={[option.label]}
                  disabled={option.disabled}
                  data-checked={option.value === current || undefined}
                  onSelect={() => {
                    setOpen(false);
                    if (option.value !== current) {
                      onChange({ target: { value: option.value } });
                    }
                  }}
                >
                  {option.label}
                  <CheckIcon className={cn("ml-auto", option.value === current ? "opacity-100" : "opacity-0")} />
                </CommandItem>
              ))}
            </CommandGroup>
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
