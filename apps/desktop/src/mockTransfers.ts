import type { CopyPreview, ReceivedWorkflow, Recipient, SameNameChoice, Sharing, WorkflowDefinition } from "./types";
import { createWorkflow, getWorkflowGraph, listWorkflows } from "./mockWorkflow";
import * as edit from "./mockWorkflowEdit";

// CR-040 in the browser preview: made-up people, no server.
// `?sharing=offline` makes every call fail as without a network.

const offline =
  new URLSearchParams(typeof location === "undefined" ? "" : location.search).get("sharing") === "offline";

const MY_CODE = "K7M2-9QXP";
const PEOPLE: Recipient[] = [
  { displayName: "Hoa", code: "QH4T-8WNC" },
  { displayName: "Hoa", code: "R3VD-6JKF" },
];
const COPY: WorkflowDefinition = {
  schema_version: 1,
  name: "Đối soát cuối ngày",
  nodes: [{ id: "start", type: "trigger.manual", params: {}, position: { x: 40, y: 80 } }],
  edges: [],
};

let enabled = false;
let inbox: ReceivedWorkflow[] = ["Minh", "Lan"].map((senderName, index) => ({
  id: `transfer-${index + 1}`,
  name: COPY.name,
  senderName,
  createdAt: "2026-12-21T02:30:00Z",
}));

async function server(needsSharing = true): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 60));
  if (offline) {
    throw {
      code: "NETWORK_UNAVAILABLE",
      message: "Không kết nối được máy chủ. Vui lòng kiểm tra mạng và thử lại.",
    };
  }
  if (needsSharing && !enabled) {
    throw { code: "SHARING_OFF", message: "Bật “Cho phép chia sẻ quy trình” để gửi và nhận quy trình." };
  }
}

export async function sharingSettings(next?: boolean): Promise<Sharing> {
  await server(false);
  enabled = next ?? enabled;
  return { enabled, code: enabled ? MY_CODE : null };
}

export async function prepareWorkflowCopy(key: string, version: number): Promise<CopyPreview> {
  const { name } = await getWorkflowGraph(key, version);
  const found = new Set<string>([name]);
  const walk = (value: unknown): void => {
    if (typeof value === "string") {
      found.add(value);
    } else if (value && typeof value === "object") {
      Object.values(value).forEach(walk);
    }
  };
  walk(edit.find(key, version)?.definition);
  return { sha256: "0".repeat(64), groups: [{ part: name, texts: [...found] }] };
}

export async function findRecipient(code: string): Promise<Recipient> {
  await server();
  const wanted = code.trim().toUpperCase();
  if (wanted === MY_CODE) {
    throw { code: "RECIPIENT_SELF", message: "Đây là mã nhận của chính bạn." };
  }
  const person = PEOPLE.find((one) => one.code === wanted);
  if (!person) {
    throw {
      code: "RECIPIENT_NOT_FOUND",
      message:
        "Không có mã nhận này. Kiểm tra lại mã, hoặc nhờ người nhận bật “Cho phép chia sẻ quy trình”.",
    };
  }
  return person;
}

export async function sendWorkflowCopy(): Promise<void> {
  await server();
}

export async function listReceivedWorkflows(): Promise<ReceivedWorkflow[]> {
  await server();
  return inbox;
}

export async function receiveWorkflow(id: string, onSameName: SameNameChoice): Promise<string> {
  await server();
  const live = (await listWorkflows()).filter((w) => !w.archived);
  const same = live.find((w) => w.name.toLowerCase() === COPY.name.toLowerCase());
  if (same && onSameName === "ask") {
    throw { code: "WORKFLOW_NAME_TAKEN", message: "Đã có quy trình mang tên này; chọn tên khác." };
  }
  if (same && onSameName === "replace") {
    await edit.overwriteWorkflowVersion(same.key, 1, { ...COPY, name: same.name });
    inbox = inbox.filter((item) => item.id !== id);
    return same.key;
  }
  const taken = new Set(live.map((w) => w.name));
  let name = COPY.name;
  for (let number = 2; taken.has(name); number += 1) {
    name = `${COPY.name} (${number})`;
  }
  const key = await createWorkflow(name, COPY);
  inbox = inbox.filter((item) => item.id !== id);
  return key;
}

export async function dismissReceivedWorkflow(id: string): Promise<void> {
  await server();
  inbox = inbox.filter((item) => item.id !== id);
}
