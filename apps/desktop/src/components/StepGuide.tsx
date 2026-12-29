import { CircleHelp } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';

import { getWorkflowCatalog, openStepGuide } from '../api';
import { errorMessage } from '../lib/errors';
import type { WorkflowCatalog } from '../types';
import { Popover, PopoverAnchor, PopoverContent } from './ui/popover';

/** The catalog does not change while the app runs. */
let catalog: Promise<WorkflowCatalog> | null = null;

/** Time to move from the button into the popover before it closes. */
const LEAVE_MS = 150;

/**
 * CR-046 §7: the "?" of a step: when to use it, what it is like in Excel and
 * its page of the guide. Owner, 28/12/2026: shown while the pointer is on it,
 * kept by a click until a click elsewhere; never written out in the lists.
 */
export function StepGuide({ kind, children }: { kind: string; children?: ReactNode }) {
  const [spec, setSpec] = useState<WorkflowCatalog['nodes'][number] | null>(null);
  const [hovered, setHovered] = useState(false);
  const [pinned, setPinned] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const leaving = useRef<number | undefined>(undefined);
  useEffect(() => {
    let shown = true;
    catalog ??= getWorkflowCatalog();
    catalog
      .then((found) => shown && setSpec(found.nodes.find((n) => n.kind === kind) ?? null))
      .catch(() => {
        catalog = null;
      });
    return () => {
      shown = false;
      window.clearTimeout(leaving.current);
    };
  }, [kind]);
  const enter = () => {
    window.clearTimeout(leaving.current);
    setHovered(true);
  };
  const leave = () => {
    window.clearTimeout(leaving.current);
    leaving.current = window.setTimeout(() => setHovered(false), LEAVE_MS);
  };
  if (!spec) {
    return null;
  }
  return (
    <Popover
      open={hovered || pinned}
      onOpenChange={(open) => {
        if (!open) {
          setHovered(false);
          setPinned(false);
        }
      }}
    >
      <PopoverAnchor asChild>
        <button
          ref={button}
          type='button'
          className='step-guide'
          aria-label={`Hướng dẫn: ${spec.label}`}
          aria-expanded={hovered || pinned}
          // Only a pointer that moves: a dialog opening under one at rest must
          // not show the guide, which would then take the first Esc.
          onPointerMove={(event) =>
            event.pointerType === 'mouse' && (event.movementX !== 0 || event.movementY !== 0) && enter()
          }
          onPointerLeave={leave}
          onClick={() => setPinned((on) => !on)}
        >
          <CircleHelp
            size={16}
            aria-hidden
          />
        </button>
      </PopoverAnchor>
      <PopoverContent
        align='start'
        className='step-guide-text'
        aria-label={`Hướng dẫn: ${spec.label}`}
        onPointerEnter={enter}
        onPointerLeave={leave}
        // React events cross the portal: the step list would start a drag.
        onPointerDown={(event) => event.stopPropagation()}
        // A click on the "?" itself is its own business, see onClick.
        onInteractOutside={(event) => {
          if (button.current?.contains(event.target as Node)) event.preventDefault();
        }}
        // The pointer passing by must not move the keyboard focus.
        onOpenAutoFocus={(event) => hovered && event.preventDefault()}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          if (document.activeElement === document.body) button.current?.focus({ preventScroll: true });
        }}
      >
        <p>{spec.description}</p>
        {children}
        {spec.excel && <p className='muted'>Giống trong Excel: {spec.excel}</p>}
        <button
          type='button'
          className='link-button'
          onClick={() => {
            setFailed(null);
            openStepGuide(kind).catch((error: unknown) => setFailed(errorMessage(error)));
          }}
        >
          Xem hướng dẫn đầy đủ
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
      </PopoverContent>
    </Popover>
  );
}
