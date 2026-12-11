import { useRef, useState } from "react";
import type { ReactNode } from "react";

export interface CardItem {
  id: string;
  /** Short name, for buttons read aloud ("Đưa Sản phẩm SALE lên"). */
  name: string;
  body: ReactNode;
}

/**
 * CR-023 §3.4: cards in order (order = priority). Drag a card by its handle
 * to move it (pointer events: the desktop webview takes HTML drag-and-drop
 * for files, CR-019), or use ↑ / ↓ from the keyboard. Clicking a card opens it.
 */
export function SortableCards({
  items,
  label,
  onMove,
  onOpen,
}: {
  items: CardItem[];
  label: string;
  onMove: (from: number, to: number) => void;
  onOpen: (index: number) => void;
}) {
  const refs = useRef<(HTMLLIElement | null)[]>([]);
  const [drag, setDrag] = useState<{ from: number; over: number } | null>(null);

  // The card under the pointer: the first whose middle is below it.
  const overAt = (y: number) => {
    const index = refs.current.findIndex((el) => {
      if (!el) {
        return false;
      }
      const box = el.getBoundingClientRect();
      return y < box.top + box.height / 2;
    });
    return index < 0 ? items.length - 1 : index;
  };

  return (
    <ol className="m-0 flex list-none flex-col gap-2 p-0" aria-label={label}>
      {items.map((item, index) => (
        <li
          key={item.id}
          ref={(el) => {
            refs.current[index] = el;
          }}
          data-testid="sortable-card"
          className={`flex items-stretch gap-2 rounded-md border bg-white ${
            drag && drag.over === index && drag.from !== index ? "border-blue-500 shadow" : "border-line"
          } ${drag?.from === index ? "opacity-60" : ""}`}
        >
          <button
            type="button"
            className="cursor-grab touch-none px-2 text-lg text-gray-400 hover:text-gray-700"
            aria-label={`Kéo để đổi thứ tự ${item.name}`}
            title="Kéo lên / xuống để đổi thứ tự"
            onPointerDown={(event) => {
              event.currentTarget.setPointerCapture(event.pointerId);
              setDrag({ from: index, over: index });
            }}
            onPointerMove={(event) => drag && setDrag({ ...drag, over: overAt(event.clientY) })}
            onPointerUp={() => {
              if (drag && drag.over !== drag.from) {
                onMove(drag.from, drag.over);
              }
              setDrag(null);
            }}
            onPointerCancel={() => setDrag(null)}
          >
            ⠿
          </button>
          <button
            type="button"
            className="flex min-w-0 grow items-start gap-2 py-2 text-left"
            aria-label={`Mở ${item.name}`}
            onClick={() => onOpen(index)}
          >
            <span className="pt-0.5 text-xs text-gray-500">{index + 1}.</span>
            {item.body}
          </button>
          <span className="flex flex-col justify-center pr-1">
            <button
              type="button"
              className="link-button px-1"
              aria-label={`Đưa ${item.name} lên`}
              disabled={index === 0}
              onClick={() => onMove(index, index - 1)}
            >
              ↑
            </button>
            <button
              type="button"
              className="link-button px-1"
              aria-label={`Đưa ${item.name} xuống`}
              disabled={index === items.length - 1}
              onClick={() => onMove(index, index + 1)}
            >
              ↓
            </button>
          </span>
        </li>
      ))}
    </ol>
  );
}
