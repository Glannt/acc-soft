// Error shapes coming back from Tauri commands (UI contract 0.3.0, FOUND-008).

/** Error returned by every Rust command: stable code + Vietnamese message. */
export interface CommandError {
  code: string;
  message: string;
}

function isCommandError(error: unknown): error is CommandError {
  return (
    typeof error === "object" &&
    error !== null &&
    typeof (error as CommandError).code === "string" &&
    typeof (error as CommandError).message === "string"
  );
}

/** The stable error code, when the error came from a command. */
export function errorCode(error: unknown): string | null {
  return isCommandError(error) ? error.code : null;
}

/** Message for the accountant; command errors keep their code for support. */
export function errorMessage(error: unknown): string {
  if (isCommandError(error)) {
    return `${error.message} (mã lỗi ${error.code})`;
  }
  if (typeof error === "string") {
    return error;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Đã xảy ra lỗi không xác định.";
}
