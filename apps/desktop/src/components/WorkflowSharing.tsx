import { useCallback, useEffect, useId, useState, type ReactNode } from "react";
import { toast } from "sonner";

import {
  dismissReceivedWorkflow,
  errorCode,
  errorMessage,
  findRecipient,
  listReceivedWorkflows,
  listWorkflows,
  prepareWorkflowCopy,
  receiveWorkflow,
  sendWorkflowCopy,
  sharingSettings,
} from "../api";
import { formatDateTime } from "../lib/format";
import { useLicense } from "../lib/useLicense";
import type { CopyPreview, ReceivedWorkflow, Recipient, SameNameChoice, Sharing } from "../types";
import { ConfirmDialog } from "./ConfirmDialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalHeader } from "./Modal";
import { Alert, AlertDescription } from "./ui/alert";
import { Button } from "./ui/button";
import { Dialog, DialogTitle } from "./ui/dialog";
import { Empty, EmptyDescription, EmptyHeader } from "./ui/empty";
import { Field, FieldContent, FieldDescription, FieldLabel } from "./ui/field";
import { Input } from "./ui/input";
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from "./ui/item";
import { Switch } from "./ui/switch";

/** A failed read with its retry: these screens need the server. */
function Failure({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <Alert variant="destructive" role="alert">
      <AlertDescription>
        {message}
        {onRetry && (
          <Button variant="outline" size="sm" onClick={onRetry}>
            Thử lại
          </Button>
        )}
      </AlertDescription>
    </Alert>
  );
}

/** The dialog both screens share; it stays open while a step runs. */
function SharingDialog({
  eyebrow,
  title,
  closeLabel,
  busy,
  onClose,
  children,
}: {
  eyebrow: string;
  title: string;
  closeLabel: string;
  busy: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onClose()}>
      <ModalContent className="sm:max-w-[600px]">
        <ModalHeader>
          <div>
            <p className="eyebrow">{eyebrow}</p>
            <DialogTitle>{title}</DialogTitle>
          </div>
          <ModalCloseButton label={closeLabel} />
        </ModalHeader>
        <ModalBody className="grid content-start gap-4 py-4">{children}</ModalBody>
      </ModalContent>
    </Dialog>
  );
}

/** Switched off on another machine: this screen must show the switch again. */
const isSharingOff = (cause: unknown) => errorCode(cause) === "SHARING_OFF";

