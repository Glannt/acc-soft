import { skippedText } from "../lib/skippedFiles";
import type { SkippedFile } from "../types";
import { Alert, AlertDescription, AlertTitle } from "./ui/alert";

/** CR-046 §3.1: the files of the folders a run did not read, first those that leave it incomplete. */
export function SkippedFiles({ files }: { files: SkippedFile[] }) {
  const { gaps, named } = skippedText(files);
  return (
    <>
      {gaps.length > 0 && (
        <Alert className="mt-4 border-warn-line bg-warn-wash text-warn-text" role="status">
          <AlertTitle>Chưa đầy đủ</AlertTitle>
          <AlertDescription>
            <ul aria-label="Tệp chưa đọc có dữ liệu của lần chạy">
              {gaps.map((text) => (
                <li key={text}>{text}</li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      )}
      {named.length > 0 && (
        <details>
          <summary>Tệp không đọc ({named.length})</summary>
          <ul>
            {named.map((text) => (
              <li key={text}>{text}</li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
