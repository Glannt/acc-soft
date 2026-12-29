import { CalendarIcon } from "lucide-react";
import { useState } from "react";
import { vi } from "react-day-picker/locale";

import { formatDate } from "../lib/format";
import { fromIsoDay, toIsoDay } from "../lib/isoDay";
import { Button } from "./ui/button";
import { Calendar } from "./ui/calendar";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";

/** Picks one day, `YYYY-MM-DD` in and out, on the shadcn calendar. */
export function DatePicker({
  id,
  labelId,
  value,
  today,
  disabled,
  onChange,
}: {
  id: string;
  /** The label's id: the button is named by it and by the day shown. */
  labelId: string;
  /** "" when no day is picked yet. */
  value: string;
  /** The business day now (Vietnam), not the computer's. */
  today: string;
  disabled?: boolean;
  onChange: (day: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const selected = value ? fromIsoDay(value) : undefined;
  const now = fromIsoDay(today);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          id={id}
          variant="outline"
          className="w-[212px] justify-between font-normal"
          aria-labelledby={`${labelId} ${id}`}
          disabled={disabled}
        >
          {value ? formatDate(value) : "Chọn ngày"}
          <CalendarIcon aria-hidden />
        </Button>
      </PopoverTrigger>
      <PopoverContent className="w-auto p-0" align="start">
        <Calendar
          mode="single"
          required
          locale={vi}
          captionLayout="dropdown"
          fixedWeeks
          autoFocus
          today={now}
          startMonth={new Date(now.getFullYear() - 10, 0)}
          endMonth={new Date(now.getFullYear() + 1, 11)}
          defaultMonth={selected}
          selected={selected}
          formatters={{ formatMonthDropdown: (month) => `Tháng ${month.getMonth() + 1}` }}
          onSelect={(day) => {
            onChange(toIsoDay(day));
            setOpen(false);
          }}
        />
      </PopoverContent>
    </Popover>
  );
}
