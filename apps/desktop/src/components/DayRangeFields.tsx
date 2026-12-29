import { useId } from "react";

import type { RunDays } from "../types";
import { DatePicker } from "./DatePicker";
import { Field, FieldError, FieldLabel } from "./ui/field";

/** CR-046 §3.3: the days one "Lọc dòng" step keeps in this run, both ends in. */
export function DayRangeFields({
  title,
  days,
  today,
  disabled,
  onChange,
}: {
  title: string;
  days: Partial<RunDays>;
  today: string;
  disabled: boolean;
  onChange: (days: Partial<RunDays>) => void;
}) {
  const id = useId();
  const day = (key: "from" | "to", label: string) => (
    <Field className="w-auto">
      <FieldLabel id={`${id}-${key}-label`} htmlFor={`${id}-${key}`}>
        {label}
      </FieldLabel>
      <DatePicker
        id={`${id}-${key}`}
        labelId={`${id}-${key}-label`}
        value={days[key] ?? ""}
        today={today}
        disabled={disabled}
        onChange={(value) => onChange({ ...days, [key]: value })}
      />
    </Field>
  );
  return (
    <section className="folder-range" aria-label={`Khoảng ngày của ${title}`}>
      <strong>{title}</strong>
      <div className="folder-range-days">
        {day("from", "Từ ngày")}
        {day("to", "Đến ngày")}
      </div>
      {days.from && days.to && days.from > days.to && <FieldError>Từ ngày đang sau Đến ngày.</FieldError>}
    </section>
  );
}
