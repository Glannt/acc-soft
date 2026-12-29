import type { LeftOutFiles, ScannedFile, SkippedFile, SkipReason } from "../types";
import type { DayChoice, FolderDay } from "./folderDays";
import { filesOfDay } from "./folderDays";
import { filesInRange } from "./mergedDays";
import type { RangeChoice } from "./mergedDays";
import { formatDate, formatNumber } from "./format";
import { matchesSearch } from "./search";

// CR-046 §3.1: the files of a folder a run leaves out. The core opens them to
// learn their days and decides what they affect; here they are only listed.

const left = (files: ScannedFile[], reason: SkipReason) => files.map(({ path }) => ({ path, reason }));

/** Files of a folder read as one table that are not read; the core drops one named for other days unless its lines say otherwise. */
export function leftOutOfRange(files: ScannedFile[], choice: RangeChoice = {}): LeftOutFiles | null {
  const { from, to, listed, read, undated } = filesInRange(files, choice);
  if (!from || !to) {
    return null;
  }
  const byName = filesInRange(files, { ...choice, name: "", from, to });
  const others = [...byName.listed, ...byName.undated].filter((file) => !listed.includes(file) && !undated.includes(file));
  const known = new Set([...listed, ...undated, ...others]);
  return {
    from,
    to,
    files: [
      ...left(listed.filter((file) => !read.includes(file)), "UNTICKED"),
      ...left(others, "NAME_FILTER"),
      ...left(undated, "NO_DAY_IN_NAME"),
      ...left(files.filter((file) => !known.has(file)), "OTHER_DAY"),
    ],
  };
}

/** Files of a folder read day by day that the run of `day` does not read. */
export function leftOutOfDay(files: ScannedFile[], day: FolderDay, step: string, choice: DayChoice | undefined): LeftOutFiles {
  const picked = filesOfDay(day, choice)[step];
  return {
    from: day.date,
    to: day.date,
    files: [
      ...left((day.files[step] ?? []).filter((file) => file.path !== picked), "OTHER_PICKED"),
      ...left(files.filter((file) => !file.date), "NO_DAY_IN_NAME"),
      ...left(files.filter((file) => file.date && file.date !== day.date), "OTHER_DAY"),
    ],
  };
}

const reasonText: Record<SkipReason, string> = {
  UNTICKED: "bỏ chọn",
  OTHER_PICKED: "đã chọn tệp khác cho ngày này",
  NAME_FILTER: "tên không chứa chữ đã nhập",
  NO_DAY_IN_NAME: "không rõ một ngày",
  OTHER_DAY: "tệp của ngày khác",
  IDENTICAL: "giống hệt một tệp khác, chỉ đọc một",
  BROKEN: "không mở được",
};

const SHOWN = 5;

/** The first five, then how many more. */
function short(items: string[]): string {
  const rest = items.length - SHOWN;
  return items.slice(0, SHOWN).join(", ") + (rest > 0 ? ` và ${formatNumber(rest)} mục nữa` : "");
}

/** Why the run is not complete (`gaps`, one line per file), and the files only named. */
export function skippedText(files: SkippedFile[]): { gaps: string[]; named: string[] } {
  const gap = (file: SkippedFile) => {
    if (file.reason === "BROKEN") {
      return `Không đọc được ${file.fileName}. Chưa biết tệp này có ngày nào.`;
    }
    const why = `nhưng không đọc (${reasonText[file.reason]}).`;
    return file.days
      ? `${file.fileName} có dòng của ngày ${short(file.days.map(formatDate))} ${why}`
      : `${file.fileName} có dòng không rõ ngày ${why}`;
  };
  return {
    // One folder picked for two steps names a file once.
    gaps: [...new Set(files.filter((file) => file.affects).map(gap))],
    named: [...new Set(files.filter((file) => !file.affects).map((file) => `${file.fileName} (${reasonText[file.reason]})`))],
  };
}

/** Every day: "Lấy cả thư mục" has no range, so any line of a file left out is a gap. */
const ALWAYS = { from: "0001-01-01", to: "9999-12-31" };

/** What the user picked for a "Lấy cả thư mục" folder. */
export interface FolderPick {
  /** Only files whose name contains this. */
  name?: string;
  /** Paths unticked. */
  off?: string[];
  /** Of `off`: those a check could not read, left out by the app and not by the user. */
  broken?: string[];
}

/** CMB-003: the files a "Lấy cả thư mục" step reads, whatever their names, and those it leaves out. */
export function pickedFiles(files: ScannedFile[], { name = "", off = [], broken = [] }: FolderPick = {}): { read: ScannedFile[]; leftOut: LeftOutFiles } {
  const named = files.filter((file) => matchesSearch(name, [file.name]));
  return {
    read: named.filter((file) => !off.includes(file.path)),
    leftOut: {
      ...ALWAYS,
      files: [
        ...left(named.filter((file) => off.includes(file.path) && !broken.includes(file.path)), "UNTICKED"),
        ...left(named.filter((file) => off.includes(file.path) && broken.includes(file.path)), "BROKEN"),
        ...left(files.filter((file) => !named.includes(file)), "NAME_FILTER"),
      ],
    },
  };
}
