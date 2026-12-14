import { Children, isValidElement, useEffect, useId, useRef, useState } from "react";
import type { ComponentProps, KeyboardEvent, ReactNode } from "react";
import { Popover as PopoverPrimitive } from "radix-ui";
import { Check, ChevronDown } from "lucide-react";
import { cn } from "../lib/utils";
import { Input } from "./ui/input";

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
 * A drop-in for `<select>` (CR-012, WF-119), searchable since CR-023: same
 * props and `<option>` children. The trigger is a `combobox`; the open list is
 * a `listbox` under a search box that keeps the options holding every typed
 * word (marks and case ignored). Arrows move, Enter picks, Esc closes. The
 * list shows at most {@link VISIBLE_OPTIONS} options and scrolls. The current
 * value is on `data-value` for tests.
 */
export function Select({ value, onChange, children, disabled, className, ...rest }: SelectProps) {
  const options = optionsFrom(children);
  const current = String(value);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const listRef = useRef<HTMLUListElement>(null);
  const listId = useId();
  const shown = filterOptions(options, query);
  const label = options.find((o) => o.value === current)?.label ?? "";

  const openWith = (next: boolean) => {
    setOpen(next);
    setQuery("");
    const selected = options.findIndex((o) => o.value === current);
    setActive(selected >= 0 ? selected : Math.max(0, nextEnabled(options, 0, 1)));
  };
  const pick = (option: SelectOption | undefined) => {
    if (!option || option.disabled) {
      return;
    }
    setOpen(false);
    if (option.value !== current) {
      onChange({ target: { value: option.value } });
    }
  };
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      const next = nextEnabled(shown, active + step, step);
      if (next >= 0) {
        setActive(next);
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      pick(shown[active]);
    }
  };
  useEffect(() => {
    listRef.current?.querySelector<HTMLElement>(`[data-index="${active}"]`)?.scrollIntoView?.({ block: "nearest" });
  }, [active, open]);

  return (
    <PopoverPrimitive.Root open={open} onOpenChange={openWith}>
      <PopoverPrimitive.Trigger asChild>
        <button
          type="button"
          role="combobox"
          aria-haspopup="listbox"
          aria-expanded={open}
          aria-controls={open ? listId : undefined}
          {...rest}
          disabled={disabled}
          data-value={current}
          className={cn("select-trigger", className)}
          onKeyDown={(event) => {
            rest.onKeyDown?.(event);
            // As a native select: ↓ / ↑ on the closed control opens the list.
            if (!open && !disabled && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
              event.preventDefault();
              openWith(true);
            }
          }}
        >
          <span className="select-trigger-text">{label}</span>
          <ChevronDown size={14} aria-hidden className="shrink-0 text-neutral" />
        </button>
      </PopoverPrimitive.Trigger>
      <PopoverPrimitive.Portal>
        <PopoverPrimitive.Content
          align="start"
          sideOffset={2}
          collisionPadding={8}
          className="z-100 min-w-(--radix-popover-trigger-width) overflow-hidden rounded-md border border-line bg-surface text-sm text-navy shadow-(--shadow)"
        >
          <Input
            autoFocus
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActive(Math.max(0, nextEnabled(filterOptions(options, event.target.value), 0, 1)));
            }}
            onKeyDown={onKeyDown}
            placeholder="Tìm…"
            aria-label="Tìm trong danh sách"
            aria-controls={listId}
            className="block h-8 w-full rounded-none border-0 border-b border-line bg-transparent px-3 text-sm shadow-none outline-none focus-visible:ring-0"
          />
          <ul
            id={listId}
            ref={listRef}
            role="listbox"
            className="overflow-y-auto py-1"
            style={{ maxHeight: VISIBLE_OPTIONS * ROW_PX + LIST_PAD_PX }}
          >
            {shown.map((option, index) => (
              <li
                key={`${option.value}-${index}`}
                role="option"
                data-index={index}
                aria-selected={option.value === current}
                aria-disabled={option.disabled || undefined}
                data-highlighted={index === active || undefined}
                onPointerMove={() => !option.disabled && setActive(index)}
                onClick={() => pick(option)}
                className="relative flex h-8 cursor-default items-center gap-2 py-0 pr-3 pl-7 whitespace-nowrap select-none aria-disabled:text-neutral aria-selected:font-semibold data-highlighted:bg-blue-wash"
              >
                {option.value === current && <Check size={14} aria-hidden className="absolute left-2" />}
                {option.label}
              </li>
            ))}
          </ul>
          {shown.length === 0 && <p className="px-3 py-2 text-neutral">Không có lựa chọn khớp</p>}
        </PopoverPrimitive.Content>
      </PopoverPrimitive.Portal>
    </PopoverPrimitive.Root>
  );
}