/** The account's switch, read from the server when the dialog opens (CR-040 §4.3). */
function useSharing() {
  const [sharing, setSharing] = useState<Sharing | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const read = useCallback(() => {
    setError(null);
    sharingSettings()
      .then(setSharing)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);
  useEffect(read, [read]);
  const change = async (enabled: boolean) => {
    setSaving(true);
    try {
      setSharing(await sharingSettings(enabled));
    } catch (cause) {
      toast.error(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };
  return { sharing, error, saving, read, change };
}

function SharingSwitch({ state }: { state: ReturnType<typeof useSharing> }) {
  const id = useId();
  const { sharing, error, saving, read, change } = state;
  if (error) {
    return <Failure message={error} onRetry={read} />;
  }
  if (!sharing) {
    return <p className="muted m-0">Đang hỏi máy chủ…</p>;
  }
  return (
    <Field orientation="horizontal">
      <FieldContent>
        <FieldLabel htmlFor={id}>Cho phép chia sẻ quy trình</FieldLabel>
        <FieldDescription id={`${id}-help`}>Cho phép nhận và gửi quy trình từ người khác</FieldDescription>
      </FieldContent>
      <Switch
        id={id}
        aria-describedby={`${id}-help`}
        checked={sharing.enabled}
        disabled={saving}
        onCheckedChange={(checked) => void change(checked)}
      />
    </Field>
  );
}

/** "Gửi cho người khác…" (CR-040 §4.1): review every text, find the person, send. */
export function SendWorkflowModal({
  workflowKey,
  name,
  version,
  onClose,
}: {
  workflowKey: string;
  name: string;
  version: number;
  onClose: () => void;
}) {
  const id = useId();
  const state = useSharing();
  const [preview, setPreview] = useState<CopyPreview | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [code, setCode] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);
  /** The person found for `code`, and the id of this one sending: a retry keeps it. */
  const [found, setFound] = useState<{ person: Recipient; transferId: string } | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    prepareWorkflowCopy(workflowKey, version)
      .then((next) => !cancelled && setPreview(next))
      .catch((cause) => !cancelled && setPreviewError(errorMessage(cause)));
    return () => {
      cancelled = true;
    };
  }, [workflowKey, version]);

  const find = async () => {
    setBusy(true);
    setCodeError(null);
    try {
      setFound({ person: await findRecipient(code), transferId: crypto.randomUUID() });
    } catch (cause) {
      setCodeError(errorMessage(cause));
      if (isSharingOff(cause)) {
        state.read();
      }
    } finally {
      setBusy(false);
    }
  };

  const send = async () => {
    if (!found || !preview) {
      return;
    }
    setBusy(true);
    try {
      await sendWorkflowCopy({
        id: found.transferId,
        key: workflowKey,
        version,
        sha256: preview.sha256,
        code: found.person.code,
      });
      toast.success(`Đã gửi cho ${found.person.displayName}`);
      setCode("");
      setFound(null);
    } catch (cause) {
      toast.error("Chưa gửi được", { description: errorMessage(cause) });
      if (isSharingOff(cause)) {
        state.read();
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <SharingDialog
      eyebrow="Gửi cho người khác"
      title={`${name} · v${version}`}
      closeLabel="Đóng gửi quy trình"
      busy={busy}
      onClose={onClose}
    >
      {!state.sharing?.enabled ? (
        <SharingSwitch state={state} />
      ) : previewError ? (
        <Failure message={previewError} />
      ) : !preview ? (
        <p className="muted m-0">Đang đọc quy trình…</p>
      ) : (
        <>
          <p className="m-0">
            Người nhận có một bản riêng của v{version}. Bản nháp, tệp Excel và kết quả chạy không được gửi.
          </p>
          <section aria-labelledby={`${id}-texts`} className="grid gap-2">
            <h4 id={`${id}-texts`} className="m-0">
              Chữ sẽ được gửi
            </h4>
            <p className="m-0">Đừng gửi nếu có tên khách, số điện thoại hoặc số tài khoản.</p>
            {/* Focusable: the list scrolls, also from the keyboard. */}
            <div
              className="max-h-56 overflow-y-auto rounded-md border px-3 py-2 text-sm"
              tabIndex={0}
              role="region"
              aria-label="Danh sách chữ sẽ được gửi"
            >
              {preview.groups.map((group, index) => (
                <div key={index} className="mb-2">
                  <strong>{group.part}</strong>
                  <ul className="m-0 list-disc pl-5 break-words">
                    {group.texts.map((text) => (
                      <li key={text}>{text}</li>
                    ))}
                  </ul>
                </div>
              ))}
            </div>
          </section>
          <form
            className="grid gap-3"
            onSubmit={(event) => {
              event.preventDefault();
              void find();
            }}
          >
            <Field data-invalid={codeError ? true : undefined}>
              <FieldLabel htmlFor={`${id}-code`}>Mã nhận của người nhận</FieldLabel>
              <div className="flex gap-2">
                <Input
                  id={`${id}-code`}
                  value={code}
                  maxLength={32}
                  autoComplete="off"
                  spellCheck={false}
                  placeholder="Ví dụ: K7M2-9QXP"
                  disabled={busy}
                  aria-invalid={codeError ? true : undefined}
                  aria-describedby={`${id}-found`}
                  onChange={(event) => {
                    setCode(event.target.value);
                    setFound(null);
                    setCodeError(null);
                  }}
                />
                <Button type="submit" variant="outline" disabled={busy || !code.trim()}>
                  Tìm
                </Button>
              </div>
              <p id={`${id}-found`} role="status" className={codeError ? "m-0 text-destructive" : "m-0"}>
                {codeError ??
                  (found
                    ? `${found.person.displayName} · ${found.person.code}`
                    : "Người nhận mở “Được gửi” ở danh sách quy trình để lấy mã.")}
              </p>
            </Field>
            <div className="flex justify-end">
              <Button type="button" disabled={busy || !found} onClick={() => void send()}>
                {found ? `Gửi cho ${found.person.displayName}` : "Gửi"}
              </Button>
            </div>
          </form>
        </>
      )}
    </SharingDialog>
  );
}

/** "Được gửi" (CR-040 §4.2): the switch, this account's code and what is waiting. */
export function ReceivedWorkflowsModal({
  onCount,
  onOpen,
  onClose,
}: {
  onCount: (count: number) => void;
  onOpen: (key: string) => void;
  onClose: () => void;
}) {
  const id = useId();
  const state = useSharing();
  const { read } = state;
  /** `null` until the server answers. */
  const enabled = state.sharing?.enabled ?? null;
  const [items, setItems] = useState<ReceivedWorkflow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [dismissing, setDismissing] = useState<ReceivedWorkflow | null>(null);
  /** CR-045: its name is taken; the user picks "Ghi đè" or "Tạo quy trình mới". */
  const [clashing, setClashing] = useState<ReceivedWorkflow | null>(null);
  const { can } = useLicense();

  const load = useCallback(async () => {
    setError(null);
    try {
      const next = await listReceivedWorkflows();
      setItems(next);
      onCount(next.length);
    } catch (cause) {
      if (isSharingOff(cause)) {
        read();
      } else {
        setError(errorMessage(cause));
      }
    }
  }, [onCount, read]);

  useEffect(() => {
    if (enabled) {
      void load();
    } else if (enabled === false) {
      setItems(null);
      onCount(0);
    }
  }, [enabled, load, onCount]);

  /** Whether this account may write over the live workflow named `name`; the core checks again. */
  const mayReplace = async (name: string) => {
    const plain = (text: string) => text.trim().toLowerCase();
    const same = (await listWorkflows()).find((w) => !w.archived && plain(w.name) === plain(name));
    return same !== undefined && (same.owned || can("workflow.edit"));
  };

  const store = async (item: ReceivedWorkflow, onSameName: SameNameChoice) => {
    const key = await receiveWorkflow(item.id, onSameName);
    toast.success(onSameName === "replace" ? `Đã ghi đè quy trình “${item.name}”` : `Đã nhận quy trình “${item.name}”`);
    onOpen(key);
  };

  const receive = async (item: ReceivedWorkflow, onSameName: SameNameChoice) => {
    setBusy(true);
    try {
      try {
        await store(item, onSameName);
      } catch (cause) {
        if (errorCode(cause) !== "WORKFLOW_NAME_TAKEN") {
          throw cause;
        }
        if (await mayReplace(item.name)) {
          setClashing(item);
          setBusy(false);
        } else {
          // Someone else's workflow has the name: a new one is the only way.
          await store(item, "new");
        }
      }
    } catch (cause) {
      toast.error("Chưa nhận được", { description: errorMessage(cause) });
      // The item may be gone: received on another machine, or expired.
      await load();
      setBusy(false);
    }
  };

  const dismiss = async (item: ReceivedWorkflow) => {
    setBusy(true);
    try {
      await dismissReceivedWorkflow(item.id);
      await load();
    } catch (cause) {
      toast.error(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  const copyCode = async (code: string) => {
    try {
      await navigator.clipboard.writeText(code);
      toast.success("Đã sao chép mã nhận");
    } catch {
      toast.error("Không sao chép được. Chọn mã rồi nhấn Ctrl+C.");
    }
  };

  return (
    <SharingDialog
      eyebrow="Quy trình"
      title="Được gửi"
      closeLabel="Đóng quy trình được gửi"
      busy={busy}
      onClose={onClose}
    >
      <SharingSwitch state={state} />
      {state.sharing?.code && (
        <Field>
          <FieldLabel htmlFor={`${id}-mine`}>Mã nhận của bạn</FieldLabel>
          <div className="flex gap-2">
            <Input id={`${id}-mine`} readOnly value={state.sharing.code} onFocus={(event) => event.target.select()} />
            <Button variant="outline" onClick={() => void copyCode(state.sharing?.code ?? "")}>
              Sao chép
            </Button>
          </div>
          <FieldDescription>Đưa mã này cho người muốn gửi quy trình cho bạn.</FieldDescription>
        </Field>
      )}
      {enabled && error && <Failure message={error} onRetry={() => void load()} />}
      {enabled && !error && items === null && <p className="muted m-0">Đang đọc hộp nhận…</p>}
      {enabled && !error && items?.length === 0 && (
        <Empty className="border">
          <EmptyHeader>
            <EmptyDescription>Chưa có quy trình nào đang chờ.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}
      {enabled && !error && items !== null && items.length > 0 && (
        <ul className="m-0 grid list-none gap-2 p-0" aria-label="Quy trình đang chờ">
          {items.map((item) => (
            <li key={item.id}>
              <Item variant="outline" size="sm">
                <ItemContent>
                  <ItemTitle>{item.name}</ItemTitle>
                  <ItemDescription>
                    {item.senderName} gửi · {formatDateTime(item.createdAt)}
                  </ItemDescription>
                </ItemContent>
                <ItemActions>
                  <Button size="sm" disabled={busy} onClick={() => void receive(item, "ask")}>
                    Nhận
                  </Button>
                  <Button size="sm" variant="outline" disabled={busy} onClick={() => setDismissing(item)}>
                    Bỏ qua
                  </Button>
                </ItemActions>
              </Item>
            </li>
          ))}
        </ul>
      )}
      <ConfirmDialog
        open={clashing !== null}
        onOpenChange={(open) => !open && setClashing(null)}
        title={`Đã có quy trình “${clashing?.name ?? ""}”`}
        confirmLabel="Ghi đè"
        onConfirm={() => clashing && void receive(clashing, "replace")}
        alternative={{ label: "Tạo quy trình mới", onClick: () => clashing && void receive(clashing, "new") }}
      >
        <p className="m-0">
          <strong>Ghi đè</strong>: quy trình đang có và bản nháp của nó được thay bằng bản {clashing?.senderName} gửi, không
          hoàn tác được. Lịch sử chạy giữ nguyên.
        </p>
        <p className="mt-2 mb-0">
          <strong>Tạo quy trình mới</strong>: giữ quy trình đang có, bản nhận được thêm số vào tên.
        </p>
      </ConfirmDialog>
      <ConfirmDialog
        open={dismissing !== null}
        onOpenChange={(open) => !open && setDismissing(null)}
        title="Bỏ qua quy trình này?"
        confirmLabel="Bỏ qua"
        onConfirm={() => dismissing && void dismiss(dismissing)}
      >
        “{dismissing?.name}” từ {dismissing?.senderName} sẽ bị xóa khỏi hộp nhận. Muốn có lại thì nhờ người gửi gửi lại.
      </ConfirmDialog>
    </SharingDialog>
  );
}
