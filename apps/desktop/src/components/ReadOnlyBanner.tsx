import { readOnlyText } from "../lib/license";
import { useLicense } from "../lib/useLicense";
import { Alert, AlertDescription } from "./ui/alert";

/** LIC-006: shown while the session may only look (expired, blocked, clock set back). */
export function ReadOnlyBanner() {
  const { view } = useLicense();
  if (view?.mode !== "READ_ONLY") {
    return null;
  }
  return (
    <Alert className="mb-5" role="status" data-testid="read-only-banner">
      <AlertDescription>{readOnlyText(view.reason)}</AlertDescription>
    </Alert>
  );
}
