import { CircleHelp } from 'lucide-react';
import { useState } from 'react';

import { openStepGuide } from '../api';
import { errorMessage } from '../lib/errors';

/** CR-046 §7: opens a step's page of the guide; `compact` shows only the icon. */
export function StepGuide({
  kind,
  label,
  compact = false,
}: {
  kind: string;
  label: string;
  compact?: boolean;
}) {
  const [failed, setFailed] = useState<string | null>(null);
  return (
    <>
      <button
        type='button'
        className={compact ? 'step-guide' : 'link-button step-guide'}
        aria-label={`Hướng dẫn: ${label}`}
        title={compact ? `Hướng dẫn: ${label}` : undefined}
        onClick={() => {
          setFailed(null);
          openStepGuide(kind).catch((error: unknown) => setFailed(errorMessage(error)));
        }}
      >
        <CircleHelp
          size={16}
          aria-hidden
        />
        {!compact && 'Hướng dẫn'}
      </button>
      {/* Stays, and can be selected: it holds the address to copy. */}
      {failed && (
        <p
          className='step-guide-failed'
          role='alert'
        >
          {failed}
        </p>
      )}
    </>
  );
}
