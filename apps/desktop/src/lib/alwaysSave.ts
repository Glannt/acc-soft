/** CR-023 "Luôn lưu khi chạy", kept on this computer; on unless turned off (CR-041). */
const KEY = "acc-soft.run.always-save";

export const alwaysSaves = (): boolean => localStorage.getItem(KEY) !== "0";

export const setAlwaysSaves = (on: boolean): void => localStorage.setItem(KEY, on ? "1" : "0");
