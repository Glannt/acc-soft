import { Children, isValidElement } from "react";
import type { ComponentProps, ReactNode } from "react";
import { Select as SelectPrimitive } from "radix-ui";
import { Check, ChevronDown } from "lucide-react";
import { cn } from "../lib/utils";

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

/**
 * Radix Select forbids an item whose value is "" (it means "no value"); the app
 * uses `<option value="">` for "— chọn —", so "" travels as this key inside.
 */
export const EMPTY_ITEM = "\u0000empty";
export const toItem = (value: string) => (value === "" ? EMPTY_ITEM : value);
export const fromItem = (item: string) => (item === EMPTY_ITEM ? "" : item);

type SelectProps = Omit<ComponentProps<"button">, "onChange" | "value" | "children"> & {
  value: string | number;
  /** Same shape as a native change event, so call sites read `event.target.value`. */
  onChange: (event: { target: { value: string } }) => void;
  /** `<option>` elements, as for a native `<select>`. */
  children: ReactNode;
};

/**
 * A drop-in for `<select>` on Radix Select (CR-012, WF-119): same props and
 * `<option>` children; the open list shows at most {@link VISIBLE_OPTIONS}
 * options and scrolls. The current value is on `data-value` for tests.
 */
export function Select({ value, onChange, children, disabled, className, ...rest }: SelectProps) {
  const options = optionsFrom(children);
  const current = String(value);
  return (
    <SelectPrimitive.Root
      value={toItem(current)}
      disabled={disabled}
      onValueChange={(item) => {
        const next = fromItem(item);
        if (next !== current) {
          onChange({ target: { value: next } });
        }
      }}
    >
      <SelectPrimitive.Trigger {...rest} data-value={current} className={cn("select-trigger", className)}>
        <span className="select-trigger-text">
          <SelectPrimitive.Value />
        </span>
        <SelectPrimitive.Icon asChild>
          <ChevronDown size={14} aria-hidden className="shrink-0 text-ink-faint" />
        </SelectPrimitive.Icon>
      </SelectPrimitive.Trigger>
      <SelectPrimitive.Portal>
        <SelectPrimitive.Content
          position="popper"
          sideOffset={2}
          collisionPadding={8}
          className="z-100 min-w-(--radix-select-trigger-width) overflow-hidden rounded-[3px] border border-rule-strong bg-paper-raised text-sm text-ink shadow-[0_6px_18px_rgba(0,0,0,0.14)]"
        >
          <SelectPrimitive.Viewport className="py-1" style={{ maxHeight: VISIBLE_OPTIONS * ROW_PX + LIST_PAD_PX }}>
            {options.map((option, index) => (
              <SelectPrimitive.Item
                key={`${option.value}-${index}`}
                value={toItem(option.value)}
                disabled={option.disabled}
                className="relative flex h-8 cursor-default items-center gap-2 py-0 pr-3 pl-7 whitespace-nowrap outline-none select-none data-disabled:text-ink-faint data-highlighted:bg-accent-wash data-[state=checked]:font-semibold"
              >
                <SelectPrimitive.ItemIndicator className="absolute left-2 inline-flex">
                  <Check size={14} aria-hidden />
                </SelectPrimitive.ItemIndicator>
                <SelectPrimitive.ItemText>{option.label}</SelectPrimitive.ItemText>
              </SelectPrimitive.Item>
            ))}
          </SelectPrimitive.Viewport>
        </SelectPrimitive.Content>
      </SelectPrimitive.Portal>
    </SelectPrimitive.Root>
  );
}
