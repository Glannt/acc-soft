import { readOnlyText } from "../lib/license";
import { useLicense } from "../lib/useLicense";

/** LIC-006: shown while the session may only look (expired, blocked, clock set back). */
export function ReadOnlyBanner() {
  const { view } = useLicense();
  if (view?.mode !== "READ_ONLY") {
    return null;
  }
  return (
    <div className="notice page-notice" role="status" data-testid="read-only-banner">
      <span className="notice-body">{readOnlyText(view.reason)}</span>
    </div>
  );
}
