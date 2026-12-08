import { Children, isValidElement, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode, SelectHTMLAttributes } from "react";
import { createPortal } from "react-dom";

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
 * Whether a scroll of `target` moves the trigger, so the placed list must close.
 * A text field that scrolls its own text back when it loses focus does not
 * (WF-091: the list opened and closed at once after typing a long message).
 */
export function movesTrigger(target: EventTarget | null, trigger: Node | null): boolean {
  const node = target as Partial<Node> | null;
  return !!trigger && typeof node?.contains === "function" && node.contains(trigger);
}

type SelectProps = Omit<SelectHTMLAttributes<HTMLSelectElement>, "onChange" | "value" | "multiple" | "size"> & {
  value: string | number;
  /** Same shape as a native change event, so call sites read `event.target.value`. */
  onChange: (event: { target: { value: string } }) => void;
};

/**
 * A drop-in for `<select>` whose open list shows at most
 * {@link VISIBLE_OPTIONS} options and scrolls, so long lists stay on screen.
 * The trigger is still a native `<select>` (existing styles and labels keep
 * working); only its list is replaced.
 */
export function Select({ value, onChange, children, disabled, onKeyDown, ...rest }: SelectProps) {
  const options = optionsFrom(children);
  const current = String(value);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [place, setPlace] = useState<{ top: number; left: number; width: number } | null>(null);
  const trigger = useRef<HTMLSelectElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const listId = useId();

  const show = () => {
    if (disabled || options.length === 0) {
      return;
    }
    setActive(Math.max(0, options.findIndex((o) => o.value === current)));
    setOpen(true);
  };
  const choose = (index: number) => {
    const option = options[index];
    if (!option || option.disabled) {
      return;
    }
    setOpen(false);
    if (option.value !== current) {
      onChange({ target: { value: option.value } });
    }
  };
  const step = (from: number, by: number) => {
    for (let i = from + by; i >= 0 && i < options.length; i += by) {
      if (!options[i].disabled) {
        return i;
      }
    }
    return from;
  };

  useLayoutEffect(() => {
    if (!open || !trigger.current) {
      return;
    }
    const rect = trigger.current.getBoundingClientRect();
    const height = Math.min(options.length, VISIBLE_OPTIONS) * ROW_PX + LIST_PAD_PX;
    const below = window.innerHeight - rect.bottom;
    const up = below < height && rect.top > below;
    setPlace({ top: up ? rect.top - height - 2 : rect.bottom + 2, left: rect.left, width: rect.width });
  }, [open, options.length]);

  useEffect(() => {
    if (!open) {
      return;
    }
    const outside = (event: Event) => {
      const target = event.target as Node;
      if (!list.current?.contains(target) && !trigger.current?.contains(target)) {
        setOpen(false);
      }
    };
    // The list is placed once; scrolling the page or a modal closes it.
    const scrolled = (event: Event) => {
      if (movesTrigger(event.target, trigger.current)) {
        setOpen(false);
      }
    };
    const resized = () => setOpen(false);
    document.addEventListener("mousedown", outside);
    window.addEventListener("scroll", scrolled, true);
    window.addEventListener("resize", resized);
    return () => {
      document.removeEventListener("mousedown", outside);
      window.removeEventListener("scroll", scrolled, true);
      window.removeEventListener("resize", resized);
    };
  }, [open]);

  useEffect(() => {
    if (open && active >= 0) {
      list.current?.children[active]?.scrollIntoView({ block: "nearest" });
    }
  }, [open, active]);

  const keys = (event: KeyboardEvent<HTMLSelectElement>) => {
    const handled = () => {
      event.preventDefault();
      event.stopPropagation();
    };
    // Esc on an open list closes the list only, even after a Radix dialog's
    // document listener has already prevented it to stay open (CR-012).
    if (open && event.key === "Escape") {
      handled();
      setOpen(false);
      return;
    }
    onKeyDown?.(event);
    if (event.defaultPrevented) {
      return;
    }
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " ", "F4"].includes(event.key) || (event.altKey && event.key === "ArrowDown")) {
        handled();
        show();
      }
      return;
    }
    switch (event.key) {
      case "ArrowDown":
        handled();
        setActive((i) => step(i, 1));
        break;
      case "ArrowUp":
        handled();
        setActive((i) => step(i, -1));
        break;
      case "Home":
        handled();
        setActive(step(-1, 1));
        break;
      case "End":
        handled();
        setActive(step(options.length, -1));
        break;
      case "Enter":
      case " ":
        handled();
        choose(active);
        break;
      case "Tab":
        setOpen(false);
        break;
      default:
        handled();
    }
  };

  return (
    <>
      <select
        {...rest}
        ref={trigger}
        value={current}
        disabled={disabled}
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-activedescendant={open && active >= 0 ? `${listId}-${active}` : undefined}
        // The native list never opens; the scrolling list below replaces it.
        onMouseDown={(event) => {
          event.preventDefault();
          trigger.current?.focus();
          if (open) {
            setOpen(false);
          } else {
            show();
          }
        }}
        onKeyDown={keys}
        onChange={() => undefined}
      >
        {children}
      </select>
      {open &&
        place &&
        createPortal(
          <ul
            ref={list}
            id={listId}
            role="listbox"
            className="select-list"
            style={{
              top: place.top,
              left: place.left,
              minWidth: place.width,
              maxHeight: VISIBLE_OPTIONS * ROW_PX + LIST_PAD_PX,
            }}
          >
            {options.map((option, index) => (
              <li
                key={`${option.value}-${index}`}
                id={`${listId}-${index}`}
                role="option"
                aria-selected={option.value === current}
                aria-disabled={option.disabled || undefined}
                className={index === active ? "is-active" : undefined}
                onMouseDown={(event) => event.preventDefault()}
                onMouseEnter={() => !option.disabled && setActive(index)}
                onClick={() => choose(index)}
              >
                {option.label}
              </li>
            ))}
          </ul>,
          document.body,
        )}
    </>
  );
}
